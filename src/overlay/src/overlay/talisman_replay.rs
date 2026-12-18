//! Optional native offscreen check. No game or input required.
use super::*;
use crate::desktop_session::Selection;
use crate::paragon::Frame;
use crate::talisman::Plan;
use windows::Win32::Graphics::Gdi::GetPixel;

#[test]
#[ignore = "Windows Direct2D with D4_IMPORT_EXPORT"]
fn offscreen_talisman_locks_withdraw_on_bag() {
    let dir = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
    let Selection { build, variant, .. } =
        serde_json::from_slice(&std::fs::read(dir.join("25BM-5.json")).unwrap()).unwrap();
    let mut layer = Direct2DOverlay::layer(
        2560,
        1440,
        build.variants.iter().map(|v| v.name.clone()).collect(),
    )
    .unwrap();
    layer.variant_idx = variant;
    layer.talisman_plan = Plan::new(&build, variant).map(std::sync::Arc::new);
    let target = WindowTarget {
        hwnd: layer.hwnd,
        left: -30000,
        top: -30000,
        width: 2560,
        height: 1440,
    };
    for suffix in ["", "-compare", "-wide", "-seals"] {
        let mut img = image::open(format!(
            "../../test/fixtures/talisman/season-talisman{suffix}.png"
        ))
        .unwrap()
        .into_rgba8();
        for p in img.pixels_mut() {
            p.0.swap(0, 2);
        }
        let f = Frame {
            pixels: img.as_raw(),
            width: 2560,
            height: 1440,
        };
        let talisman = layer.talisman_plan.as_ref().unwrap().read(&f);
        assert!(talisman.is_some());
        assert!(layer.render(
            &build,
            &MatchResult::idle(0.),
            target,
            Some(f.pixels),
            None,
            None,
            None,
            [None, None],
            Feedback {
                talisman,
                ..Default::default()
            },
            None
        ));
        let color = |x, y| unsafe { GetPixel(layer.mem_dc, x, y) }.0;
        for (x, y) in [(2266, 415), (2088, 712)] {
            assert_eq!(color(x, y), 0);
            let expected = suffix != "-compare" && (suffix != "-seals" || x == 2266);
            assert_eq!(color(x - 23, y - 31) & 255 > 180, expected);
            assert_eq!(color(x + 23, y + 30) & 255 > 180, expected);
        }
        assert_eq!(color(2088, 514), 0);
        assert_eq!(color(1909, 415), 0);
    }
    layer.set_window_active(false);
}

#[test]
#[ignore = "requires packaged ORT and D4_IMPORT_EXPORT"]
fn queued_talisman_cards_reset_between_plans_and_compare_both_sides() {
    use crate::affix::{AffixScanner, CardStatus};
    use std::{
        path::Path,
        sync::Arc,
        time::{Duration, Instant},
    };
    let dir = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
    let load = |name| {
        let Selection { build, variant, .. } =
            serde_json::from_slice(&std::fs::read(dir.join(name)).unwrap()).unwrap();
        Arc::new(Plan::new(&build, variant).unwrap())
    };
    let barbarian = load("25BM-5.json");
    let rare = load("25Ks-4.json");
    let mut scanner = AffixScanner::new(Path::new("../../data"), true);
    let size = (2560, 1440);
    let read = |name: &str| {
        let mut img = image::open(format!("../../test/fixtures/talisman/season-talisman{name}.png"))
            .unwrap()
            .into_rgba8();
        for px in img.pixels_mut() {
            px.0.swap(0, 2);
        }
        img.into_raw()
    };
    // Starting on a quiet wheel should never queue work.
    let blank = read("");
    let seal = read("-seals");
    let pair = read("-compare");
    let wide = read("-wide");
    let blue = read("-blue");
    let yellow = read("-yellow");
    for _ in 0..3 {
        scanner.update_talisman(&blank, size, &barbarian, 2278, true, None);
    }
    assert_eq!(scanner.scans_started(), 0);
    // Queue an old matching plan, revoke it before the worker can deliver.
    let start = Instant::now();
    while scanner.scans_started() == 0 {
        scanner.update_talisman(&seal, size, &rare, 2387, true, None);
        assert!(start.elapsed() < Duration::from_secs(3));
        std::thread::sleep(Duration::from_millis(24));
    }
    scanner.clear();
    for (input, plan, x, expected, hits) in [
        (
            &seal,
            &barbarian,
            2387,
            ["423 · 解锁 4 槽", "548 · 解锁 4 槽"],
            0,
        ),
        (
            &pair,
            &barbarian,
            2314,
            ["441 · 套装 0/2", "395 · 套装 3/3"],
            0,
        ),
        (
            &wide,
            &barbarian,
            2095,
            ["654 · 套装 0/3", "395 · 套装 3/3"],
            0,
        ),
        (
            &blue,
            &barbarian,
            1728,
            ["和谐神符 · 850 · 魔法神符", "395 · 套装 3/3"],
            0,
        ),
        (
            &yellow,
            &barbarian,
            2020,
            ["绝缘之搏斗神符 · 850 · 稀有神符", "395 · 套装 3/3"],
            0,
        ),
        (
            &seal,
            &rare,
            2387,
            ["423 · 解锁 4 槽", "548 · 解锁 4 槽"],
            1,
        ),
    ] {
        if hits != 0 {
            scanner.clear();
        }
        let now = Instant::now();
        loop {
            scanner.update_talisman(input, size, plan, x, true, None);
            for (card, expect) in scanner.views().iter().zip(expected) {
                if let Some(view) = card {
                    assert!(view.talisman_summary.as_ref().unwrap().contains(expect));
                    assert_eq!(view.rows.len(), hits);
                }
            }
            if scanner.views().iter().all(Option::is_some) {
                break;
            }
            assert!(
                now.elapsed() < Duration::from_secs(12),
                "{:?} {:?}",
                scanner.card_status(),
                scanner.issue()
            );
            std::thread::sleep(Duration::from_millis(26));
        }
        let scans = scanner.scans_started();
        for _ in 0..4 {
            scanner.update_talisman(input, size, plan, x, true, None);
        }
        assert_eq!(scanner.scans_started(), scans);
        assert!(scanner.views()[1]
            .unwrap()
            .talisman_summary
            .as_ref()
            .unwrap()
            .starts_with("已装"));
    }
    scanner.update_talisman(&blank, size, &rare, 2278, true, None);
    assert_eq!(scanner.card_status(), [CardStatus::Absent; 2]);
}
