use super::*;
use crate::character_class::ClassFrame;
use crate::feedback::Feedback;
use crate::scene::{self, Scene, SceneTracker};
use std::path::Path;

fn open(file: &str) -> image::RgbaImage {
    let mut img = image::open(Path::new("../../test/fixtures").join(file))
        .unwrap()
        .into_rgba8();
    for p in img.pixels_mut() {
        p.0.swap(0, 2);
    }
    img
}

fn wheel(suffix: &str) -> image::RgbaImage {
    open(&format!("talisman/season-talisman{suffix}.png"))
}

fn frame(img: &image::RgbaImage) -> Frame<'_> {
    Frame {
        pixels: img.as_raw(),
        width: img.width() as usize,
        height: img.height() as usize,
    }
}

fn classify(f: &Frame<'_>) -> Scene {
    scene::classify(f, ClassFrame::new(f.pixels, f.width, f.height).unwrap())
}

#[test]
fn tall_cards_need_the_selected_tab_and_both_visible_wheel_ornaments() {
    for suffix in ["-ancestral", "-ancestral-star"] {
        let img = wheel(suffix);
        let f = frame(&img);
        assert_eq!(classify(&f), Scene::Talisman);
        assert_eq!(example().read(&f).unwrap().locks, 0);
        // The same popup also covers the character title. No remembered
        // page or isolated tab is enough to continue reading it.
        for (x, y, w, h) in [(2345, 376, 72, 69), (2270, 831, 92, 53), (2260, 896, 50, 55)] {
            let mut covered = img.clone();
            for i in x..x + w {
                for j in y..y + h {
                    covered.get_pixel_mut(i, j).0 = [0; 4];
                }
            }
            let f = frame(&covered);
            if tab(&f) {
                assert_eq!(classify(&f), Scene::Unknown);
            }
            assert_ne!(classify(&f), Scene::Talisman);
            assert_ne!(classify(&f), Scene::Equipment);
            assert!(example().read(&f).is_none());
        }
    }
    assert_eq!(classify(&frame(&wheel("-unique"))), Scene::Talisman);
}

fn example() -> Plan {
    Plan {
        seal: Some("封印甲".into()),
        charms: vec![("神符乙".into(), Some("Set".into()))],
        groups: "神符乙".into(),
        partial: false,
    }
}

#[test]
fn lock_evidence_is_local_and_never_equals_equipment() {
    let plan = example();
    for suffix in [
        "",
        "-lock",
        "-top",
        "-seal-clean",
        "-wide",
        "-compare",
        "-seals",
    ] {
        let img = wheel(suffix);
        let f = frame(&img);
        assert_eq!(classify(&f), Scene::Talisman, "{suffix}");
        let view = plan.read(&f).unwrap();
        if suffix == "-compare" {
            assert_eq!(view.locks, 0);
            assert_eq!(view.status(), "锁定与已装待核");
        } else if suffix == "-seals" {
            assert!(!tab(&f));
            assert_eq!(view.lock_centers().collect::<Vec<_>>(), [(2266, 415)]);
        } else {
            assert_eq!(
                view.lock_centers().collect::<Vec<_>>(),
                [(2266, 415), (2088, 712)]
            );
        }
        let feedback = Feedback {
            talisman: Some(view),
            ..Default::default()
        };
        assert!(feedback.visible_in(Scene::Talisman, true, false));
        assert!(!feedback.visible_in(Scene::Talisman, true, true));
        assert!(!feedback.visible_in(Scene::Talisman, false, false));
        assert!(!feedback.visible_in(Scene::Equipment, true, false));
        assert!(!feedback.visible_in(Scene::Unknown, true, false));
        assert!(!Feedback::default().visible_in(Scene::Talisman, true, false));
    }
}

#[test]
fn partial_occlusion_and_page_changes_withdraw_old_hints() {
    let plan = example();
    let mut img = wheel("");
    let mut tracker = SceneTracker::default();
    let initial = classify(&frame(&img));
    tracker.observe(initial);
    tracker.observe(initial);
    assert_eq!(tracker.actionable(), Scene::Talisman);
    // Cover one shackle and then the other lock's lower body.
    for (x, y, locks) in [(2250, 391, 2), (2070, 714, 0)] {
        for i in x..x + 36 {
            for j in y..y + 23 {
                img.get_pixel_mut(i, j).0 = [0; 4];
            }
        }
        assert_eq!(plan.read(&frame(&img)).unwrap().locks, locks);
    }
    for x in 2010..2130 {
        for y in 193..232 {
            img.get_pixel_mut(x, y).0 = [0; 4];
        }
    }
    // Like the sixth column comparison, the crown alone is obscured.
    assert_eq!(classify(&frame(&img)), Scene::Talisman);
    for x in 2350..2415 {
        for y in 381..440 {
            img.get_pixel_mut(x, y).0 = [0; 4];
        }
    }
    let f = frame(&img);
    assert!(tab(&f));
    assert_eq!(classify(&f), Scene::Unknown);
    assert!(plan.read(&f).is_none());
    tracker.observe(classify(&f));
    assert_eq!(tracker.actionable(), Scene::Idle);
    assert!(plan
        .read(&Frame {
            pixels: &[],
            width: 2560,
            height: 1440
        })
        .is_none());
    assert!(plan
        .read(&Frame {
            pixels: f.pixels,
            width: 2048,
            height: 1152
        })
        .is_none());
}

#[test]
fn other_character_tabs_never_show_the_wheel() {
    for file in [
        "equipment/inventory-restored.png",
        "equipment/helm-combo.png",
        "mercenary/eternal-mercenary.png",
        "controller-inventory.jpg",
        "controller-stash.jpg",
        "war-plans.png",
        "temper/temper-defense.png",
    ] {
        let img = open(file);
        let f = frame(&img);
        assert!(!tab(&f), "{file}");
        assert!(example().read(&f).is_none(), "{file}");
        assert_ne!(classify(&f), Scene::Talisman, "{file}");
    }
}

#[test]
#[ignore = "55 public selections in D4_IMPORT_EXPORT"]
fn all_selected_talismans_and_partial_targets() {
    let root = std::env::var_os("D4_IMPORT_EXPORT").unwrap();
    let img = wheel("");
    let f = frame(&img);
    let mut counts = [0; 4];
    for entry in std::fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let mut selection: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let i = selection.variant;
        let build = &mut selection.build;
        counts[0] += 1;
        let Some(plan) = Plan::new(build, i) else {
            counts[1] += 1;
            continue;
        };
        let view = plan.read(&f).unwrap();
        let text = plan.summary(view);
        assert!(!plan.partial);
        assert!(text.ends_with("可见 2 处锁定 · 已装待核"));
        assert!(!text.contains("激活"));
        counts[2] += usize::from(plan.seal.is_some());
        counts[3] += plan.charms.len();
        if build.bd == "25BM" && i == 4 {
            assert_eq!(text,"攻略封印 先祖赫拉迪姆封印  |  攻略神符 6 枚 · 狂战士炼狱 ×3、赛斯切隆怒火 ×2、焚炉  |  可见 2 处锁定 · 已装待核");
            let other = Plan::new(build, 1).unwrap();
            let changed = other.summary(other.read(&f).unwrap());
            for name in ["焚炉", "命运之拳", "血狂神像"] {
                assert!(changed.contains(name));
            }
            assert_ne!(text, changed);
            // Swapping website slots never moves a physical lock.
            let raw = build.variants[i]
                .source
                .as_mut()
                .unwrap()
                .fields
                .get_mut("charms")
                .unwrap();
            raw.as_array_mut().unwrap().swap(1, 2);
            assert_eq!(Plan::new(build, i).unwrap().read(&f), Some(view));
            let raw = build.variants[i]
                .source
                .as_mut()
                .unwrap()
                .fields
                .get_mut("charms")
                .unwrap();
            raw[0]["icon"] = serde_json::json!(0);
            let broken = Plan::new(build, i).unwrap();
            assert!(broken.seal.is_none() && broken.partial);
            assert_eq!(broken.charms.len(), 6);
            build.source = None;
            assert!(Plan::new(build, i).is_none());
        }
    }
    assert_eq!(counts, [55, 7, 48, 270]);
}
