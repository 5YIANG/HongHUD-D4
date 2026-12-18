//! Exercise the actual Direct2D layer without registering global hotkeys or a tray icon.
use super::*;
use crate::affix::{AffixScanner, CardStatus};
use std::{
    path::Path,
    time::{Duration, Instant},
};
use windows::Win32::Graphics::Gdi::GetPixel;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongW, PostMessageW, SendMessageW, GWL_EXSTYLE, HTTRANSPARENT, WM_NCHITTEST,
};

#[test]
#[ignore = "needs a Windows desktop and packaged ORT beside the test executable"]
fn offscreen_smith_feedback() {
    let data = Path::new("../../data");
    let truth: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../../../test/baselines/equipment-baseline.json")).unwrap();
    let smith = truth.iter().find(|c| c["id"] == "smith").unwrap();
    let targets = [serde_json::from_value(smith["target"].clone()).unwrap()];
    let mut build = BuildData::load(&data.join("build_25BM.json")).unwrap();
    build.variants[0].gear_affixes = targets.to_vec();
    build.variants[0].name = "开荒《旋风斩》".into();
    let mut image = image::open("../../test/fixtures/blacksmith-compare.jpg")
        .unwrap()
        .into_rgba8();
    for p in image.pixels_mut() {
        p.0.swap(0, 2);
    }
    let mut scanner = AffixScanner::new(data, false);
    scanner.set_build(&build, vec!["怒气回复".into()]);
    let mut overlay =
        Direct2DOverlay::layer(1024, 576, vec![build.variants[0].name.clone()]).unwrap();
    let hwnd = overlay.hwnd;
    let window = WindowTarget {
        hwnd,
        left: -30000,
        top: -30000,
        width: 1024,
        height: 576,
    };
    let check = || unsafe {
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        for flag in [WS_EX_TRANSPARENT, WS_EX_NOACTIVATE, WS_EX_LAYERED] {
            assert_ne!(style & flag.0, 0);
        }
        assert_eq!(
            SendMessageW(hwnd, WM_NCHITTEST, WPARAM(0), LPARAM(0)).0,
            HTTRANSPARENT as i32 as isize
        );
    };
    let hotkey = |layer: &mut Direct2DOverlay, id: i32| {
        unsafe {
            PostMessageW(hwnd, WM_HOTKEY, WPARAM(id as usize), LPARAM(0)).unwrap();
        }
        assert!(matches!(
            layer.poll_events(true, false),
            OverlayEvent::Changed
        ));
    };
    let mut states = Vec::new();
    let start = Instant::now();
    loop {
        scanner.update(image.as_raw(), (1024, 576), &targets, true, 925, true, None);
        let cards = scanner.card_status();
        if states.last() != Some(&cards) {
            states.push(cards);
        }
        if scanner.views().iter().all(Option::is_some) {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{states:?}");
        std::thread::sleep(Duration::from_millis(30));
    }
    assert_eq!(states[0], [CardStatus::Reading; 2]);
    let feedback = Feedback {
        cards: scanner.card_status(),
        bounds: scanner.card_bounds(),
        issue: scanner.issue(),
        ..Default::default()
    };
    println!("changed={states:?} summary={}", feedback.summary());
    let views = scanner.views();
    for (view, expected) in views.into_iter().zip([2, 4]) {
        let view = view.unwrap();
        assert_eq!(view.rows.len(), expected);
        assert_eq!(view.stats.iter().filter(|(_, _, core)| *core).count(), 1);
    }
    let draw = |layer: &mut Direct2DOverlay| {
        assert!(layer.render(
            &build,
            &MatchResult::idle(0.0),
            window,
            None,
            None,
            None,
            None,
            views,
            feedback,
            None
        ));
    };
    check();
    draw(&mut overlay);
    let pixel = |x, y| unsafe { GetPixel(overlay.mem_dc, x, y).0 };
    // The 20% comparison link also touches the outside of the right rail.
    // A full stroke has a bright channel even on a 576p surface.
    let stroke = |color: u32| (0..3).any(|ch| ((color >> (ch * 8)) & 255) > 128);
    let left = feedback
        .bounds
        .into_iter()
        .flatten()
        .map(|r| r.x)
        .min()
        .unwrap();
    let y = feedback.bounds[0].unwrap().y.max(52) + 15;
    let x = left - 48;
    let before = pixel(x, y);
    for card in views.into_iter().flatten() {
        for (index, _, core) in &card.stats {
            let row = card.rows[*index];
            let y = row.y + row.h / 2;
            assert!(stroke(pixel(row.x, y)));
            assert_eq!(stroke(pixel(row.x - 3, y)), *core, "row {index}");
        }
    }
    hotkey(&mut overlay, HK_AFFIX_DETAILS);
    assert!(overlay.affix_details);
    draw(&mut overlay);
    check();
    assert_ne!(unsafe { GetPixel(overlay.mem_dc, x, y) }.0, before);
    hotkey(&mut overlay, HK_AFFIX_DETAILS);
    draw(&mut overlay);
    assert_eq!(unsafe { GetPixel(overlay.mem_dc, x, y) }.0, before);
    hotkey(&mut overlay, HK_TOGGLE);
    assert!(!feedback.visible_in(crate::Scene::Equipment, overlay.visible, false));
    overlay.set_window_active(false);
    assert!(!overlay.window_shown);
    hotkey(&mut overlay, HK_TOGGLE);
    draw(&mut overlay);
    assert!(overlay.window_shown && !overlay.affix_details);
    check();
    overlay.set_window_active(false);

    // Use the offscreen layer without registering a system-wide shortcut.
    overlay.always_show_details = true;
    assert!(overlay.sync_affix_details(true));
    assert!(!overlay.sync_affix_details(true));
    draw(&mut overlay);
    assert_ne!(unsafe { GetPixel(overlay.mem_dc, x, y) }.0, before);
    assert!(overlay.sync_affix_details(false));
    assert!(!overlay.affix_details);
    assert!(overlay.sync_affix_details(true));
    overlay.always_show_details = false;
    assert!(overlay.sync_affix_details(false));
    assert!(!overlay.sync_affix_details(true));
    hotkey(&mut overlay, HK_AFFIX_DETAILS);
    assert!(overlay.affix_details);
    overlay.set_window_active(false);

    // The right-hand card mentions life only in the list of lost stats.
    // Read the same pixels with one known target, then an incomplete import.
    let mut life = targets;
    life[0].labels = vec!["生命上限".into()];
    scanner.set_build(&build, vec![]);
    for (unresolved, expected) in [(0, CardStatus::NoMatch), (1, CardStatus::Unknown)] {
        scanner.clear();
        life[0].unresolved = unresolved;
        let start = Instant::now();
        loop {
            scanner.update(image.as_raw(), (1024, 576), &life, true, 925, true, None);
            if scanner.views().iter().all(Option::is_some) {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(30));
        }
        let cards = scanner.card_status();
        println!("unresolved={unresolved} cards={cards:?}");
        assert_eq!(cards[0], expected);
        assert_eq!(
            cards[1],
            CardStatus::Matched {
                hits: 1,
                total: 1 + unresolved,
                uncertain: unresolved != 0
            }
        );
    }
}
