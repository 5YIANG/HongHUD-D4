use super::*;
use crate::scene::SceneTracker;
use build_data::GearAffixes;

mod baseline;
mod browse;

const CASES: [(&str, &str, &str); 2] = [
    ("25cq-pants.png", "汹涌风暴骨织裙甲", "裤子"),
    ("25cq-helm.png", "路西昂之冠", "头盔"),
];

fn screenshot(file: &str) -> image::RgbaImage {
    let mut image = image::open(Path::new("../../test/fixtures").join(file))
        .unwrap()
        .into_rgba8();
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    image
}

#[test]
fn both_25cq_screens_enter_equipment_and_locate_the_tooltip() {
    for (file, _, _) in CASES {
        let image = screenshot(file);
        let (w, h) = (image.width() as usize, image.height() as usize);
        let pixels = image.as_raw();
        let frame = paragon::Frame {
            pixels,
            width: w,
            height: h,
        };
        let class = ClassFrame::new(pixels, w, h).unwrap();
        assert_eq!(scene::classify(&frame, class), Scene::Equipment, "{file}");
        let cards = affix_card::CardLocator::default()
            .find::<false>(pixels, (w, h), 1930)
            .expect("expected the tooltip next to the equipped slot");
        assert!((cards.hovered.x - 1270).abs() < 20, "{file}");
    }
}

#[test]
fn resize_occlude_and_restore_do_not_inherit_a_previous_tooltip() {
    let original = screenshot("25cq-helm.png");
    let smaller = image::imageops::resize(&original, 1920, 1200, image::imageops::FilterType::Triangle);
    // Change the size of just the UI at the same framebuffer resolution. An
    // unsupported independent scale must never inherit the prior location.
    let mut inset = image::RgbaImage::new(2560, 1600);
    image::imageops::replace(&mut inset, &smaller, 640, 0);
    let obscured = image::RgbaImage::new(2560, 1600);
    let mut locator = affix_card::CardLocator::default();
    let mut pages = SceneTracker::default();
    for (image, expected_x) in [
        (&original, Some(1270)), (&smaller, Some(953)), (&original, Some(1270)),
        (&inset, None), (&obscured, None), (&original, Some(1270)),
    ] {
        let size = (image.width() as usize, image.height() as usize);
        let frame = paragon::Frame { pixels: image.as_raw(), width: size.0, height: size.1 };
        let class = ClassFrame::new(frame.pixels, size.0, size.1).unwrap();
        let observed = scene::classify(&frame, class);
        pages.observe_frame(observed, Some(class));
        if expected_x.is_none() { assert_ne!(pages.actionable(), Scene::Equipment); }
        pages.observe_frame(observed, Some(class));
        let located = (pages.actionable() == Scene::Equipment).then(|| {
            locator.find::<false>(frame.pixels, size, (size.0 * 3 / 4) as i32)
        }).flatten();
        match expected_x {
            Some(x) => assert!((located.unwrap().hovered.x - x).abs() <= 20, "{size:?}"),
            None => assert!(located.is_none()),
        }
    }
}

#[test]
#[ignore = "requires packaged onnxruntime.dll next to the test executable"]
fn both_25cq_screens_highlight_matching_affixes() {
    // Targets from 25Cq, 折磨12电暴风雪速刷. Keep the replay independent of live imports.
    for (file, title, slot) in CASES {
        let (labels, missing, centers): (&[&str], &[&str], &[i32]) = if slot == "裤子" {
            (
                &["点智力", "生命上限", "护甲值", "点全元素抗性"],
                &["生命上限", "点全元素抗性"],
                &[415, 615, 653, 846, 882, 948, 983],
            )
        } else {
            (
                &[
                    "资源消耗减免",
                    "点智力",
                    "生命上限",
                    "护甲值",
                    "冷却时间缩减",
                ],
                &["护甲值", "冷却时间缩减"],
                &[425, 465, 544],
            )
        };
        let targets = [GearAffixes {
            slot: slot.into(),
            item_power: None, effects: None,
            name: if slot == "裤子" { "汹涌风暴威能" } else { title }.into(),
            unresolved: 0,
            labels: labels.iter().map(|s| s.to_string()).collect(),
        }];
        let image = screenshot(file);
        let size = (image.width() as usize, image.height() as usize);
        let mut scanner = affix::AffixScanner::new(Path::new("../../data"), false);
        let started = Instant::now();
        let deadline = started + Duration::from_secs(15);
        loop {
            scanner.update(image.as_raw(), size, &targets, true, 1930, true, None);
            if let Some(view) = scanner.views()[0] {
                assert_eq!(view.title, title);
                assert_eq!(view.missing, missing);
                assert_eq!(view.rows.len(), centers.len());
                for y in centers {
                    assert!(
                        view.rows
                            .iter()
                            .any(|row| row.y <= *y && *y < row.y + row.h),
                        "{file} y={y}"
                    );
                }
                if slot == "裤子" {
                    assert!(view.rows.iter().all(|row| row.y + row.h <= 1023));
                }
                println!("{file} scanner_ready_ms={:.1} scans={}", started.elapsed().as_secs_f64() * 1000.0, scanner.scans_started());
                break;
            }
            assert!(Instant::now() < deadline, "{file}: {:?}", scanner.issue());
            thread::sleep(Duration::from_millis(25));
        }
    }
    telemetry::flush();
}

#[test]
#[ignore = "requires ONNX Runtime and the desktop round trip in D4_IMPORT_EXPORT"]
fn item_power_on_real_cards_and_exported_targets() {
    let root = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
    let mut scanner = affix::AffixScanner::new(Path::new("../../data"), true);
    // Values and the left ink edge + y center of each original power line,
    // in role order. The last two are alternate targets on the same image,
    // outside class detection, to check an explicit 850 and empty mods.
    for (plan, file, cursor, target, anchors) in [
        ("25Cq-4", "25cq-helm.png", 1930, 900, &[(850, 1322, 314)][..]),
        ("25Cq-4", "25cq-pants.png", 1930, 900, &[(850, 1322, 504)]),
        ("25BM-5", "blacksmith-compare.jpg", 925, 900, &[(409, 709, 255), (714, 493, 255)]),
        ("25BM-6", "controller-inventory.jpg", 720, 900, &[(850, 449, 107), (900, 233, 107)]),
        ("25BM-6", "controller-stash.jpg", 38, 900, &[(900, 80, 91), (900, 296, 91)]),
        ("25xA-1", "25cq-helm.png", 1930, 850, &[(850, 1322, 314)]),
        ("25Cq-1", "25cq-helm.png", 1930, 666, &[(850, 1322, 314)]),
    ] {
        let raw = std::fs::read(root.join(format!("{plan}.json"))).unwrap();
        let selection: Selection = serde_json::from_slice(&raw).unwrap();
        selection.build.validate_selection(selection.variant).unwrap();
        let build = selection.build.with_item_power();
        let targets = &build.variants[selection.variant].gear_affixes;
        scanner.clear();
        scanner.set_build(&build, build.core_affixes.clone());
        let image = screenshot(file);
        let size = (image.width() as usize, image.height() as usize);
        let scale = (size.1 as f32 / 1152.0).clamp(0.65, 2.5);
        let start = Instant::now();
        let mut next = start;
        let mut seen = [false; 2];
        while start.elapsed() < Duration::from_millis(1200) {
            let now = Instant::now();
            let fresh = now >= next;
            if fresh { next = now + Duration::from_millis(30); }
            scanner.update(image.as_raw(), size, targets, true, cursor, fresh, Some(start));
            for (i, view) in scanner.views().into_iter().enumerate() {
                let Some(view) = view else { continue };
                let (value, x, y) = anchors[i];
                let marker = view.power_marker(scale);
                if !seen[i] {
                    println!("{plan} {file} side={i} ready_ms={:.3} power={:?} marker={marker:?}",
                        start.elapsed().as_secs_f64() * 1000.0, view.item_power());
                }
                assert_eq!(view.item_power(), Some((value, target)), "{plan} {file} {i}");
                assert_eq!(marker.is_some(), value == target);
                if let Some(r) = marker {
                    assert!(r.x + r.w < x && r.x > x - 24 && r.y <= y && y < r.y + r.h);
                }
                seen[i] = true;
            }
            if seen[..anchors.len()].iter().all(|&v| v) { break; }
            thread::sleep(Duration::from_millis(2));
        }
        assert!(seen[..anchors.len()].iter().all(|&v| v), "{file} {seen:?} {:?}", scanner.issue());
    }
}
