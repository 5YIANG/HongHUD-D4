//! Compose a single immutable display for every draw pass, including fallback
//! retries. Desktop status is derived separately from the same decision.
use super::{Page, Plans, WorkMode};
use crate::{
    affix::AffixView,
    capture::CaptureStatus,
    desktop_session::OverlayState,
    expertise,
    feedback::{self, Feedback},
    matcher::MatchResult,
    paragon::ParagonView,
    scene::SceneTracker,
    talisman, warplan,
};

#[derive(Default, Clone, Copy)]
pub(crate) struct Display<'a> {
    pub pose: MatchResult,
    pub skill_drawer: Option<crate::matcher::RectI>,
    pub paragon: Option<&'a ParagonView>,
    pub warplan: Option<&'a warplan::WarplanView>,
    pub expertise: Option<expertise::View>,
    pub affixes: [Option<&'a AffixView>; 2],
    pub feedback: Feedback,
    pub talisman_plan: Option<&'a talisman::Plan>,
}

pub(crate) struct Publication<'a> {
    pub show: bool,
    pub guidance: bool,
    pub content: Display<'a>,
}
impl<'a> Publication<'a> {
    pub(crate) fn compose(
        page: &'a Page,
        plans: &'a Plans,
        tracker: &SceneTracker,
        enabled: bool,
        wrong_class: bool,
        feedback: Feedback,
        affixes: [Option<&'a AffixView>; 2],
    ) -> Self {
        let show = feedback::status_visible(tracker.stable(), enabled);
        // A persistent class warning is allowed; stale business marks are not.
        let authorized = tracker.actionable();
        let guidance = !wrong_class
            && page.mode != WorkMode::Idle
            && WorkMode::select(authorized, true, false) == page.mode
            && page.warplan_departure.is_none()
            && (page.mode != WorkMode::Expertise || page.expertise_view.is_some())
            && feedback.visible_in(authorized, show, wrong_class);
        let content = if guidance {
            Display {
                pose: page.current,
                skill_drawer: page.skill_drawer,
                feedback,
                affixes,
                paragon: page.paragon_view.as_ref(),
                warplan: page.warplan_view.as_ref(),
                expertise: page.expertise_view,
                talisman_plan: plans.talisman.as_deref(),
            }
        } else {
            Display::default()
        };
        Self {
            show,
            guidance,
            content,
        }
    }
    pub(crate) fn status(
        &self,
        page: &Page,
        retrying: bool,
        wrong_class: bool,
        scanning_affixes: bool,
        status: CaptureStatus,
        matcher_available: bool,
        size: (usize, usize),
    ) -> OverlayState {
        if retrying {
            OverlayState::RenderError
        } else if wrong_class && self.show {
            OverlayState::ClassMismatch
        } else if let Some(view) = self.content.paragon {
            if view.needs_class_confirmation {
                OverlayState::WaitingParagonClass
            } else if view
                .visible_marks(size.0 as i32, size.1 as i32)
                .next()
                .is_none()
            {
                OverlayState::WaitingParagon
            } else {
                OverlayState::ParagonLocked
            }
        } else if scanning_affixes {
            self.content.feedback.state()
        } else if self.content.pose.locked {
            OverlayState::Locked
        } else if matches!(status, CaptureStatus::Error) {
            OverlayState::CaptureError
        } else {
            match page.mode {
                WorkMode::Idle => OverlayState::Idle,
                WorkMode::Temper if page.panels.temper.is_some() => OverlayState::TemperCandidates,
                WorkMode::Temper => OverlayState::WaitingTemper,
                WorkMode::Equipment => OverlayState::WaitingEquipment,
                WorkMode::SkillCandidate if !matcher_available => OverlayState::TreeUnavailable,
                WorkMode::SkillCandidate => OverlayState::WaitingTree,
                WorkMode::Paragon => OverlayState::WaitingParagon,
                WorkMode::Expertise if page.expertise_view.is_some() => {
                    OverlayState::ExpertiseTarget
                }
                WorkMode::Expertise => OverlayState::WaitingExpertise,
                WorkMode::SoulShards if page.panels.shards.is_some() => {
                    OverlayState::SoulShardTarget
                }
                WorkMode::SoulShards => OverlayState::WaitingSoulShards,
                WorkMode::Mercenary if page.panels.mercenary.is_some() => {
                    OverlayState::MercenaryTargets
                }
                WorkMode::Mercenary => OverlayState::WaitingMercenary,
                WorkMode::Talisman if page.panels.talisman.is_some() => {
                    OverlayState::TalismanTargets
                }
                WorkMode::Talisman => OverlayState::WaitingTalisman,
                WorkMode::Assignment if page.panels.arsenal.is_some() => {
                    OverlayState::ArsenalTarget
                }
                WorkMode::Assignment if page.panels.assignment.is_some() => {
                    OverlayState::AssignmentTargets
                }
                WorkMode::Assignment => OverlayState::WaitingAssignment,
                WorkMode::Warplan => page
                    .warplan_view
                    .as_ref()
                    .map_or(OverlayState::WaitingWarplan, warplan::WarplanView::state),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{affix::CardStatus, scene::Scene};

    fn plans() -> Plans {
        let build: crate::BuildData = serde_json::from_value(serde_json::json!({
            "bd":"fixture","title":"display","variants":[{"name":"test","totalPoints":0,"nodes":[]}]
        }))
        .unwrap();
        Plans::new(&build, 0)
    }

    #[test]
    fn a_status_warning_or_a_pending_scene_must_not_publish_card_content() {
        let plans = plans();
        let mut tracker = SceneTracker::default();
        let page = Page {
            mode: WorkMode::Equipment,
            ..Default::default()
        };
        let feedback = Feedback {
            cards: [CardStatus::Reading, CardStatus::Absent],
            ..Default::default()
        };
        for (scene, enabled, wrong, show, marks) in [
            (Scene::Equipment, true, false, true, false),
            (Scene::Equipment, true, false, true, true),
            (Scene::Equipment, true, true, true, false),
            (Scene::Equipment, false, false, false, false),
            (Scene::Equipment, true, false, true, true),
            (Scene::Warplan, true, false, true, false),
            (Scene::Warplan, true, false, true, false),
            (Scene::Disconnected, true, false, false, false),
        ] {
            tracker.observe(scene);
            let result = Publication::compose(
                &page,
                &plans,
                &tracker,
                enabled,
                wrong,
                feedback,
                [None, None],
            );
            assert_eq!((result.show, result.guidance), (show, marks), "{scene:?}");
            assert_eq!(
                result.content.feedback,
                if marks { feedback } else { Feedback::default() }
            );
            if wrong {
                assert_eq!(
                    result.status(
                        &page,
                        false,
                        wrong,
                        true,
                        CaptureStatus::NewFrame,
                        false,
                        (800, 600)
                    ),
                    OverlayState::ClassMismatch
                );
            }
            assert_eq!(
                result.status(
                    &page,
                    true,
                    wrong,
                    true,
                    CaptureStatus::NewFrame,
                    false,
                    (800, 600)
                ),
                OverlayState::RenderError
            );
        }
    }

    #[test]
    fn board_transition_keeps_intent_but_not_last_pose_or_marks() {
        let plans = plans();
        let mut tracker = SceneTracker::default();
        tracker.observe(Scene::Unknown);
        let mut page = Page {
            mode: WorkMode::Paragon,
            paragon_view: Some(Default::default()),
            ..Default::default()
        };
        page.current.locked = true;
        let result = Publication::compose(
            &page,
            &plans,
            &tracker,
            true,
            false,
            Feedback::default(),
            [None, None],
        );
        assert!(result.show && !result.guidance);
        assert!(!result.content.pose.locked && result.content.paragon.is_none());
        assert_eq!(
            result.status(
                &page,
                false,
                false,
                false,
                CaptureStatus::Unchanged,
                true,
                (800, 600)
            ),
            OverlayState::WaitingParagon
        );
    }
}

impl Page {
    /// Only the post-update selection is shared with feedback, presentation
    /// and optional readers. A disabled reader cannot start a scan.
    pub(crate) fn feedback<'a>(
        &mut self,
        scanner: &'a crate::affix::AffixScanner,
        scanning_cards: bool,
        hover_x: i32,
        request_help: bool,
        now: std::time::Instant,
    ) -> (
        crate::affix::CardReadings<'a>,
        Feedback,
        Option<crate::affix::AffixIssue>,
    ) {
        use std::time::Duration;
        let scanning_affixes = scanning_cards && self.mode == WorkMode::Equipment;
        let readings = if scanning_cards {
            scanner.readings()
        } else {
            Default::default()
        };
        let cards = readings.status;
        if !scanning_affixes || cards != [crate::affix::CardStatus::Absent; 2] {
            self.affix_help_until = None;
        } else if request_help {
            self.affix_help_until = Some(now + Duration::from_secs(4));
        }
        let affix_issue = scanner
            .issue()
            .or_else(|| {
                self.affix_help_until
                    .filter(|&until| now < until)
                    .map(|_| crate::affix::AffixIssue::NoTooltip)
            })
            .filter(|_| scanning_affixes);
        let feedback = if scanning_affixes {
            feedback::Feedback {
                cards,
                bounds: scanner.card_bounds(),
                hover_x: Some(hover_x),
                body_edges: scanner.body_edges,
                issue: affix_issue,
                ..Default::default()
            }
        } else {
            feedback::Feedback {
                cards,
                issue: if scanning_cards {
                    scanner.issue()
                } else {
                    None
                },
                ..self.panels
            }
        };
        (readings, feedback, affix_issue)
    }
}
