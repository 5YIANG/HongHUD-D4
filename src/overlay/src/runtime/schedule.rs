//! Per-tick scheduling. Only the owner of CardTask can update the scanner.
//! Additional consumers use CardReadings and cannot submit duplicate work.
use super::WorkMode;
use crate::{
    affix::AffixScanner,
    build_data::GearAffixes,
    capture::{CapturePace, CaptureStatus},
    character_class::ClassFrame,
    paragon::Frame,
    talisman,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Observations belong to the game surface, never to the selected guide.
/// A valid cached frame can retain a confirmed scene but cannot confirm a
/// pending one or start a fresh scan. A surface change invalidates both.
#[derive(Default)]
pub(crate) struct Observations {
    pub scenes: crate::scene::SceneTracker,
    ready: bool,
}
impl Observations {
    pub(crate) fn reset_context(&mut self, surface_changed: bool) {
        if surface_changed {
            *self = Self::default();
        }
    }

    pub(crate) fn capture(
        &mut self,
        status: CaptureStatus,
        dimensions_match: bool,
    ) -> (bool, bool) {
        if !dimensions_match || matches!(status, CaptureStatus::Error) {
            *self = Self::default();
        }
        let fresh = dimensions_match && matches!(status, CaptureStatus::NewFrame);
        self.ready |= fresh;
        (fresh, self.ready)
    }
}

pub(crate) enum CardTask<'a> {
    Skip,
    Equipment(&'a [GearAffixes]),
    Talisman(&'a Arc<talisman::Plan>),
}

#[derive(Default)]
pub(crate) struct CardUpdate {
    pub changed: bool,
    pub hover_x: i32,
    pub recovered: bool,
    pub comparison_due: bool,
}

impl<'a> CardTask<'a> {
    pub(crate) fn select(
        mode: WorkMode,
        targets: &'a [GearAffixes],
        wheel: Option<&'a Arc<talisman::Plan>>,
    ) -> Self {
        match mode {
            WorkMode::Equipment if !targets.is_empty() => Self::Equipment(targets),
            WorkMode::Talisman => wheel.map_or(Self::Skip, Self::Talisman),
            _ => Self::Skip,
        }
    }

    pub(crate) fn run(
        self,
        scanner: &mut AffixScanner,
        frame: &Frame<'_>,
        pointer: (i32, i32),
        fresh: bool,
        trace_hover: Option<Instant>,
        pace: &mut CapturePace,
        now: Instant,
    ) -> CardUpdate {
        let size = (frame.width, frame.height);
        let before = scanner.scans_started();
        let equipment = matches!(self, Self::Equipment(_));
        let (changed, hover_x) = match self {
            Self::Skip => {
                scanner.retire_cancelled();
                return CardUpdate::default();
            }
            Self::Talisman(plan) => (
                scanner.update_talisman(frame.pixels, size, plan, pointer.0, fresh, trace_hover),
                pointer.0,
            ),
            Self::Equipment(targets) => {
                let (x, y) = ClassFrame::new(frame.pixels, frame.width, frame.height)
                    .map_or(pointer, |class| class.equipment_pointer(pointer));
                scanner.set_inventory_y(y);
                (
                    scanner.update(frame.pixels, size, targets, true, x, fresh, trace_hover),
                    x,
                )
            }
        };
        let recovered = fresh
            && equipment
            && scanner.equipment_hover_empty()
            && pace.recover_equipment_hover(now);
        if fresh {
            if let Some(ready) = pace
                .equipment_hover_started()
                .and_then(|hover| scanner.hovered_card_ocr_ready(hover))
            {
                pace.observe_equipment_hover(now, ready);
            } else if changed || scanner.capture_activity(now) {
                pace.equipment_scan_activity(now);
            }
        }
        let comparison_due = equipment
            && before != scanner.scans_started()
            && scanner.comparison_waiting_for_frame();
        CardUpdate {
            changed,
            hover_x,
            recovered,
            comparison_due,
        }
    }
}

/// Shorter deadlines win. None of these hints start a second capture or
/// consume the fresh-frame allowance for a tooltip that is still opening.
#[derive(Default)]
pub(crate) struct CaptureHints {
    pub comparison_due: bool,
    pub map_interval: Option<Duration>,
    pub confirm_scene: bool,
}
impl CaptureHints {
    pub(crate) fn apply(
        self,
        pace: &mut CapturePace,
        now: Instant,
        status: CaptureStatus,
        mode: WorkMode,
    ) {
        pace.sampled(now, status, mode.capture_scene());
        if self.comparison_due && mode == WorkMode::Equipment {
            pace.expedite(now, Duration::from_millis(34));
        }
        if let Some(interval) = self.map_interval.filter(|_| mode == WorkMode::Idle) {
            pace.expedite(now, interval);
        }
        if self.confirm_scene {
            pace.expedite_confirmation(now);
        }
    }
}

pub(crate) fn wait(
    mode: WorkMode,
    status: CaptureStatus,
    map_poll: bool,
    tracking: bool,
) -> Duration {
    Duration::from_millis(match status {
        CaptureStatus::Error => 8,
        _ if mode == WorkMode::Idle && map_poll => 4,
        _ if mode == WorkMode::Idle => 16,
        CaptureStatus::Unchanged => 3,
        CaptureStatus::NewFrame if tracking => 1,
        CaptureStatus::NewFrame => 8,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deadlines_preserve_idle_backoff_and_take_the_earliest_legal_hint() {
        let now = Instant::now();
        for (mode, comparison, map, confirm, ms) in [
            (WorkMode::Idle, false, None, false, 96),
            (WorkMode::Idle, true, None, false, 96),
            (WorkMode::Idle, false, Some(42), true, 16),
            (WorkMode::Idle, false, Some(6), true, 6),
            (WorkMode::Equipment, false, Some(2), false, 70),
            (WorkMode::Equipment, true, None, false, 34),
            (WorkMode::Equipment, true, None, true, 16),
        ] {
            let mut pace = CapturePace::default();
            CaptureHints {
                comparison_due: comparison,
                map_interval: map.map(Duration::from_millis),
                confirm_scene: confirm,
            }
            .apply(&mut pace, now, CaptureStatus::NewFrame, mode);
            assert!(
                !pace.ready(now + Duration::from_millis(ms - 1)),
                "{mode:?} {ms}"
            );
            assert!(pace.ready(now + Duration::from_millis(ms)), "{mode:?} {ms}");
        }
    }

    #[test]
    fn waiting_does_not_accelerate_capture_or_spin_on_failure() {
        use CaptureStatus::*;
        for (mode, status, map, tracking, ms) in [
            (WorkMode::Idle, Error, true, true, 8),
            (WorkMode::Idle, NewFrame, false, false, 16),
            (WorkMode::Idle, Unchanged, true, false, 4),
            (WorkMode::Equipment, Unchanged, false, false, 3),
            (WorkMode::Equipment, NewFrame, false, false, 8),
            (WorkMode::SkillCandidate, NewFrame, false, true, 1),
            (WorkMode::Paragon, NewFrame, false, true, 1),
        ] {
            assert_eq!(wait(mode, status, map, tracking), Duration::from_millis(ms));
        }
    }

    #[test]
    fn an_unrelated_page_or_empty_plan_cannot_start_ocr() {
        let gear: GearAffixes = serde_json::from_value(serde_json::json!({
            "slot":"护符","name":"测试","labels":[],"unresolved":0
        }))
        .unwrap();
        let targets = std::slice::from_ref(&gear);
        assert!(matches!(
            CardTask::select(WorkMode::Equipment, targets, None),
            CardTask::Equipment(_)
        ));
        assert!(matches!(
            CardTask::select(WorkMode::Equipment, &[], None),
            CardTask::Skip
        ));
        for mode in [
            WorkMode::Idle,
            WorkMode::Talisman,
            WorkMode::Paragon,
            WorkMode::Temper,
            WorkMode::Assignment,
            WorkMode::Mercenary,
            WorkMode::SkillCandidate,
            WorkMode::Warplan,
            WorkMode::Expertise,
            WorkMode::SoulShards,
        ] {
            assert!(matches!(
                CardTask::select(mode, targets, None),
                CardTask::Skip
            ));
        }
    }
}

#[test]
fn same_surface_can_reuse_confirmed_context_but_not_advance_a_pending_scene() {
    use crate::scene::Scene;
    use CaptureStatus::*;
    let mut seen = Observations::default();
    for _ in 0..2 {
        assert_eq!(seen.capture(NewFrame, true), (true, true));
        seen.scenes.observe(Scene::Equipment);
    }
    seen.reset_context(false);
    for _ in 0..30 {
        assert_eq!(seen.capture(Unchanged, true), (false, true));
        assert_eq!(seen.scenes.actionable(), Scene::Equipment);
    }
    seen.scenes.observe(Scene::Temper);
    seen.reset_context(false);
    assert_eq!(seen.capture(Unchanged, true), (false, true));
    assert_eq!(seen.scenes.actionable(), Scene::Idle);
    for (status, dimensions, surface) in [
        (Unchanged, true, true),
        (NewFrame, false, false),
        (Error, true, false),
    ] {
        seen.capture(NewFrame, true);
        seen.scenes.observe(Scene::Equipment);
        seen.scenes.observe(Scene::Equipment);
        seen.reset_context(surface);
        assert_eq!(seen.capture(status, dimensions), (false, false));
        assert_eq!(seen.capture(Unchanged, true), (false, false));
        assert_eq!(seen.scenes.actionable(), Scene::Unknown);
    }
}

#[test]
fn mode_entry_keeps_the_active_tree_cadence_distinct_from_loop_wait() {
    let mut pace = CapturePace::default();
    let now = Instant::now();
    pace.wake();
    pace.activity(now, WorkMode::Paragon.capture_scene());
    CaptureHints::default().apply(&mut pace, now, CaptureStatus::NewFrame, WorkMode::Paragon);
    assert!(!pace.ready(now + Duration::from_millis(15)));
    assert!(pace.ready(now + Duration::from_millis(16)));
    assert_eq!(
        wait(WorkMode::Paragon, CaptureStatus::NewFrame, false, true),
        Duration::from_millis(1)
    );
}
