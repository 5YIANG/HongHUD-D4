use super::*;
use crate::character_class::ClassFrame;
use crate::feedback::Feedback;
use crate::scene::{self, Scene, SceneTracker};
use serde_json::{json, Value};
use std::hint::black_box;
use std::path::Path;

fn frame(img: &image::RgbaImage) -> Frame<'_> {
    Frame {
        pixels: img.as_raw(),
        width: img.width() as usize,
        height: img.height() as usize,
    }
}
fn image(path: impl AsRef<Path>) -> image::RgbaImage {
    let mut img = image::open(path).unwrap().into_rgba8();
    for pixel in img.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    img
}
fn screenshot() -> image::RgbaImage {
    image("../../test/fixtures/mercenary/eternal-mercenary.png")
}

fn build(id: &str) -> BuildData {
    let raw: Value = serde_json::from_str(include_str!("../../../../test/baselines/mercenary-11.json")).unwrap();
    build_from(&raw, id)
}

fn build_from(raw: &Value, id: &str) -> BuildData {
    let plan = raw["plans"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["bd"] == id)
        .unwrap();
    let variants: Vec<_> = plan["choices"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(i, p)| json!({"source":{"number":i+1,"mercenary":p},"name":"test","nodes":[],"totalPoints":0}))
        .collect();
    serde_json::from_value(json!({"bd":id,"title":"test","source":{"version":1,"revision":plan["revision"],"catalogs":{"mercenary":raw["url"]},"issues":[]},
        "variants":variants,"mercenaryCatalog":raw["catalog"]})).unwrap()
}

#[test]
fn real_home_keeps_both_roles_separate_when_switching_plans() {
    let img = screenshot();
    let f = frame(&img);
    let class = ClassFrame::new(f.pixels, f.width, f.height).unwrap();
    assert_eq!(scene::classify(&f, class), Scene::Mercenary);
    let b = build("25BM");
    let plan = Plan::new(&b, 4).unwrap();
    assert_eq!(plan.primary, RAHEIR.0);
    assert_eq!(plan.selected, [2, 5, 9, 15]);
    let view = plan.read(&f).unwrap();
    assert_eq!(
        view.summary(),
        "主佣兵 拉赫尔已激活 · 符合攻略  |  援兵 奥德金已激活 · 攻略选瓦尔亚纳"
    );
    assert_eq!(
        view.marks(),
        [
            Some(Mark::Line {
                x: 2006,
                y: 414,
                w: 67,
                matched: true
            }),
            Some(Mark::Line {
                x: 1919,
                y: 868,
                w: 44,
                matched: false
            }),
            None,
            None,
            None,
            None
        ]
    );
    let both = Plan::new(&b, 3).unwrap().read(&f).unwrap();
    assert_eq!(both.summary().matches("符合攻略").count(), 2);
    let other = Plan::new(&build("25Cq"), 3).unwrap().read(&f).unwrap();
    assert_eq!(
        other.summary(),
        "主佣兵 拉赫尔已激活 · 攻略选苏波  |  援兵 奥德金已激活 · 攻略选拉赫尔"
    );
    assert_eq!(
        other.marks()[0],
        Some(Mark::Line {
            x: 1925,
            y: 376,
            w: 158,
            matched: false
        })
    );
    assert_eq!(other.marks()[1], view.marks()[1]);
    assert_eq!(
        Plan::new(&build("25At"), 5)
            .unwrap()
            .read(&f)
            .unwrap()
            .marks()[1],
        None
    );
    assert!(Plan::new(&build("25xz"), 5).is_none());
    assert!(Plan::new(&b, 9).is_none());
    let feedback = Feedback {
        mercenary: Some(view),
        ..Default::default()
    };
    assert_eq!(feedback.summary(), view.summary());
    let mut tracker = SceneTracker::default();
    tracker.observe(Scene::Mercenary);
    assert!(!feedback.visible_in(tracker.actionable(), true, false));
    tracker.observe(Scene::Mercenary);
    assert!(feedback.visible_in(tracker.actionable(), true, false));
    assert!(!feedback.visible_in(tracker.actionable(), false, false));
    assert!(!feedback.visible_in(tracker.actionable(), true, true));
    tracker.observe(Scene::Equipment);
    assert!(!feedback.visible_in(tracker.actionable(), true, false));
    tracker.observe(Scene::Equipment);
    assert!(!feedback.visible_in(tracker.actionable(), true, false));
    assert!(!Feedback::default().visible_in(Scene::Mercenary, true, false));
}

fn erase(img: &mut image::RgbaImage, x: u32, y: u32, w: u32, h: u32) {
    for v in y..y + h {
        for u in x..x + w {
            img.put_pixel(u, v, image::Rgba([0; 4]));
        }
    }
}

#[test]
fn season_and_eternal_active_rows_are_read_afresh_in_both_directions() {
    let season = image("../../test/fixtures/mercenary/season-mercenary.png");
    let eternal = screenshot();
    let f = frame(&season);
    assert_eq!(
        scene::classify(&f, ClassFrame::new(f.pixels, f.width, f.height).unwrap()),
        Scene::Mercenary
    );
    let b = build("25BM");
    let plan = Plan::new(&b, 4).unwrap();
    let view = plan.read(&f).unwrap();
    assert_eq!(
        view.summary(),
        "主佣兵 拉赫尔已激活 · 符合攻略  |  援兵 瓦尔亚纳已激活 · 符合攻略"
    );
    assert_eq!(
        view.marks()[1],
        Some(Mark::Line {
            x: 2001,
            y: 906,
            w: 91,
            matched: true
        })
    );
    let other = plan.read(&frame(&eternal)).unwrap();
    assert_eq!(other.marks()[0], view.marks()[0]);
    assert_ne!(other.marks()[1], view.marks()[1]);
    assert_eq!(plan.read(&f), Some(view));
    let fourth = Plan::new(&b, 3).unwrap().read(&f).unwrap();
    assert_eq!(fourth.marks()[1], other.marks()[1]);
    assert!(fourth.summary().ends_with("瓦尔亚纳已激活 · 攻略选奥德金"));
    let neither = Plan::new(&build("25Cq"), 3).unwrap().read(&f).unwrap();
    assert_eq!(
        neither.summary(),
        "主佣兵 拉赫尔已激活 · 攻略选苏波  |  援兵 瓦尔亚纳已激活 · 攻略选拉赫尔"
    );
    assert_eq!(
        Plan::new(&build("25At"), 5)
            .unwrap()
            .read(&f)
            .unwrap()
            .marks()[1],
        None
    );

    // A missing fourth character or a portrait from the other domain is ambiguous.
    let mut covered = season.clone();
    erase(&mut covered, 2073, 880, 24, 24);
    let primary_only = plan.read(&frame(&covered)).unwrap();
    assert_eq!(primary_only.marks()[0], view.marks()[0]);
    assert_eq!(primary_only.marks()[1], None);
    for (name, portrait) in [(&season, &eternal), (&eternal, &season)] {
        let mut mixed = name.clone();
        for y in 840..920 {
            for x in 1772..1852 {
                mixed.put_pixel(x, y, *portrait.get_pixel(x, y));
            }
        }
        assert_eq!(plan.read(&frame(&mixed)), Some(primary_only));
    }
}

#[test]
fn active_requires_the_tab_title_role_name_face_and_own_row() {
    let img = screenshot();
    let plan = Plan::new(&build("25BM"), 4).unwrap();
    for (x, y, w, h) in [(2415, 11, 59, 54), (1680, 22, 91, 34), (2028, 117, 127, 39)] {
        let mut covered = img.clone();
        erase(&mut covered, x, y, w, h);
        assert!(plan.read(&frame(&covered)).is_none());
    }
    let mut old = frame(&img);
    old.width = 2559;
    assert!(!tab(&old));
    old.width = 2560;
    old.pixels = &old.pixels[..4096];
    assert!(!tab(&old));
    for row in 0..=1 {
        for (x, y, w, h) in [
            (1910, 345, 179, 33),
            (1910, 382, 68, 31),
            (1997, 382, 83, 31),
            (1770, 345, 95, 69),
            (1910, 437, 152, 16),
        ] {
            let mut covered = img.clone();
            erase(&mut covered, x, y + 492 * row, w, h);
            let view = plan.read(&frame(&covered)).unwrap();
            let marks = view.marks();
            assert_eq!(marks[row as usize], None, "row {row}, {x},{y}");
            assert!(marks[1 - row as usize].is_some());
            assert!(!view
                .summary()
                .contains(if row == 0 { "拉赫尔" } else { "奥德金" }));
        }
    }
    let mut hidden = img.clone();
    erase(&mut hidden, 1910, 382, 68, 31);
    erase(&mut hidden, 1910, 874, 68, 31);
    assert!(plan.read(&frame(&hidden)).is_none());
    // The correct name alone does not prove who occupies either role.
    let mut swapped = img.clone();
    for y in 0..77 {
        for x in 0..80 {
            swapped.put_pixel(1776 + x, 348 + y, *img.get_pixel(1772 + x, 840 + y));
            swapped.put_pixel(1772 + x, 840 + y, *img.get_pixel(1776 + x, 348 + y));
        }
    }
    assert!(plan.read(&frame(&swapped)).is_none());
}

#[test]
#[ignore = "negative 1440p tabs, panels and real 55 desktop selections"]
fn live_snapshots_and_separate_tabs() {
    let dir = |k| std::path::PathBuf::from(std::env::var_os(k).unwrap());
    let img = screenshot();
    let f = frame(&img);
    let season = image("../../test/fixtures/mercenary/season-mercenary.png");
    let mut count = [0; 5];
    let mut seasonal_support = [0; 2];
    let reinforcement = image("../../test/fixtures/mercenary/season-reinforce.png");
    let mut slots = [0; 3];
    let tree = image("../../test/fixtures/mercenary/eternal-raheir.png");
    let mut routes = std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(dir("D4_IMPORT_EXPORT")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let sel: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        count[0] += 1;
        let Some(plan) = Plan::new(&sel.build, sel.variant) else {
            continue;
        };
        if let Some(view) = plan.read(&frame(&reinforcement)) {
            let marks = view.marks();
            assert_eq!(plan.targets[1], Some(VARYANA.1));
            match marks[0] {
                Some(Mark::Ring { matched: true, .. }) => slots[0] += 1,
                Some(Mark::Ring { matched: false, .. }) => slots[1] += 1,
                _ => panic!("expected a confirmed or target skill"),
            }
            slots[2] += usize::from(marks[1].is_some());
        }
        let tree_view = plan.read(&frame(&tree));
        if plan.primary == RAHEIR.0 {
            let view = tree_view.unwrap();
            let marks = view.marks();
            assert_eq!(marks.iter().flatten().count(), 4);
            let confirmed = marks
                .into_iter()
                .flatten()
                .filter(|mark| matches!(mark, Mark::Ring { matched: true, .. }))
                .count();
            assert_eq!(
                confirmed,
                if plan.selected == [2, 5, 9, 15] { 4 } else { 0 }
            );
            *routes.entry(plan.selected.clone()).or_insert(0) += 1;
        } else {
            assert_eq!(tree_view, None);
        }
        let marks = plan.read(&f).unwrap().marks();
        let seasonal = plan.read(&frame(&season)).unwrap().marks();
        assert_eq!(seasonal[0], marks[0]);
        assert_eq!(seasonal[1].is_some(), marks[1].is_some());
        if let Some(Mark::Line { matched, .. }) = seasonal[1] {
            seasonal_support[0] += 1;
            seasonal_support[1] += usize::from(matched);
        }
        for i in 0..2 {
            if let Some(Mark::Line { matched, .. }) = marks[i] {
                count[1 + 2 * i] += 1;
                count[2 + 2 * i] += usize::from(matched);
            }
        }
    }
    println!("snapshots, primary, matching primary, support, matching support {count:?}");
    assert_eq!(count, [55, 52, 19, 46, 14]);
    println!("season support, matching support {seasonal_support:?}");
    assert_eq!(seasonal_support, [46, 6]);
    println!("matching skill, target skill, matching time {slots:?}");
    assert_eq!(slots, [1, 5, 5]);
    assert_eq!(
        routes,
        std::collections::BTreeMap::from([
            (vec![1, 3, 7, 11], 7),
            (vec![1, 4, 8, 14], 1),
            (vec![2, 5, 9, 15], 11)
        ])
    );
    let all: Vec<_> = [
        (
            "D4_MERCENARY_FRAMES",
            [
                "eternal-raheir",
                "eternal-raheir-choice",
                "eternal-raheir-inspire",
                "eternal-aldkin",
                "eternal-sockets",
                "eternal-expertise",
            ],
        ),
        (
            "D4_SKILL_FRAMES",
            [
                "tree-side",
                "tree-full",
                "assign",
                "assign-kick",
                "pad-paragon-34",
                "expertise-axe",
            ],
        ),
    ]
    .into_iter()
    .flat_map(|(k, names)| names.into_iter().map(move |name| (k, name)))
    .collect();
    for (key, name) in all {
        let other = image(dir(key).join(format!("{name}.png")));
        let frame = frame(&other);
        assert!(!(tab(&frame) && home(&frame)), "{name}");
        if !name.starts_with("eternal-raheir") {
            assert!(!page(&frame), "{name}");
        }
        if name.starts_with("eternal-raheir") || name == "eternal-aldkin" {
            assert!(tab(&frame), "{name}");
        }
    }
    let plan = Plan::new(&build("25BM"), 4).unwrap();
    let other = image("../../test/fixtures/equipment/inventory-restored.png");
    let other = frame(&other);
    for (label, frame) in [
        ("home", f),
        ("season", frame(&season)),
        ("reinforcement", frame(&reinforcement)),
        ("inventory", other),
    ] {
        let t = std::time::Instant::now();
        for _ in 0..5000 {
            black_box(plan.read(black_box(&frame)));
        }
        println!(
            "{label} read avg {:.4} us",
            t.elapsed().as_secs_f64() * 200.
        );
    }
}

#[test]
fn raheir_ignores_the_free_trait_and_only_counts_the_current_frames_red_rims() {
    let img = image("../../test/fixtures/mercenary/eternal-raheir.png");
    let f = frame(&img);
    assert_eq!(
        scene::classify(&f, ClassFrame::new(f.pixels, f.width, f.height).unwrap()),
        Scene::Mercenary
    );
    let b = build("25BM");
    let plan = Plan::new(&b, 4).unwrap();
    let view = plan.read(&f).unwrap();
    println!("{view:?} {:?}", view.marks());
    assert_eq!(view.summary(), "拉赫尔 · 攻略技能确认已选 4/4");
    let centers: Vec<_> = view
        .marks()
        .into_iter()
        .flatten()
        .map(|mark| match mark {
            Mark::Ring {
                x,
                y,
                matched: true,
                ..
            } => (x, y),
            _ => panic!("unconfirmed target"),
        })
        .collect();
    assert_eq!(
        centers,
        [(2251, 595), (2173, 705), (2173, 924), (2173, 1117)]
    );
    for other in [
        Plan::new(&b, 1).unwrap(),
        Plan::new(&build("26c7"), 0).unwrap(),
    ] {
        let view = other.read(&f).unwrap();
        assert_eq!(
            view.summary(),
            "拉赫尔 · 攻略技能确认已选 0/4 · 金圈为攻略目标"
        );
        assert_eq!(view.marks().into_iter().flatten().count(), 4);
    }
    assert!(Plan::new(&build("25Cq"), 3).unwrap().read(&f).is_none());
    let mut covered = img.clone();
    erase(&mut covered, 2140, 675, 66, 64);
    let partial = plan.read(&frame(&covered)).unwrap();
    assert_eq!(
        partial.summary(),
        "拉赫尔 · 攻略技能确认已选 3/4 · 1 处待核"
    );
    assert_eq!(partial.marks().into_iter().flatten().count(), 3);
    let choice = image("../../test/fixtures/mercenary/eternal-raheir-choice.png");
    assert_eq!(plan.read(&frame(&choice)), Some(view));
    assert!(Plan::new(&b, 1).unwrap().read(&frame(&choice)).is_none());
    for (x, y) in [(2040, 158), (2010, 249), (1820, 326)] {
        let mut other = img.clone();
        erase(&mut other, x, y, 80, 29);
        assert!(!page(&frame(&other)));
        assert!(plan.read(&frame(&other)).is_none());
    }
}

#[test]
fn reinforcement_separates_equipped_skill_and_timing_from_alternatives() {
    let b = build("25BM");
    let fifth = Plan::new(&b, 4).unwrap();
    let shock = Plan::new(&build("26c7"), 0).unwrap();
    let skill = Some(Mark::Ring {
        x: 2096,
        y: 572,
        radius: 69,
        matched: true,
    });
    let blood = Some(Mark::Ring {
        x: 2376,
        y: 1009,
        radius: 57,
        matched: false,
    });
    let time = Some(Mark::Ring {
        x: 2096,
        y: 743,
        radius: 83,
        matched: true,
    });
    for suffix in ["", "-skill", "-time", "-blood", "-choices", ""] {
        let img = image(format!(
            "../../test/fixtures/mercenary/season-reinforce{suffix}.png"
        ));
        let f = frame(&img);
        let scene = scene::classify(&f, ClassFrame::new(f.pixels, f.width, f.height).unwrap());
        if suffix == "-blood" {
            assert_ne!(scene, Scene::Mercenary);
            assert_eq!(fifth.read(&f), None);
            assert_eq!(shock.read(&f), None);
            continue;
        }
        assert_eq!(scene, Scene::Mercenary);
        let view = fifth.read(&f).unwrap();
        // Opening the timing choices replaces all six skill icons. The
        // slotted values remain visible but the target is no longer there.
        let candidate = if suffix == "-choices" { None } else { blood };
        assert_eq!(view.marks(), [candidate, time, None, None, None, None]);
        assert_eq!(
            view.summary(),
            "瓦尔亚纳 · 当前震荡波，攻略选嗜血  |  战斗中施放任意技能 · 时机相符"
        );
        let current = shock.read(&f).unwrap();
        assert_eq!(current.marks(), [skill, None, None, None, None, None]);
        assert_eq!(current.summary(), "瓦尔亚纳 · 当前震荡波 · 技能相符");
        assert_eq!(Plan::new(&b, 3).unwrap().read(&f), None);
        assert_eq!(Plan::new(&build("25Cq"), 3).unwrap().read(&f), None);
        assert_eq!(Plan::new(&build("25At"), 5).unwrap().read(&f), None);
    }
}

#[test]
fn concealed_reinforcement_slots_are_independent_of_each_other_and_the_list() {
    let img = image("../../test/fixtures/mercenary/season-reinforce.png");
    let plan = Plan::new(&build("25BM"), 4).unwrap();
    let marks = plan.read(&frame(&img)).unwrap().marks();
    for (x, y, w, h) in [
        (1997, 236, 80, 8),
        (2020, 158, 157, 30),
        (2011, 248, 54, 24),
        (1744, 324, 150, 24),
    ] {
        let mut hidden = img.clone();
        erase(&mut hidden, x, y, w, h);
        assert_eq!(plan.read(&frame(&hidden)), None);
    }
    for (x, y, w, h) in [(2060, 538, 72, 68), (2088, 514, 16, 11)] {
        let mut hidden = img.clone();
        erase(&mut hidden, x, y, w, h);
        let partial = plan.read(&frame(&hidden)).unwrap();
        assert_eq!(partial.marks()[0], None);
        assert_eq!(partial.marks()[1], marks[1]);
        assert!(!partial.summary().contains("震荡波"));
        erase(&mut hidden, 2070, 720, 52, 52);
        assert_eq!(plan.read(&frame(&hidden)), None);
    }
    for (x, y, w, h) in [(2070, 720, 52, 52), (2025, 736, 15, 14)] {
        let mut hidden = img.clone();
        erase(&mut hidden, x, y, w, h);
        let partial = plan.read(&frame(&hidden)).unwrap();
        assert_eq!(partial.marks()[0], marks[0]);
        assert_eq!(partial.marks()[1], None);
        assert!(!partial.summary().contains("时机"));
    }
    for i in 0..5 {
        let mut swapped = img.clone();
        for y in 973..1046 {
            for x in 2340..2412 {
                swapped.put_pixel(x, y, *img.get_pixel(x - 120 * (i + 1), y));
            }
        }
        let partial = plan.read(&frame(&swapped)).unwrap();
        assert_eq!(partial.marks()[0], None);
        assert_eq!(partial.marks()[1], marks[1]);
    }
}

#[test]
fn reinforcement_catalog_changes_do_not_invent_an_unobserved_skill_or_trigger() {
    let img = image("../../test/fixtures/mercenary/season-reinforce.png");
    let f = frame(&img);
    let mut raw: Value = serde_json::from_str(include_str!("../../../../test/baselines/mercenary-11.json")).unwrap();
    let time = raw["catalog"]["opportunities"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|v| v["key"] == "Opportunity_Cast_When_Available")
        .unwrap();
    time["icon"] = json!(123);
    let read = |raw: &Value| Plan::new(&build_from(raw, "25BM"), 4).unwrap().read(&f);
    let partial = read(&raw).unwrap();
    assert!(partial.marks()[0].is_some());
    assert!(partial.marks()[1].is_none());
    let nodes = raw["catalog"]["members"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|v| v["key"] == VARYANA.0)
        .unwrap()["nodes"]
        .as_array_mut()
        .unwrap();
    let active = nodes.iter_mut().find(|n| n["id"] == 7).unwrap();
    active["skill"]["icon"] = json!(3619402085u32);
    assert!(read(&raw).is_none());
}
