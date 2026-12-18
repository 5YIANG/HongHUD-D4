use super::*;
use crate::{
    character_class::{ClassFrame, ClassTracker},
    expertise::confirmed,
    feedback::Feedback,
    scene::{classify, Scene, SceneTracker},
};
use serde_json::{json, Value};
use std::{
    path::Path,
    time::{Duration, Instant},
};

const CASES: [&str; 6] = ["shards", "pink", "vanguard", "purple", "red", "fragment"];

fn sample() -> BuildData {
    let catalog: Value =
        serde_json::from_str(include_str!("../../../../../test/fixtures/class-mechanics.json")).unwrap();
    let plan = catalog["plans"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["bd"] == "25xA")
        .unwrap();
    serde_json::from_value::<BuildData>(json!({
        "bd":plan["bd"],"title":"实测","class":plan["char"],
        "source":{"version":1,"revision":plan["revision"],"catalogs":catalog["catalogs"],"issues":[]},
        "classCatalog":{"char":plan["char"],"expertise":catalog["expertise"]},
        "variants":plan["variants"].as_array().unwrap().iter().map(|v|json!({
            "name":"方案","nodes":[],"totalPoints":0,"source":v
        })).collect::<Vec<_>>()
    }))
    .unwrap()
    .with_class_hints()
}

fn image(folder: &Path, name: &str) -> Vec<u8> {
    let mut im = image::open(folder.join(format!("{name}.png")))
        .unwrap()
        .into_rgba8();
    assert_eq!(im.dimensions(), (2560, 1440));
    for pixel in im.pixels_mut() {
        pixel.0.swap(0, 2)
    }
    im.into_raw()
}

fn frame(p: &[u8]) -> Frame<'_> {
    Frame {
        pixels: p,
        width: 2560,
        height: 1440,
    }
}

fn check(images: &Path, b: &BuildData) {
    let mut tracker = SceneTracker::default();
    let mut classes = ClassTracker::default();
    let mut now = Instant::now();
    for name in CASES {
        let p = image(images, &format!("warlock-{name}"));
        let f = frame(&p);
        let cf = ClassFrame::new(&p, 2560, 1440).unwrap();
        // Retain both tiny red strips even in the redacted fixtures. These
        // two images also trip the old bag-category and red-tab detector.
        assert_eq!(cf.equipment_visible(), matches!(name, "shards" | "pink"));
        let observed = classify(&f, cf);
        assert_eq!(observed, Scene::SoulShards, "{name}");
        assert!(!super::super::page(&f));
        tracker.observe_frame(observed, Some(cf));
        if name == "shards" {
            assert_eq!(tracker.actionable(), Scene::Idle)
        }
        tracker.observe_frame(observed, Some(cf));
        classes.update(cf, now, false);
        now += Duration::from_millis(100);
        let class = confirmed(classes.confirmed(), tracker.actionable());
        assert_eq!(class, Some(CharacterClass::Warlock));
        let blocked = name == "fragment";
        for (i, s) in SHARDS.iter().enumerate() {
            assert_eq!(s.visible(&f), !blocked || i == 0, "{name} {}", s.name);
        }
        assert_eq!(selected(&f), (!blocked).then_some(1));
        for (index, x, expected, fragment) in [
            (0, 2180, "战术大师碎片", "亵渎残片"),
            (4, 2350, "仪祭者碎片", "深渊残片"),
        ] {
            let plan = Plan::new(b, index).unwrap();
            let view = plan.read(&f, class);
            let feedback = Feedback {
                shards: view,
                ..Default::default()
            };
            assert_eq!(feedback.visible_in(tracker.actionable(), true, false), !blocked);
            assert!(!feedback.visible_in(Scene::Equipment, true, false));
            println!(
                "{name} bagProbe={} variant={} {:?}",
                cf.equipment_visible(),
                index + 1,
                view.map(|v| (v.line(), v.summary(b, index)))
            );
            if blocked {
                assert_eq!(view, None);
                continue;
            }
            let v = view.unwrap();
            assert_eq!(v.line(), (x - 48, 1023, 96));
            assert!(!v.matched());
            let text = v.summary(b, index);
            for caption in [expected, fragment, "当前为先锋碎片", "换组后再核对残片"] {
                assert!(text.contains(caption), "{text}")
            }
            assert!(plan
                .read(&f, confirmed(Some(CharacterClass::Rogue), observed))
                .is_none());
        }
    }
    tracker.observe(Scene::Equipment);
    assert_eq!(tracker.actionable(), Scene::Idle);
    assert!(confirmed(None, tracker.actionable()).is_none());
}

#[test]
fn six_real_shard_frames_keep_hover_separate_and_withdraw_on_occlusion() {
    check(Path::new("../../test/fixtures/class"), &sample());
}

#[test]
#[ignore = "requires local D4_SHARD_FRAMES and D4_IMPORT_EXPORT"]
fn complete_capture_and_desktop_selection_agree() {
    let images = std::env::var_os("D4_SHARD_FRAMES").unwrap();
    let root = std::env::var_os("D4_IMPORT_EXPORT").unwrap();
    let load = |n| {
        let bytes = std::fs::read(Path::new(&root).join(format!("25xA-{n}.json"))).unwrap();
        let s: crate::desktop_session::Selection = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(s.variant + 1, n);
        s.build.with_class_hints()
    };
    let b = load(1);
    assert_eq!(Plan::new(&b, 4), Plan::new(&load(5), 4));
    check(Path::new(&images), &b);
}

#[test]
fn missing_title_broken_wire_and_inconsistent_source_fail_closed() {
    let mut p = image(Path::new("../../test/fixtures/class"), "warlock-purple");
    let class = Some(CharacterClass::Warlock);
    let mut b = sample();
    let plan = Plan::new(&b, 0).unwrap();
    assert!(plan.read(&frame(&p), None).is_none());
    assert!(plan.read(&frame(&p[1..]), class).is_none());
    assert!(Plan::new(&b, b.variants.len()).is_none());
    let fields = &mut b.variants[0].source.as_mut().unwrap().fields;
    fields.insert(
        "expertise".into(),
        json!([
            "Warlock_ClassMechanic_Vanguard_C",
            "Warlock_ClassMechanic_Vanguard"
        ]),
    );
    b = b.with_class_hints();
    let seen = Plan::new(&b, 0).unwrap().read(&frame(&p), class).unwrap();
    assert!(seen.matched() && seen.summary(&b, 0).contains("残片待核对"));
    for keys in [
        json!([]),
        json!(["Warlock_ClassMechanic_Ritualist_A"]),
        json!([
            "Warlock_ClassMechanic_Mastermind",
            "Warlock_ClassMechanic_Ritualist_A"
        ]),
    ] {
        b.variants[0]
            .source
            .as_mut()
            .unwrap()
            .fields
            .insert("expertise".into(), keys);
        assert!(Plan::new(&b, 0).is_none());
    }
    let clear = |p: &mut [u8], x: usize, y: usize, w: usize, h: usize| {
        for v in y..y + h {
            p[(v * 2560 + x) * 4..(v * 2560 + x + w) * 4].fill(0);
        }
    };
    clear(&mut p, 2098, 1194, 20, 8);
    let v = plan.read(&frame(&p), class).unwrap();
    assert!(v.selected.is_none() && !v.matched());
    clear(&mut p, 2150, 1050, 74, 80);
    assert!(plan.read(&frame(&p), class).is_none());
    let mut p = image(Path::new("../../test/fixtures/class"), "warlock-pink");
    clear(&mut p, 2012, 117, 164, 38);
    assert!(ClassFrame::new(&p, 2560, 1440).unwrap().equipment_visible());
    assert_eq!(
        classify(&frame(&p), ClassFrame::new(&p, 2560, 1440).unwrap()),
        Scene::Unknown
    );
    for n in ["expertise-side", "eternal-assign", "eternal-tree-start"] {
        let other = image(Path::new("../../test/fixtures/class"), n);
        assert!(!tab(&frame(&other)));
        assert!(plan.read(&frame(&other), class).is_none());
    }
}
