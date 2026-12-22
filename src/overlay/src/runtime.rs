//! Decisions shared by the live loop and deterministic offline replays.
mod display;
mod page;
mod panels;
pub(crate) use display::{Display, Publication};
pub(crate) mod schedule;
use crate::{capture::CaptureScene, scene::Scene};
pub(crate) use page::{Boundary, Jobs, Page};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum WorkMode {
    #[default]
    Idle,
    Temper,
    Equipment,
    SkillCandidate,
    Paragon,
    Warplan,
    Expertise,
    SoulShards,
    Mercenary,
    Talisman,
    Assignment,
}

impl WorkMode {
    pub(crate) fn capture_scene(self) -> CaptureScene {
        match self {
            Self::Idle => CaptureScene::Idle,
            Self::Temper | Self::Assignment => CaptureScene::Warplan,
            Self::Equipment | Self::Talisman => CaptureScene::Equipment,
            Self::SkillCandidate | Self::Paragon => CaptureScene::Tree,
            Self::Warplan | Self::Expertise | Self::SoulShards | Self::Mercenary => {
                CaptureScene::Warplan
            }
        }
    }

    /// The fade probe starts a timer. Only evaluate it after a fresh observation
    /// or an explicit re-evaluation, and only when a board has become obscured.
    pub(crate) fn next(
        self,
        tracker: &crate::scene::SceneTracker,
        active: bool,
        fading: impl FnOnce() -> bool,
    ) -> Self {
        let keep = active
            && self == Self::Paragon
            && (tracker.changing_board_view() || (tracker.obscured() && fading()));
        Self::select(tracker.actionable(), active, keep)
    }

    fn select(scene: Scene, active: bool, keep_paragon: bool) -> Self {
        if !active {
            return Self::Idle;
        }
        match scene {
            Scene::Temper => WorkMode::Temper,
            Scene::Equipment => WorkMode::Equipment,
            Scene::Warplan => WorkMode::Warplan,
            Scene::Expertise => WorkMode::Expertise,
            Scene::SoulShards => WorkMode::SoulShards,
            Scene::Mercenary => WorkMode::Mercenary,
            Scene::Talisman => WorkMode::Talisman,
            Scene::Assignment => WorkMode::Assignment,
            Scene::SkillTree(_) => WorkMode::SkillCandidate,
            Scene::Paragon(_) => WorkMode::Paragon,

            Scene::Idle | Scene::Unknown if keep_paragon => Self::Paragon,
            Scene::Idle | Scene::CharacterSelection | Scene::Disconnected | Scene::Unknown => {
                Self::Idle
            }
        }
    }
}

/// Temporary unavailability must never overwrite an explicit desktop, F9 or tray choice.
#[derive(Clone, Copy)]
pub(crate) struct Visibility {
    requested: bool,
    available: bool,
}

impl Visibility {
    pub(crate) fn new(requested: bool) -> Self {
        Self {
            requested,
            available: true,
        }
    }
    pub(crate) fn request(&mut self, requested: bool) {
        self.requested = requested;
    }
    pub(crate) fn apply_selection(&mut self, requested: Option<bool>) {
        if let Some(requested) = requested {
            self.request(requested);
        }
    }
    pub(crate) fn requested(self) -> bool {
        self.requested
    }
    pub(crate) fn toggle(&mut self) {
        self.requested = !self.requested;
    }
    pub(crate) fn update(&mut self, valid: bool, has_targets: bool) {
        self.available = valid && has_targets;
    }
    pub(crate) fn enabled(self) -> bool {
        self.requested && self.available
    }
}

/// Derived once per selection. Consumers cannot add work to the capture loop by
/// re-reading a guide on each frame.
pub(crate) struct Plans {
    pub(crate) has_targets: bool,
    pub(crate) recipes: crate::temper::Plan,
    pub(crate) shards: Option<crate::expertise::soul_shards::Plan>,
    pub(crate) mercenary: Option<crate::mercenary_panel::Plan>,
    pub(crate) talisman: Option<std::sync::Arc<crate::talisman::Plan>>,
}

impl Plans {
    pub(crate) fn new(build: &crate::BuildData, index: usize) -> Self {
        let variant = &build.variants[index];
        let recipes = crate::temper::Plan::new(build, variant);
        let shards = crate::expertise::soul_shards::Plan::new(build, index);
        let mercenary = crate::mercenary_panel::Plan::new(build, index);
        let talisman = crate::talisman::Plan::new(build, index).map(std::sync::Arc::new);
        let has_targets = build.has_guidance(variant)
            || shards.is_some()
            || mercenary.is_some()
            || talisman.is_some()
            || crate::skill_progress::assignment::available(variant);
        Self {
            has_targets,
            recipes,
            shards,
            mercenary,
            talisman,
        }
    }
}

#[cfg(test)]
mod scenarios;
#[cfg(test)]
mod tests;
