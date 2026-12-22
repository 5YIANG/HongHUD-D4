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
    // A fading focus can leave the equipped card alone at the top left.
    // Check the actual status background, including its return to full width.
    let worn = crate::matcher::RectI { x: 144, y: 0, w: 213, h: 450 };
    for present in [false, true, false] {
        let current = if present {
            Feedback {
                cards: [CardStatus::Absent, CardStatus::Reading],
                bounds: [None, Some(worn)],
                ..Default::default()
            }
        } else { Feedback::default() };
        assert!(overlay.render(&build, &MatchResult::idle(0.), window, None, None, None, None,
            [None; 2], current, None));
        let painted = |x| unsafe { GetPixel(overlay.mem_dc, x, 22).0 != 0 };
        assert!(painted(25));
        assert_eq!(painted(worn.x + 2), !present);
    }
    overlay.set_window_active(false);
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
    // A game restart changes HWND even if its position and dimensions match.
    // Keep the same recognized rows so both targets need the very same icons.
    if crate::card_mode() != crate::CardMode::Layered {
        let mut hud = Direct2DOverlay::layer(1024, 576, vec![build.variants[0].name.clone()]).unwrap();
        let second = Direct2DOverlay::layer(1024, 576, vec![]).unwrap();
        let restarted = WindowTarget { hwnd: second.hwnd, ..window };
        let paint = |hud: &mut Direct2DOverlay, target| {
            assert!(hud.render(&build, &MatchResult::idle(0.0), target, None, None, None,
                None, views, feedback, None), "equipment submission failed on {target:?}");
            assert!(!hud.prism_bitmaps.borrow().is_empty());
        };
        paint(&mut hud, window);
        assert!(hud.composited_board());
        paint(&mut hud, restarted);
        assert!(hud.composited_board());
        paint(&mut hud, WindowTarget { width: 1100, ..restarted });
        assert!(hud.composited_board());
        hud.composition_failed("test_device_loss");
        paint(&mut hud, restarted);
        assert!(!hud.composited_board());
        hud.retry_at = Some(Instant::now());
        paint(&mut hud, restarted);
        assert!(hud.composited_board());
    }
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
    assert!(!feedback.visible_in(crate::Scene::Equipment, overlay.visibility.enabled(), false));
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

    // Optional desktop export of the same 25BM chest as the smith fixture.
    if let Some(dir) = std::env::var_os("D4_TARGET_CARD_REPLAY") {
        let dir = Path::new(&dir);
        let mut layer = Direct2DOverlay::layer(2048, 1152, vec![build.variants[0].name.clone()]).unwrap();
        let window = WindowTarget { hwnd: layer.hwnd, width: 2048, height: 1152, ..window };
        let mut scaled = feedback;
        for r in scaled.bounds.iter_mut().flatten() {
            r.x *= 2;
            r.y *= 2;
            r.w *= 2;
            r.h *= 2;
        }
        layer.affix_details = true;
        let start = Instant::now();
        while !layer.update_target_card(Some(dir), 1, views[0]) {
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(layer.render(&build, &MatchResult::idle(0.0), window, None, None, None, None, views, scaled, None));
        let panel = layer.detail_panel.unwrap();
        assert!(!scaled.overlaps(panel));
        assert_eq!(panel.w, 429); // 536 px at 1152 / 1440, rounded
        let pixels = image::RgbImage::from_fn(panel.w as u32, panel.h as u32, |x,y| {
            let color = unsafe { GetPixel(layer.mem_dc, panel.x+x as i32, panel.y+y as i32) }.0;
            image::Rgb([color as u8, (color>>8) as u8, (color>>16) as u8])
        });
        pixels.save(dir.join("target-replay.png")).unwrap();
        // Below, missing and matched rows must all leave the native gutter clear.
        for y in 214..320 {
            for x in 24..27 {
                let [r,g,b] = pixels.get_pixel(x,y).0;
                assert!(r.max(g).max(b) < 140, "unexpected stripe at {x},{y}: {r},{g},{b}");
            }
        }
        let life = pixels.get_pixel(25, 252).0;
        // Simulate unavailable hardware for a game window distinct from the
        // replay layer. The original DC must draw the same native target.
        if crate::card_mode() == crate::CardMode::Composed {
            layer.board_unavailable = true;
            let game = WindowTarget { hwnd: overlay.hwnd, ..window };
            assert!(layer.render(&build, &MatchResult::idle(0.0), game, None, None, None, None, views, scaled, None));
            assert!(layer.card_plane && !layer.card_gpu_active() && !layer.card_layer_active());
            assert_eq!(layer.detail_panel.unwrap().w, panel.w);
            assert_eq!(unsafe { GetPixel(layer.mem_dc, panel.x+25, panel.y+252) }.0 & 255, life[0] as u32);
        }
        assert!(layer.update_target_card(Some(dir), 2, views[0]));
        if let Some(all) = std::env::var_os("D4_NATIVE_CARD_STRESS") {
            let dir = Path::new(&all);
            let plan = crate::desktop_session::DesktopSession::new(dir.to_owned()).poll().unwrap();
            let mut hud = Direct2DOverlay::layer(2560,1440,vec!["stress".into()]).unwrap();
            hud.variant_idx=plan.variant;
            let game = WindowTarget { hwnd: overlay.hwnd, width:2560,height:1440, ..window };
            let mut focus = views[0].unwrap().clone();
            let count = plan.build.variants[plan.variant].gear_affixes.len();
            assert!(count >= 8);
            let mut active=0;
            let mut seen=std::collections::HashSet::new();
            let started=Instant::now();
            let mut worst=Duration::ZERO;
            let mut switches = Vec::with_capacity(240);
            let mode = crate::card_mode();
            for n in 0..240 {
                let tick=Instant::now();
                // Cancel pending loads, alternate cold slots, revisit hot ones,
                // and hide the GPU window periodically while switching.
                focus.target_index=(n+5)%count;
                hud.affix_details=true;
                hud.update_target_card(Some(dir),plan.revision,Some(&focus));
                focus.target_index=n%count;
                loop {
                    hud.poll_events(true,true);
                    hud.update_target_card(Some(dir),plan.revision,Some(&focus));
                    if hud.card_ready(){break;}
                    assert!(tick.elapsed()<Duration::from_secs(3),"load stalled at {n}");
                    std::thread::sleep(Duration::from_millis(2));
                }
                assert!(hud.render(&plan.build,&MatchResult::idle(0.0),game,None,None,None,None,
                    [Some(&focus),views[1]],scaled,None));
                assert_eq!(hud.card_layer_active(), mode == crate::CardMode::Composed, "slot {} at {n}", focus.target_index);
                assert_eq!(hud.card_gpu_active(), mode != crate::CardMode::Layered);
                assert!(hud.detail_panel.is_some_and(|panel| !scaled.overlaps(panel)));
                switches.push(tick.elapsed());
                let hwnd = if hud.card_gpu_active() {
                    hud.board_surface.as_ref().unwrap().hwnd
                } else {
                    hud.hwnd
                };
                unsafe { PostMessageW(hwnd,windows::Win32::UI::WindowsAndMessaging::WM_APP+90,WPARAM(0),LPARAM(0)).unwrap(); }
                hud.poll_events(true,true);
                assert!(!unsafe{windows::Win32::UI::WindowsAndMessaging::IsHungAppWindow(hwnd)}.as_bool());
                seen.insert(focus.target_index);
                active+=1;
                if n%4==3 {
                    hud.affix_details=false;
                    assert!(hud.render(&plan.build,&MatchResult::idle(0.0),game,None,None,None,None,
                        [None,None],Feedback::default(),None));
                    assert!(!hud.card_layer_active());
                }
                worst=worst.max(tick.elapsed());
                std::thread::sleep(Duration::from_millis(20));
            }
            switches.sort_unstable();
            println!("{mode:?} native cards {active}, slots {}, elapsed {:?}, switch p50 {:?}, p95 {:?}, slowest including hide {worst:?}",
                seen.len(), started.elapsed(), switches[119], switches[227]);
            assert_eq!(seen.len(),count);
            assert!(worst<Duration::from_secs(2));
        }
    }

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
