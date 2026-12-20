//! Continuous scanner replay. Use the two 25Cq tune sources from 02.
//! Keep the scanner, targets and worker alive throughout the route. A
//! synthetic reorder exchanges the items under two fixed pointer locations.
//! No inventory input, live game, or destructive operation is involved.
use super::*;
use image::{imageops, RgbaImage};

const SIZE: (usize, usize) = (2560, 1600);
const STEP: Duration = Duration::from_millis(35);
const WINDOW: Duration = Duration::from_millis(1200);
const SHIFT: i32 = 600;

fn moved(img: &RgbaImage) -> RgbaImage {
    let mut shifted = RgbaImage::new(2560, 1600);
    imageops::replace(&mut shifted, img, -i64::from(SHIFT), 0);
    shifted
}

struct Item<'a> {
    frame: &'a RgbaImage,
    slot: &'static str,
    title: &'static str,
    dx: i32,
    rows: &'static [i32],
}

fn check_view(item: &Item<'_>, view: &affix::AffixView) {
    assert_eq!(view.slot, item.slot, "focus retained a previous slot");
    assert_eq!(view.title, item.title, "focus retained a previous name");
    let x = view.tooltip_header().x;
    assert!((1270 + item.dx..1865 + item.dx).contains(&x), "wrong header position {x}");
    assert_eq!(view.rows.len(), item.rows.len(), "unexpected lines on {}", item.title);
    for (&y, r) in item.rows.iter().zip(&view.rows) {
        assert!(
            r.x >= 1270 + item.dx && r.x + r.w <= 1865 + item.dx && r.y <= y && y < r.y + r.h,
            "{}: y={y} {r:?}",
            item.title
        );
    }
}

#[test]
#[ignore = "requires packaged ORT beside the release test executable"]
fn quick_browse_revisit_reorder_and_clear() {
    let helm = screenshot("25cq-helm.png");
    let pants = screenshot("25cq-pants.png");
    let moved_helm = moved(&helm);
    let moved_pants = moved(&pants);
    let inventory = [
        Item { frame: &helm, slot: "头盔", title: "路西昂之冠", dx: 0, rows: &[425, 465, 544] },
        Item {
            frame: &moved_pants, slot: "裤子", title: "汹涌风暴骨织裙甲", dx: -SHIFT, rows: &[615, 653]
        },
        Item { frame: &pants, slot: "裤子", title: "汹涌风暴骨织裙甲", dx: 0, rows: &[615, 653] },
        Item {
            frame: &moved_helm, slot: "头盔", title: "路西昂之冠", dx: -SHIFT, rows: &[425, 465, 544]
        },
    ];
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../../../test/baselines/equipment-baseline.json")).unwrap();
    let targets: [GearAffixes; 2] = ["helm", "pants-changed-aspect"].map(|id| {
        let c = cases.iter().find(|c| c["id"] == id).unwrap();
        assert_eq!(c["split"], "tune");
        serde_json::from_value(c["target"].clone()).unwrap()
    });
    let mut scanner = affix::AffixScanner::new(Path::new("../../data"), true);
    let mut cancelled = 0;
    let mut completed = 0;
    let mut count = 0;
    // Start on the right. Interrupt a pending OCR job before allowing any
    // response. Then revisit both cards and swap their slots without clearing.
    for (step, (idx, interrupt)) in [
        (0, false),
        (1, true),
        (0, false),
        (1, false),
        (0, false),
        (1, false),
        (3, false),
        (2, false),
        (3, false),
        (2, true),
        (3, false),
        (2, false),
    ]
    .into_iter()
    .enumerate()
    {
        let item = &inventory[idx];
        let sent_before = scanner.scans_started();
        let start = Instant::now();
        let mut timing = None;
        let mut next = start;
        loop {
            let now = Instant::now();
            let fresh = now >= next;
            if fresh {
                next = now + STEP;
            }
            scanner.update(item.frame.as_raw(), SIZE, &targets, true, 1930 + item.dx, fresh, Some(start));
            while let Some(trace) = scanner.take_scan_trace() {
                if trace["current_generation"] == false {
                    assert_eq!(trace["changed"], false);
                    cancelled += 1;
                }
            }
            let [focus, peer] = scanner.views();
            assert!(peer.is_none(), "step {step} invented an equipped card");
            if let Some(view) = focus {
                assert!(!interrupt, "short hover must not borrow a previous result");
                let bounds = scanner.card_bounds()[0].unwrap();
                assert!((bounds.x - 1270 - item.dx).abs() <= 36, "wrong placement {bounds:?}");
                check_view(item, view);
                let t = timing.get_or_insert_with(|| start.elapsed());
                assert!(*t < WINDOW, "step {step} timeout");
                if start.elapsed() >= *t + STEP * 3 {
                    println!(
                        "BROWSE step={step} slot={} dx={} ready_ms={:.3} rows={}",
                        item.slot,
                        item.dx,
                        t.as_secs_f64() * 1000.,
                        view.rows.len()
                    );
                    completed += 1;
                    count += view.rows.len();
                    thread::sleep(STEP);
                    break;
                }
            } else {
                assert!(timing.is_none(), "step {step} flickered");
            }
            if interrupt && scanner.scans_started() > sent_before {
                println!(
                    "BROWSE step={step} left_after_dispatch_ms={:.3}",
                    start.elapsed().as_secs_f64() * 1000.
                );
                break;
            }
            assert!(start.elapsed() < WINDOW + STEP * 4, "step {step}: {:?}", scanner.card_status());
            thread::sleep(Duration::from_millis(2));
        }
    }
    let blank = RgbaImage::new(2560, 1600);
    for _ in 0..4 {
        scanner.update(blank.as_raw(), SIZE, &targets, true, 1930, true, None);
        assert!(scanner.views().iter().all(Option::is_none));
        assert_eq!(scanner.card_status(), [affix::CardStatus::Absent; 2]);
        thread::sleep(STEP);
    }
    assert_eq!(completed, 10);
    assert_eq!(cancelled, 2);
    assert_eq!(count, 26);
    println!("BROWSE completed={completed} discarded={cancelled} rows={count} blank=4");
    telemetry::flush();
}

#[test]
#[ignore = "requires packaged ORT and the 25BM-5 desktop session"]
fn imprinted_helm_stops_before_socket_text() {
    let root = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
    let raw = std::fs::read(root.join("25BM-5.json")).unwrap();
    let selection: Selection = serde_json::from_slice(&raw).unwrap();
    let build = selection.build.with_item_power();
    let targets = &build.variants[selection.variant].gear_affixes;
    let mut scanner = affix::AffixScanner::new(Path::new("../../data"), true);
    scanner.set_build(&build, vec![]);
    for (file, pointer, side, anchors, limit) in [
        ("equipment/helm-combo.png", 1871, 1, [149, 326, 468, 500, 530], 547),
        ("equipment/helm-equipped.png", 1992, 0, [203, 380, 523, 554, 584], 603),
    ] {
        let image = screenshot(file);
        let size = (image.width() as usize, image.height() as usize);
        let start = Instant::now();
        let mut next = start;
        loop {
            let fresh = Instant::now() >= next;
            if fresh {
                next = Instant::now() + STEP;
            }
            scanner.update(image.as_raw(), size, targets, true, pointer, fresh, Some(start));
            let pair = scanner.views();
            if let Some(helm) = pair[side] {
                assert_eq!(helm.item_power(), Some((789, 900)));
                assert_eq!(helm.effect_details[0], "主宰的威能 100%  目录 100–150%");
                assert!(helm.effect_details[1].replace(' ', "").contains("闪避的冷却时间增加100%"));
                assert!(!helm.effect_details.iter().any(|s| s.contains("实读 +11%")));
                assert_eq!(helm.stats.len(), 1);
                let mut centers: Vec<_> = helm.rows.iter().map(|r| r.y + r.h / 2).collect();
                centers.sort_unstable();
                println!("{file} {centers:?} elapsed={:?}", start.elapsed());
                assert_eq!(centers.len(), anchors.len());
                for (observed, y) in centers.into_iter().zip(anchors) {
                    assert!((observed-y).abs() <= 8);
                }
                assert!(helm.rows.iter().all(|r| r.y+r.h <= limit));
                if side == 1 {
                    let other = pair[0].unwrap();
                    assert_eq!(other.item_power(), Some((850, 900)));
                    assert!(other.effect_details[0].starts_with("目标 "), "{:?}", other.effect_details);
                    assert_eq!(other.rows.len(), 2);
                }
                break;
            }
            assert!(start.elapsed() < WINDOW, "{file} {:?}", scanner.card_status());
            thread::sleep(Duration::from_millis(2));
        }
    }
}

#[test]
#[ignore = "requires packaged ORT and the 25BM-5 desktop session"]
fn seal_is_tied_to_its_slot_and_is_not_an_ordinary_damage_roll() {
    let root = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
    let raw = std::fs::read(root.join("25BM-5.json")).unwrap();
    let selection: Selection = serde_json::from_slice(&raw).unwrap();
    let build = selection.build.with_item_power();
    let targets = &build.variants[selection.variant].gear_affixes;
    let mut scanner = affix::AffixScanner::new(Path::new("../../data"), true);
    scanner.set_build(&build, vec![]);
    let image = screenshot("equipment/set-damage.png");
    let size = (image.width() as usize, image.height() as usize);
    let start = Instant::now();
    let mut next = start;
    loop {
        let fresh = Instant::now() >= next;
        if fresh { next = Instant::now() + STEP; }
        scanner.update(image.as_raw(), size, targets, true, 1804, fresh, Some(start));
        if let [Some(focus), Some(equipped)] = scanner.views() {
            for v in [focus, equipped] {
                let centers: Vec<_> = v.rows.iter().map(|r| r.y + r.h/2).collect();
                println!("{} {:?} {:?} {:?}", v.title, centers, v.effect_details, v.stats);
                assert_eq!(v.item_power(), Some((850, 900)));
                assert!(v.effect_details.iter().any(|l| l.contains("计数≥2") && l.ends_with("激活未知")));
                assert!(!v.effect_details.iter().any(|l| l.contains("怒气上限")));
            }
            assert!(focus.effect_details.iter().any(|l| l == "实读 +18%[x] 伤害"));
            assert!(!equipped.effect_details.iter().any(|l| l.starts_with("实读")));
            for y in [568, 598] {
                assert_eq!(focus.rows.iter().filter(|r| r.y <= y && y < r.y+r.h).count(), 1);
            }
            assert!(focus.rows.iter().all(|r| r.y+r.h < 618));
            assert_eq!([focus.stats.len(), equipped.stats.len()], [2, 3]);
            assert_eq!([focus.rows.len(), equipped.rows.len()], [5, 4]);
            break;
        }
        assert!(start.elapsed() < WINDOW, "{:?}", scanner.card_status());
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
#[ignore = "requires packaged ORT and the 25BM-5 desktop session"]
fn eternal_equipment_keeps_weapon_ranges_separate_from_the_catalog() {
    let root = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
    let raw = std::fs::read(root.join("25BM-5.json")).unwrap();
    let selection: Selection = serde_json::from_slice(&raw).unwrap();
    let build = selection.build.with_item_power();
    let targets = &build.variants[selection.variant].gear_affixes;
    let mut scanner = affix::AffixScanner::new(Path::new("../../data"), true);
    scanner.set_build(&build, vec![]);
    for (file, slot, anchors, bottom) in [
        ("equipment/eternal-helm.png", "头盔", &[433,505,540,575][..], 595),
        ("equipment/eternal-pants.png", "裤子", &[394,429,465,571], 590),
        ("equipment/eternal-hammer.png", "双手钉锤", &[251,334,639,674,710,816,852,883], 901),
    ] {
        let image = screenshot(file);
        let size = (image.width() as usize, image.height() as usize);
        let start = Instant::now();
        let mut next = start;
        loop {
            let fresh = Instant::now() >= next;
            if fresh { next = Instant::now() + STEP; }
            scanner.update(image.as_raw(), size, targets, true, 1992, fresh, Some(start));
            if let [Some(v), None] = scanner.views() {
                let mut centers: Vec<_> = v.rows.iter().map(|r| r.y + r.h/2).collect();
                centers.sort_unstable();
                println!("{file} {} {centers:?} {:?} {:?} {:?}", v.title, v.effect_details, v.stats, start.elapsed());
                assert_eq!(v.slot, slot);
                assert_eq!(v.item_power(), Some((900,900)));
                assert_eq!(v.stats.len(), 4);
                if slot == "头盔" {
                    assert_eq!(v.title, "勇武的乔里茨的獠牙盔");
                }
                if slot == "双手钉锤" {
                    assert_eq!(v.title, "引导之长者钉锤");
                    assert_eq!(v.effect_details[0], "引导之威能 138%  卡面 [100-140]%  目录 50–70%");
                } else {
                    assert!(!v.effect_details.iter().any(|s| s.contains("138%")));
                }
                assert_eq!(centers.len(), anchors.len());
                for (y, expected) in centers.iter().zip(anchors) {
                    assert!((y - expected).abs() <= 8);
                }
                assert!(v.rows.iter().all(|r| r.y+r.h <= bottom));
                break;
            }
            assert!(start.elapsed() < WINDOW, "{file} {:?}", scanner.card_status());
            thread::sleep(Duration::from_millis(2));
        }
    }
}
