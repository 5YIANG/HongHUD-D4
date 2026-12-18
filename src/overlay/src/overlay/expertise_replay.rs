//! Optional offscreen Direct2D check. Uses the actual 25BM desktop snapshot.
use super::*;
use crate::character_class::ClassFrame;
use crate::desktop_session::Selection;
use crate::paragon::Frame;
use crate::scene::{self, Scene, SceneTracker};
use windows::Win32::Graphics::Gdi::GetPixel;
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, HTTRANSPARENT, WM_NCHITTEST};

#[test]
#[ignore = "requires Windows and D4_IMPORT_EXPORT with the class catalog"]
fn offscreen_expertise_feedback() {
    let root = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
    let Selection { build, variant, .. } =
        serde_json::from_slice(&std::fs::read(root.join("25BM-5.json")).unwrap()).unwrap();
    let build = build.with_class_hints();
    let mut layer =
        Direct2DOverlay::layer(2560, 1440, build.variants.iter().map(|v| v.name.clone()).collect()).unwrap();
    layer.variant_idx = variant;
    let target = WindowTarget { hwnd: layer.hwnd, left: -30000, top: -30000, width: 2560, height: 1440 };
    let mut tracker = SceneTracker::default();
    for name in ["side", "current", "axe"] {
        let mut image =
            image::open(format!("../../test/fixtures/class/expertise-{name}.png")).unwrap().into_rgba8();
        for pixel in image.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let f = Frame { pixels: image.as_raw(), width: 2560, height: 1440 };
        let class = ClassFrame::new(f.pixels, f.width, f.height).unwrap();
        let scene = scene::classify(&f, class);
        assert_eq!(scene, Scene::Expertise);
        tracker.observe_frame(scene, Some(class));
        tracker.observe_frame(scene, Some(class));
        let confirmed = crate::expertise::confirmed(None, tracker.actionable());
        let view = crate::expertise::read(&f, &build, variant, confirmed).unwrap();
        assert!(view.matched());
        assert!(layer.render(
            &build,
            &MatchResult::idle(0.0),
            target,
            Some(f.pixels),
            None,
            None,
            Some(view),
            [None, None],
            Feedback::default(),
            confirmed,
        ));
        assert!(layer.window_shown);
        assert_eq!(
            unsafe { SendMessageW(layer.hwnd, WM_NCHITTEST, WPARAM(0), LPARAM(0)).0 },
            HTTRANSPARENT as i32 as isize
        );
        let green = |x, y| (unsafe { GetPixel(layer.mem_dc, x, y) }.0 >> 8) & 255;
        // Under the polearm title only, never on the title, number or hovered axe.
        assert!(green(2130, 927) > 150);
        for (x, y) in [(2130, 918), (2020, 279), (2391, 963), (1690, 632)] {
            assert_eq!(green(x, y), 0);
        }
        println!("{name} {}", view.summary());
    }
    tracker.observe(Scene::Unknown);
    assert!(!Feedback::default().visible_in(tracker.actionable(), true, false));
    layer.set_window_active(false);
    assert!(!layer.window_shown);
}
