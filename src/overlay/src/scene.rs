use crate::character_class::ClassFrame;
use crate::matcher::ViewKind;
use crate::paragon::{CharacterTab, Field, Frame, ParagonGuide};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Scene {
    Equipment,
    Expertise,
    SoulShards,
    Mercenary,
    Talisman,
    Assignment,
    Warplan,
    SkillTree(ViewKind),
    Paragon(Field),
    Idle,
    CharacterSelection,
    Disconnected,
    Temper,
    #[default]
    Unknown,
}

impl Scene {
    pub(crate) fn ends_character(self) -> bool {
        matches!(self, Self::CharacterSelection | Self::Disconnected)
    }
}

impl From<CharacterTab> for Scene {
    fn from(tab: CharacterTab) -> Self {
        match tab {
            CharacterTab::Equipment => Self::Equipment,
            CharacterTab::Skills(view) => Self::SkillTree(view),
            CharacterTab::Paragon(field) => Self::Paragon(field),
        }
    }
}

type Signal = fn(ClassFrame<'_>) -> bool;

struct Rule {
    any: &'static [Signal],
    exclude: &'static [Signal],
    detect: fn(&Frame<'_>) -> Option<Scene>,
}

impl Rule {
    fn evaluate(&self, frame: &Frame<'_>, class: ClassFrame<'_>) -> Option<Scene> {
        if (self.any.is_empty() || self.any.iter().any(|signal| signal(class)))
            && !self.exclude.iter().any(|signal| signal(class))
        {
            (self.detect)(frame)
        } else {
            None
        }
    }
}

// Tiers are evaluated in descending priority. Distinct matches within a tier
// are ambiguous. Each tier can supersede weaker probes known to overlap its UI.
const RULES: &[&[Rule]] = &[
    &[Rule {
        any: &[|class| class.disconnected()],
        exclude: &[],
        detect: |_| Some(Scene::Disconnected),
    }],
    &[Rule {
        // This modal covers the blacksmith and can coexist with a visible
        // inventory column. Do not dispatch equipment OCR from the list.
        any: &[],
        exclude: &[],
        detect: |frame| crate::temper::page(frame).then_some(Scene::Temper),
    }, Rule {
        any: &[],
        exclude: &[],
        // A tall weapon card covers the category emblems and part of the bar.
        detect: |frame| (crate::skill_progress::assignment::page(frame) || crate::arsenal::page(frame))
            .then_some(Scene::Assignment),
    }, Rule {
        any: &[|class| class.character_selection()],
        exclude: &[],
        detect: |_| Some(Scene::CharacterSelection),
    }],
    &[Rule {
        // Equipment's edge probe also matches the vertical row decorations
        // on this page. The active tab and both text masks are specific.
        any: &[],
        exclude: &[],
        detect: |frame| crate::expertise::page(frame).then_some(Scene::Expertise),
    }, Rule {
        // The active tab and the red background on the shards page can
        // also satisfy the weaker bag-category probe.
        // A visible shard tab alone suppresses OCR but cannot mark anything.
        any: &[],
        exclude: &[],
        detect: |frame| {
            use crate::expertise::soul_shards;
            soul_shards::tab(frame).then(|| {
                if soul_shards::page(frame) { Scene::SoulShards } else { Scene::Unknown }
            })
        },
    }, Rule {
        // A tooltip can cover the wheel but leave the tab selected.
        // Never dispatch ordinary equipment OCR from the talisman bag.
        any: &[],
        exclude: &[],
        detect: |frame| {
            let selected = crate::talisman::tab(frame);
            if crate::talisman::page(frame, selected) { Some(Scene::Talisman) }
            else { selected.then_some(Scene::Unknown) }
        },
    }, Rule {
        // An unrecognised tab body must not fall through to gear-column OCR.
        any: &[],
        exclude: &[],
        detect: |frame| crate::mercenary_panel::tab(frame).then(|| {
            if crate::mercenary_panel::page(frame) { Scene::Mercenary } else { Scene::Unknown }
        }),
    }],
    &[Rule {
        // The right-side equipment column can remain open beside an activity.
        any: &[
            |class| class.equipment_visible(),
            |class| class.socketables_visible(),
            |class| class.stash_visible(),
            |class| class.gear_column_visible(),
        ],
        exclude: &[],
        detect: |_| Some(Scene::Equipment),
    }],
    &[Rule {
        any: &[],
        exclude: &[],
        detect: |frame| crate::warplan::page(frame).then_some(Scene::Warplan),
    }],
    &[Rule {
        any: &[|class| class.activity_panel_visible()],
        exclude: &[],
        detect: |_| Some(Scene::Idle),
    }],
    &[Rule {
        any: &[|class| class.centered_hud_visible()],
        exclude: &[|class| class.character_panel_visible()],
        detect: |_| Some(Scene::Idle),
    }],
    // A board attachment dialog can cover the normal tab strip.
    &[Rule {
        any: &[],
        exclude: &[],
        detect: |frame| ParagonGuide::modal_field(frame).map(Scene::Paragon),
    }],
    &[
        Rule {
            any: &[],
            exclude: &[],
            detect: |frame| frame.tree_tab(true).map(Scene::from),
        },
        Rule {
            any: &[],
            exclude: &[],
            detect: |frame| frame.tree_tab(false).map(Scene::from),
        },
    ],
    &[Rule {
        any: &[],
        exclude: &[],
        detect: |frame| frame.equipment_tab().map(Scene::from),
    }],
    &[Rule {
        // The left-aligned HUD can persist next to a panel, so check it
        // after the tabs and require the panel close button to be absent.
        any: &[|class| class.hud_center().is_some()],
        exclude: &[|class| class.character_panel_visible()],
        detect: |_| Some(Scene::Idle),
    }],
];

pub(crate) fn classify(frame: &Frame<'_>, class: ClassFrame<'_>) -> Scene {
    for tier in RULES {
        let mut matches = tier.iter().filter_map(|rule| rule.evaluate(frame, class));
        if let Some(scene) = matches.next() {
            return if matches.any(|other| other != scene) {
                Scene::Unknown
            } else {
                scene
            };
        }
    }
    Scene::Unknown
}

// These are visual contexts, not permission to equip, sell or salvage. A
// visible gear column on its own does not identify the left-hand activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EquipmentPanel {
    Inventory,
    Stash,
    Activity,
    Unspecified,
}

impl EquipmentPanel {
    pub(crate) fn detect(class: ClassFrame<'_>) -> Self {
        if class.activity_panel_visible() {
            Self::Activity
        } else if class.equipment_visible() || class.socketables_visible() {
            Self::Inventory
        } else if class.stash_visible() {
            Self::Stash
        } else {
            Self::Unspecified
        }
    }
}

#[derive(Default)]
pub(crate) struct SceneTracker {
    stable: Scene,
    pending: Option<Scene>,
    panel: Option<EquipmentPanel>,
}

impl SceneTracker {
    // Only positive evidence of a different subpanel invalidates card
    // identity. A tooltip can temporarily cover the tab or the sort button.
    pub(crate) fn observe_frame(&mut self, scene: Scene, class: Option<ClassFrame<'_>>) {
        if scene == Scene::Equipment {
            let panel = class.map(EquipmentPanel::detect).unwrap_or(EquipmentPanel::Unspecified);
            if panel != EquipmentPanel::Unspecified {
                if self.panel.is_some_and(|old| old != panel) {
                    *self = Self::default();
                }
                self.panel = Some(panel);
            }
        } else {
            self.panel = None;
        }
        self.observe(scene);
    }

    /// The historical stable page cannot authorize a job or its result on a
    /// contradictory frame, even if capture stops before the next confirmation.
    pub(crate) fn actionable(&self) -> Scene {
        if self.pending.is_some() { Scene::Idle } else { self.stable }
    }

    pub(crate) fn changing_board_view(&self) -> bool {
        matches!((self.stable, self.pending), (Scene::Paragon(_), Some(Scene::Paragon(_))))
    }

    pub(crate) fn obscured(&self) -> bool {
        self.pending == Some(Scene::Unknown) || self.actionable() == Scene::Unknown
    }

    /// Only call with a fresh capture. A cached frame cannot confirm a change.
    pub(crate) fn observe(&mut self, scene: Scene) {
        if scene == self.stable {
            self.pending = None;
        } else if self.pending == Some(scene)
            || scene == Scene::Idle || scene.ends_character()
        {
            self.stable = scene;
            self.pending = None;
        } else {
            self.pending = Some(scene);
        }
    }

    pub(crate) fn stable(&self) -> Scene {
        self.stable
    }

    pub(crate) fn needs_confirmation(&self) -> bool {
        self.pending.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 2048;
    const HEIGHT: usize = 1152;
    const RED: [u8; 3] = [180, 25, 25];

    fn classify_pixels(pixels: &[u8], width: usize, height: usize) -> Scene {
        let frame = Frame {
            pixels,
            width,
            height,
        };
        classify(&frame, ClassFrame::new(pixels, width, height).unwrap())
    }

    fn paint(pixels: &mut [u8], x: usize, y: usize, [r, g, b]: [u8; 3]) {
        let offset = (y * WIDTH + x) * 4;
        pixels[offset..offset + 4].copy_from_slice(&[b, g, r, 255]);
    }

    fn highlight_tab(pixels: &mut [u8], x: usize, y: usize) {
        for row in y - 12..=y + 12 {
            for column in x - 19..=x + 19 {
                paint(pixels, column, row, RED);
            }
        }
    }

    #[test]
    fn returning_to_a_board_without_class_cues_keeps_the_confirmed_class() {
        use crate::character_class::{CharacterClass, ClassTracker};
        use std::time::{Duration, Instant};
        let mut pixels = image::open("../../test/fixtures/class/window-board.png")
            .unwrap().into_rgba8().into_raw();
        for pixel in pixels.chunks_exact_mut(4) { pixel.swap(0, 2); }
        let mut tracker = ClassTracker::default();
        let now = Instant::now();
        let frame = ClassFrame::new(&pixels, 2560, 1351).unwrap();
        for ms in [0, 120] {
            tracker.update(frame, now + Duration::from_millis(ms), false);
        }
        assert_eq!(tracker.confirmed(), Some(CharacterClass::Barbarian));
        tracker.interrupt_sampling();
        // Keep the actual Paragon tab but cover the class emblem and action bar.
        pixels[..2560 * 64 * 4].fill(0);
        pixels[2560 * 1200 * 4..].fill(0);
        let scene = classify_pixels(&pixels, 2560, 1351);
        assert!(matches!(scene, Scene::Paragon(_)));
        let frame = ClassFrame::new(&pixels, 2560, 1351).unwrap();
        let mut cold = ClassTracker::default();
        for ms in [60000, 60120] {
            for t in [&mut tracker, &mut cold] {
                t.update(frame, now + Duration::from_millis(ms), false);
                t.remember_panel(scene);
            }
        }
        assert_eq!(cold.confirmed(), None);
        assert_eq!(tracker.confirmed(), Some(CharacterClass::Barbarian));
    }

    #[test]
    fn maximized_client_identifies_panels_on_cold_start() {
        use crate::character_class::{CharacterClass, ClassTracker};
        use std::time::{Duration, Instant};
        for name in ["gear", "tree", "board"] {
            let mut pixels = image::open(format!("../../test/fixtures/class/window-{name}.png"))
                .unwrap().into_rgba8().into_raw();
            for pixel in pixels.chunks_exact_mut(4) { pixel.swap(0, 2); }
            let frame = ClassFrame::new(&pixels, 2560, 1351).unwrap();
            let scene = classify_pixels(&pixels, 2560, 1351);
            if name == "gear" {
                let cards = crate::affix_card::CardLocator::default()
                    .find::<false>(&pixels, (2560, 1351), 1916).expect("hovered pants");
                let equipped = cards.equipped.expect("equipped pants");
                assert!(equipped.x < 900 && cards.hovered.x > 1300, "{cards:?}");
            }
            assert!(matches!((name, scene),
                ("gear", Scene::Equipment) |
                ("tree", Scene::SkillTree(ViewKind::Panel)) |
                ("board", Scene::Paragon(_))
            ), "{name}: {scene:?}");
            let mut tracker = ClassTracker::default();
            let now = Instant::now();
            tracker.update(frame, now, false);
            tracker.update(frame, now + Duration::from_millis(110), false);
            assert_eq!(tracker.confirmed(), Some(CharacterClass::Barbarian), "{name}");
            if name == "tree" {
                use crate::skill_progress::identity::{Reader, Vote};
                assert_eq!(Reader::default().read(&pixels, 2560, 1351),
                    Vote::Skill(CharacterClass::Barbarian));
            }
        }
    }

    #[test]
    fn contradictory_evidence_revokes_publication_without_waiting_for_a_second_frame() {
        for next in [Scene::Unknown, Scene::Idle, Scene::CharacterSelection, Scene::Disconnected, Scene::SkillTree(ViewKind::Panel)] {
            let mut tracker = SceneTracker::default();
            tracker.observe(Scene::Equipment);
            tracker.observe(Scene::Equipment);
            assert_eq!(tracker.actionable(), Scene::Equipment);
            tracker.observe(next);
            for _unchanged in 0..20 {
                assert_ne!(tracker.actionable(), Scene::Equipment);
            }
            tracker.observe(next);
            assert_eq!(tracker.actionable(), next);
        }
    }

    #[test]
    fn controller_pages_revoke_expertise_mercenary_skill_and_paragon_feedback() {
        let classify_file = |file: &str| {
            let mut image = image::open(std::path::Path::new("../../test/fixtures").join(file)).unwrap().into_rgba8();
            for p in image.pixels_mut() { p.0.swap(0, 2); }
            let (width, height) = image.dimensions();
            let frame = Frame { pixels: image.as_raw(), width: width as _, height: height as _ };
            let scene = classify_pixels(frame.pixels, frame.width, frame.height);
            if matches!(scene, Scene::Equipment | Scene::Warplan) {
                assert!(!crate::expertise::page(&frame));
                assert!(!crate::mercenary_panel::tab(&frame));
                assert!(ParagonGuide::modal_field(&frame).is_none());
            }
            println!("{file} {width}x{height} {scene:?}");
            scene
        };
        let starts = [
            classify_file("class/expertise-current.png"),
            classify_file("mercenary/eternal-mercenary.png"),
            classify_file("skill-pair-panel.webp"),
            classify_file("paragon/eternal-zoom.png"),
        ];
        assert_eq!(starts[0], Scene::Expertise);
        assert_eq!(starts[1], Scene::Mercenary);
        assert!(matches!(starts[2], Scene::SkillTree(_)));
        assert!(matches!(starts[3], Scene::Paragon(_)));
        for (file, next) in [
            ("controller-inventory.jpg", Scene::Equipment),
            ("controller-stash.jpg", Scene::Equipment),
            ("war-plans.png", Scene::Warplan),
        ] {
            assert_eq!(classify_file(file), next);
            for from in starts {
                let mut tracker = SceneTracker::default();
                for scene in [from, next, from] {
                    tracker.observe(scene);
                    assert_eq!(tracker.actionable(), Scene::Idle, "{file} {scene:?}");
                    tracker.observe(scene);
                    assert_eq!(tracker.actionable(), scene);
                }
            }
        }
    }

    #[test]
    fn a_new_equipment_context_must_be_confirmed_even_with_the_same_column() {
        let mut tracker = SceneTracker::default();
        for (file, panel) in [
            ("controller-inventory.jpg", EquipmentPanel::Inventory),
            ("controller-stash.jpg", EquipmentPanel::Stash),
            ("blacksmith-compare.jpg", EquipmentPanel::Activity),
        ] {
            let mut image = image::open(std::path::Path::new("../../test/fixtures").join(file)).unwrap().into_rgba8();
            for pixel in image.pixels_mut() { pixel.0.swap(0, 2); }
            let (w, h) = (image.width() as usize, image.height() as usize);
            let class = ClassFrame::new(image.as_raw(), w, h);
            let scene = classify_pixels(image.as_raw(), w, h);
            tracker.observe_frame(scene, class);
            assert_eq!(tracker.panel, Some(panel), "{file}");
            assert_eq!(tracker.actionable(), Scene::Idle);
            tracker.observe_frame(scene, class);
            assert_eq!(tracker.actionable(), Scene::Equipment);
        }
    }

    #[test]
    fn gear_evidence_takes_priority_over_an_activity_panel() {
        for (bytes, expected) in [
            (
                include_bytes!("../../../test/fixtures/blacksmith-compare.jpg").as_slice(),
                Scene::Equipment,
            ),
            (
                include_bytes!("../../../test/fixtures/blacksmith-salvage.png").as_slice(),
                Scene::Idle,
            ),
            (
                include_bytes!("../../../test/fixtures/spirit-brazier.png").as_slice(),
                Scene::Idle,
            ),
            (
                include_bytes!("../../../test/fixtures/war-plans.png").as_slice(),
                Scene::Warplan,
            ),
        ] {
            let mut image = image::load_from_memory(bytes).unwrap().into_rgba8();
            for pixel in image.pixels_mut() {
                pixel.0.swap(0, 2);
            }
            let (width, height) = (image.width() as usize, image.height() as usize);
            let class = ClassFrame::new(image.as_raw(), width, height).unwrap();
            assert!(class.activity_panel_visible());
            assert_eq!(class.gear_column_visible(), expected == Scene::Equipment);
            let mut tracker = SceneTracker::default();
            let observed = classify_pixels(image.as_raw(), width, height);
            assert_eq!(observed, expected);
            tracker.observe(observed);
            tracker.observe(observed);
            assert_eq!(tracker.stable(), expected);
        }
    }

    #[test]
    fn disconnect_is_a_character_boundary_even_with_equipment_visible() {
        use crate::character_class::{CharacterClass, ClassTracker};
        use std::time::{Duration, Instant};

        let load = |file: &str| {
            let mut image = image::open(std::path::Path::new("../../test/fixtures/realms").join(file))
                .unwrap().into_rgba8();
            assert_eq!(image.dimensions(), (2560, 1440));
            for pixel in image.pixels_mut() { pixel.0.swap(0, 2); }
            image.into_raw()
        };
        let gear = load("realm-eternal-weapons.png");
        let dialog = load("network-dialog.png");
        assert_eq!(classify_pixels(&dialog, 2560, 1440), Scene::Disconnected);
        let mut covered = gear.clone();
        for y in 498..940 {
            let row = (y * 2560 + 800) * 4..(y * 2560 + 1760) * 4;
            covered[row.clone()].copy_from_slice(&dialog[row]);
        }
        assert!(ClassFrame::new(&covered, 2560, 1440).unwrap().equipment_visible());
        let mut class = ClassTracker::default();
        let mut scenes = SceneTracker::default();
        let start = Instant::now();
        let barbarian = Some(CharacterClass::Barbarian);
        for (ms, pixels, scene, expected) in [
            (0, &gear, Scene::Idle, barbarian),
            (150, &gear, Scene::Equipment, barbarian),
            (160, &covered, Scene::Disconnected, None),
            (170, &covered, Scene::Disconnected, None),
            (180, &gear, Scene::Idle, None),
            (190, &gear, Scene::Equipment, barbarian),
        ] {
            let frame = ClassFrame::new(pixels, 2560, 1440).unwrap();
            scenes.observe_frame(classify_pixels(pixels, 2560, 1440), Some(frame));
            class.update(frame, start + Duration::from_millis(ms), scenes.stable().ends_character());
            assert_eq!(scenes.actionable(), scene);
            assert_eq!(class.confirmed(), expected);
        }
        // Keep the exact modal frame but obscure one independent region.
        // A similar button, another title or different body must not log out.
        for (x, y, w, h) in [
            (1346, 540, 35, 40), (1378, 710, 28, 30), (1190, 840, 180, 66), (860, 540, 32, 40),
        ] {
            let mut other = covered.clone();
            for row in y..y + h {
                let i = (row * 2560 + x) * 4;
                other[i..i + w * 4].fill(170);
            }
            assert_eq!(classify_pixels(&other, 2560, 1440), Scene::Equipment);
        }
    }

    #[test]
    fn character_selection_takes_priority_over_equipment() {
        let mut pixels = vec![0; WIDTH * HEIGHT * 4];
        for y in [741, 746, 751] {
            for x in 1327..=1347 {
                paint(&mut pixels, x, y, RED);
            }
        }
        for y in [21, 26, 31] {
            for x in [1760, 1788] {
                paint(&mut pixels, x, y, RED);
            }
        }
        assert_eq!(classify_pixels(&pixels, WIDTH, HEIGHT), Scene::Equipment);
        for (x, y, spacing) in [(920, 18, 19), (310, 454, 75), (1791, 1010, 64)] {
            for offset in -2..=2 {
                paint(&mut pixels, (x + offset * spacing) as usize, y, RED);
            }
        }
        assert_eq!(
            classify_pixels(&pixels, WIDTH, HEIGHT),
            Scene::CharacterSelection
        );
    }

    #[test]
    fn centered_hud_excludes_tabs_unless_the_character_panel_is_visible() {
        let mut pixels = vec![0; WIDTH * HEIGHT * 4];
        highlight_tab(&mut pixels, 1633, 116);
        assert_eq!(
            classify_pixels(&pixels, WIDTH, HEIGHT),
            Scene::SkillTree(ViewKind::Panel)
        );

        for x in 840..=1210 {
            paint(&mut pixels, x, 1027, [85; 3]);
        }
        paint(&mut pixels, 649, 1057, RED);
        for (x, y) in [(1396, 977), (1447, 998), (1446, 1116), (1396, 1137)] {
            paint(&mut pixels, x, y, [40, 53, 62]);
        }
        assert_eq!(classify_pixels(&pixels, WIDTH, HEIGHT), Scene::Idle);

        paint(&mut pixels, 2027, 80, [180; 3]);
        for y in [70, 74, 90] {
            for x in [2017, 2037] {
                paint(&mut pixels, x, y, RED);
            }
        }
        assert_eq!(
            classify_pixels(&pixels, WIDTH, HEIGHT),
            Scene::SkillTree(ViewKind::Panel)
        );
    }

    #[test]
    fn conflicting_tab_layouts_and_blank_frames_are_unknown() {
        let mut pixels = vec![0; WIDTH * HEIGHT * 4];
        assert_eq!(classify_pixels(&pixels, WIDTH, HEIGHT), Scene::Unknown);

        highlight_tab(&mut pixels, 1725, 116);
        assert!(matches!(
            classify_pixels(&pixels, WIDTH, HEIGHT),
            Scene::Paragon(_)
        ));
        highlight_tab(&mut pixels, 984, 46);
        assert_eq!(classify_pixels(&pixels, WIDTH, HEIGHT), Scene::Unknown);
    }

    #[test]
    fn switch_requires_consecutive_agreement_including_the_view() {
        let full = Scene::SkillTree(ViewKind::Fullscreen);
        let panel = Scene::SkillTree(ViewKind::Panel);
        let mut tracker = SceneTracker::default();

        for (observed, stable, pending) in [
            (full, Scene::Unknown, true),
            (full, full, false),
            (Scene::Equipment, full, true),
            (full, full, false),
            (panel, full, true),
            (Scene::Unknown, full, true),
            (panel, full, true),
            (panel, panel, false),
        ] {
            tracker.observe(observed);
            assert_eq!(tracker.stable(), stable, "observed {observed:?}");
            assert_eq!(
                tracker.needs_confirmation(),
                pending,
                "observed {observed:?}"
            );
        }
    }

    #[test]
    fn persistent_unknown_becomes_stable_and_can_recover() {
        let mut tracker = SceneTracker::default();
        for (observed, stable) in [
            (Scene::Equipment, Scene::Unknown),
            (Scene::Equipment, Scene::Equipment),
            (Scene::Unknown, Scene::Equipment),
            (Scene::Unknown, Scene::Unknown),
            (Scene::Equipment, Scene::Unknown),
            (Scene::Equipment, Scene::Equipment),
        ] {
            tracker.observe(observed);
            assert_eq!(tracker.stable(), stable, "observed {observed:?}");
        }
    }

    #[test]
    fn definite_exits_commit_immediately_and_cancel_a_pending_switch() {
        for exit in [Scene::Idle, Scene::CharacterSelection, Scene::Disconnected] {
            let mut tracker = SceneTracker::default();
            tracker.observe(Scene::Equipment);
            tracker.observe(Scene::Equipment);
            let skills = Scene::SkillTree(ViewKind::Panel);
            tracker.observe(skills);
            assert!(tracker.needs_confirmation());

            tracker.observe(exit);
            assert_eq!(tracker.stable(), exit);
            assert!(!tracker.needs_confirmation());
            tracker.observe(skills);
            assert_eq!(tracker.stable(), exit);
            tracker.observe(skills);
            assert_eq!(tracker.stable(), skills);
        }
    }
}
