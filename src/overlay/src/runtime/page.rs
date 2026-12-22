//! Values in Page expire together. Long-lived workers retain their allocations
//! but invalidate outstanding requests at the very same boundary.
use super::WorkMode;
use crate::{
    affix::AffixScanner,
    capture::CapturePace,
    expertise,
    feedback::Feedback,
    matcher::{MatchResult, SkillTreeMatcher},
    overlay::Direct2DOverlay,
    paragon,
    skill_progress::assignment::Reader,
    skill_search::SkillSearch,
    warplan, warplan_trace, DragSettle,
};
use std::time::Instant;

#[derive(Default)]
pub(crate) struct Page {
    pub mode: WorkMode,
    pub current: MatchResult,
    pub skill_drawer: Option<crate::matcher::RectI>,
    pub was_dragging: bool,
    pub drag_settle: DragSettle,
    pub equipment_pointer: Option<(i32, i32)>,
    pub paragon_view: Option<paragon::ParagonView>,
    pub expertise_view: Option<expertise::View>,
    pub warplan_view: Option<warplan::WarplanView>,
    pub warplan_departure: Option<(Option<String>, Instant)>,
    pub panels: Feedback,
    pub assignment_reader: Reader,
    pub affix_help_until: Option<Instant>,
}

pub(crate) struct Jobs {
    pub matcher: Option<SkillTreeMatcher>,
    pub skills: SkillSearch,
    pub paragon: paragon::ParagonGuide,
    pub cards: AffixScanner,
    pub warplan_trace: Option<warplan_trace::Trace>,
}

pub(crate) enum Boundary {
    // Drop guide results on either change. Only a surface change discards
    // the last valid observations, which contain no guide data.
    Session,
    Mode(WorkMode, Instant),
}

impl Page {
    pub(crate) fn reset(
        &mut self,
        boundary: Boundary,
        jobs: &mut Jobs,
        overlay: &mut Direct2DOverlay,
        pace: &mut CapturePace,
    ) {
        overlay.affix_details = false;
        if matches!(boundary, Boundary::Session) {
            overlay.set_window_active(false);
            overlay.hellwyrm.clear();
        }
        self.invalidate(boundary, jobs, pace);
    }

    fn invalidate(&mut self, boundary: Boundary, jobs: &mut Jobs, pace: &mut CapturePace) {
        if let Some(trace) = &mut jobs.warplan_trace {
            trace.hide();
        }
        if let Some(matcher) = &mut jobs.matcher {
            matcher.reset();
        }
        jobs.skills.reset();
        jobs.paragon.clear();
        jobs.cards.clear();
        pace.wake();
        *self = Self::default();
        if let Boundary::Mode(next, now) = boundary {
            self.mode = next;
            pace.activity(now, next.capture_scene());
        }
    }
}

#[test]
fn invalidation_clears_all_page_outputs_and_retains_workers() {
    let dir = std::path::Path::new("../../data");
    let mut jobs = Jobs {
        matcher: None,
        skills: SkillSearch::new().unwrap(),
        paragon: paragon::ParagonGuide::new(dir),
        cards: AffixScanner::new(dir, false),
        warplan_trace: None,
    };
    let mut pace = CapturePace::default();
    let now = Instant::now();
    for (boundary, expected) in [
        (
            Boundary::Mode(WorkMode::Equipment, now),
            WorkMode::Equipment,
        ),
        (Boundary::Session, WorkMode::Idle),
    ] {
        let mut page = Page {
            mode: WorkMode::Paragon,
            paragon_view: Some(Default::default()),
            warplan_departure: Some((None, now)),
            equipment_pointer: Some((45, 80)),
            was_dragging: true,
            affix_help_until: Some(now),
            ..Default::default()
        };
        page.current.locked = true;
        page.panels.hover_x = Some(1);
        page.invalidate(boundary, &mut jobs, &mut pace);
        assert_eq!(page.mode, expected);
        assert!(!page.current.locked && !page.was_dragging);
        assert!(page.warplan_departure.is_none() && page.paragon_view.is_none());
        assert!(page.equipment_pointer.is_none() && page.affix_help_until.is_none());
        assert_eq!(page.panels, Feedback::default());
        assert!(jobs.cards.views().iter().all(Option::is_none));
        assert!(pace.ready(now));
    }
}
