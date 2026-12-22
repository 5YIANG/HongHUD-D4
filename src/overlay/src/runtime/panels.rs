//! Synchronous panel readers. No window access or decisions about painting.
use super::{Page, Plans, WorkMode};
use crate::{
    character_class::CharacterClass, expertise, paragon::Frame, telemetry, warplan, BuildData,
};
use std::time::Instant;

#[derive(Default)]
pub(crate) struct Change {
    pub redraw: bool,
    pub activity: bool,
}
impl Change {
    fn update<T: PartialEq>(slot: &mut Option<T>, next: Option<T>, wake_on_loss: bool) -> Self {
        let redraw = *slot != next;
        let activity = redraw && (wake_on_loss || next.is_some());
        if redraw {
            *slot = next;
        }
        Self { redraw, activity }
    }
}
impl Page {
    // Entering a mode resets all page-local outputs, so only its reader runs.
    pub(crate) fn read_panel(
        &mut self,
        frame: &Frame<'_>,
        build: &BuildData,
        index: usize,
        plans: &Plans,
        class: Option<CharacterClass>,
        now: Instant,
    ) -> Change {
        match self.mode {
            WorkMode::Expertise => {
                let _probe = telemetry::span("expertise_probe");
                Change::update(
                    &mut self.expertise_view,
                    expertise::read(frame, build, index, class),
                    true,
                )
            }
            WorkMode::Warplan => {
                let _probe = telemetry::span("warplan_probe");
                let next = warplan::read(frame, build, &build.variants[index]);
                if self.warplan_departure.as_ref().is_some_and(|(old, until)| {
                    now < *until && (next.branch.is_none() || *old == next.branch)
                }) {
                    return Change::default();
                }
                self.warplan_departure = None;
                let redraw = self
                    .warplan_view
                    .as_ref()
                    .is_none_or(|last| !last.same_display(&next));
                if redraw {
                    self.warplan_view = Some(next);
                }
                Change {
                    redraw,
                    activity: redraw,
                }
            }
            WorkMode::Assignment => {
                let _probe = telemetry::span("assignment_probe");
                let views =
                    self.assignment_reader
                        .views(frame, build, index, class.map(|c| c.id()));
                let redraw = (self.panels.assignment, self.panels.arsenal) != views;
                (self.panels.assignment, self.panels.arsenal) = views;
                Change {
                    redraw,
                    activity: redraw && (views.0.is_some() || views.1.is_some()),
                }
            }
            WorkMode::Talisman => {
                let _probe = telemetry::span("talisman_probe");
                Change::update(
                    &mut self.panels.talisman,
                    plans.talisman.as_ref().and_then(|p| p.read(frame)),
                    false,
                )
            }
            WorkMode::SoulShards => {
                let _probe = telemetry::span("soul_shards_probe");
                Change::update(
                    &mut self.panels.shards,
                    plans.shards.and_then(|p| p.read(frame, class)),
                    true,
                )
            }
            WorkMode::Mercenary => {
                let _probe = telemetry::span("mercenary_probe");
                Change::update(
                    &mut self.panels.mercenary,
                    plans.mercenary.as_ref().and_then(|p| p.read(frame)),
                    false,
                )
            }
            WorkMode::Temper => {
                Change::update(&mut self.panels.temper, plans.recipes.read(frame), false)
            }
            WorkMode::Idle | WorkMode::Equipment | WorkMode::SkillCandidate | WorkMode::Paragon => {
                Change::default()
            }
        }
    }
}
