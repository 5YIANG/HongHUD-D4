use super::*;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, PM_NOREMOVE, WM_APP};

#[test]
#[ignore = "Windows desktop, two real top-level overlay windows"]
fn rapid_switch_dispatches_both_overlay_windows() {
    let mut main = Direct2DOverlay::layer(800, 600, vec![]).unwrap();
    let second = Direct2DOverlay::layer(800, 600, vec![]).unwrap();
    unsafe {
        let mut msg = MSG::default();
        for _ in 0..128 {
            PostMessageW(second.hwnd, WM_APP + 90, WPARAM(0), LPARAM(0)).unwrap();
            PostMessageW(main.hwnd, WM_APP + 91, WPARAM(0), LPARAM(0)).unwrap();
            main.poll_events(true, false);
            assert!(
                !PeekMessageW(&mut msg, second.hwnd, WM_APP + 90, WM_APP + 90, PM_NOREMOVE)
                    .as_bool(),
                "GPU window still has a queued message"
            );
        }
    }
}

#[test]
#[ignore = "Windows desktop and DirectComposition"]
fn hud_recovers_after_composition_loss() {
    let build = BuildData::load(std::path::Path::new("../../data/build_25BM.json")).unwrap();
    let mut hud = Direct2DOverlay::layer(800, 600, vec!["hud".into()]).unwrap();
    let game = Direct2DOverlay::layer(800, 600, vec![]).unwrap();
    let target = WindowTarget { hwnd: game.hwnd, left: -30000, top: -30000, width: 800, height: 600 };
    let draw = |hud: &mut Direct2DOverlay, target, allow| {
        hud.render_if(&build, &MatchResult::idle(0.0), target, None, None, None, None,
            [None, None], Feedback::default(), None, || allow)
    };
    assert!(draw(&mut hud, target, true));
    assert!(hud.composited_board());
    assert_eq!(hud.dc_size, (1, 1));
    hud.composition_failed("test_device_loss");
    assert!(!hud.composition_retry_due());
    assert!(draw(&mut hud, target, true));
    assert!(!hud.composited_board());
    assert_eq!(hud.dc_size, (800, 600));
    assert!(hud.board_surface.is_none());
    hud.retry_at = Some(std::time::Instant::now());
    assert!(hud.composition_retry_due());
    assert!(!draw(&mut hud, target, false));
    assert_eq!(hud.failures, 1);
    assert!(draw(&mut hud, target, true));
    assert!(hud.composited_board());
    assert_eq!(hud.failures, 0);
    assert!(draw(&mut hud, WindowTarget { width: 900, ..target }, true));
    assert!(hud.composited_board());
    assert_eq!(hud.board_surface.as_ref().unwrap().bounds.width, 900);
}
