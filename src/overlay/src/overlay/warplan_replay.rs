//! End-to-end pixels on a window outside the desktop. Use a real selection
//! rather than a hand-built model of the expected ranks.
use super::*;
use crate::{
    character_class::ClassFrame,
    desktop_session::Selection,
    paragon::Frame,
    scene::{self, Scene, SceneTracker},
    warplan,
};
use windows::Win32::Graphics::Gdi::GetPixel;
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, HTTRANSPARENT, WM_NCHITTEST};

#[test]
#[ignore = "requires Windows and the 25BM desktop session in D4_IMPORT_EXPORT"]
fn offscreen_warplan_feedback() {
    let dir = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
    let Selection { build, variant, .. } =
        serde_json::from_slice(&std::fs::read(dir.join("25BM-2.json")).unwrap()).unwrap();
    assert_eq!(variant, 1);
    let mut layer = Direct2DOverlay::layer(
        2048,
        1152,
        build.variants.iter().map(|v| v.name.clone()).collect(),
    )
    .unwrap();
    let target = WindowTarget {
        hwnd: layer.hwnd,
        left: -30000,
        top: -30000,
        width: 2048,
        height: 1152,
    };
    let mut tracker = SceneTracker::default();
    let mut previous = None;
    for (file, index) in [
        ("tactics", 1),
        ("tactics-755", 1),
        ("tactics-771", 1),
        ("tactics", 4),
        ("whispers-choice", 1),
        ("undercity", 4),
        ("undercity-tip", 4),
        ("undercity", 3),
        ("tactics", 1),
    ] {
        let mut image = image::open(format!("../../test/fixtures/warplan/{file}.png"))
            .unwrap()
            .into_rgba8();
        for pixel in image.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let frame = Frame {
            pixels: image.as_raw(),
            width: 2048,
            height: 1152,
        };
        let class = ClassFrame::new(frame.pixels, frame.width, frame.height).unwrap();
        let observed = scene::classify(&frame, class);
        assert_eq!(observed, Scene::Warplan, "{file}");
        if previous != Some(index) {
            layer.set_window_active(false);
            tracker = SceneTracker::default();
            tracker.observe_frame(observed, Some(class));
            assert_ne!(tracker.actionable(), Scene::Warplan);
            assert!(!layer.window_shown);
            previous = Some(index);
        }
        tracker.observe_frame(observed, Some(class));
        assert_eq!(tracker.actionable(), Scene::Warplan);
        let view = warplan::read(&frame, &build, &build.variants[index]);
        layer.variant_idx = index;
        assert!(layer.render(
            &build,
            &MatchResult::idle(0.0),
            target,
            Some(frame.pixels),
            None,
            Some(&view),
            None,
            [None, None],
            Feedback::default(),
            None
        ));
        assert!(layer.window_shown);
        assert_eq!(
            unsafe { SendMessageW(layer.hwnd, WM_NCHITTEST, WPARAM(0), LPARAM(0)).0 },
            HTTRANSPARENT as i32 as isize
        );
        let lit = |x, y| {
            let color = unsafe { GetPixel(layer.mem_dc, x, y) }.0;
            (0..3).any(|c| ((color >> (c * 8)) & 255) > 120)
        };
        let summary = view.summary(&build);
        println!("{file} var={} {summary}", index + 1);
        assert!(!summary.contains("下一"));
        if (file, index) == ("tactics", 4) || index == 3 {
            assert!(view.marks.is_empty() && !view.has_targets);
            assert!(!(275..950).any(|y| (1320..2015).step_by(3).any(|x| lit(x, y))));
            continue;
        }
        let expected = match file {
            "tactics-755" => (755, "0/3"),
            "tactics-771" => (771, "✓1"),
            "whispers-choice" => (712, "锁"),
            "undercity" => (563, "✓1"),
            "undercity-tip" => (549, "0/1"),
            _ => (562, "1/3"),
        };
        assert!(
            view.marks
                .iter()
                .any(|m| m.id == expected.0 && m.badge().starts_with(expected.1)),
            "{file}: {view:?}"
        );
        for mark in &view.marks {
            let (x, y, r) = (mark.x, mark.y, mark.radius);
            assert!(
                x - r > 1320 && x + r < 2020 && y - r - 18 > 267 && y + r < 965,
                "{file}: {mark:?}"
            );
            // Centre remains transparent. Both sides of the ring and the badge text are lit.
            assert!(!lit(x, y));
            for dx in [-r, r] {
                assert!((-2..=2).any(|offset| lit(x + dx + offset, y)));
            }
            assert!(
                (y - r - 17..y - r - 2).any(|j| (x - 14..x + 14).any(|i| lit(i, j))),
                "{file}: {mark:?}"
            );
        }
        if file == "tactics-755" {
            // Simulated allocation and refund. Only the printed rank changes.
            // Exercise returning to the page without changing a character.
            let mut after = image.clone();
            let rank = image::imageops::crop_imm(&image, 1497, 466, 36, 19).to_image();
            image::imageops::replace(&mut after, &rank, 1384, 714);
            for (pixels, number, gap) in [(&after, 1, 4), (&image, 0, 5)] {
                tracker.observe(Scene::Idle);
                assert!(!Feedback::default().visible_in(tracker.actionable(), true, false));
                let changed = Frame {
                    pixels: pixels.as_raw(),
                    width: 2048,
                    height: 1152,
                };
                for confirmed in [false, true] {
                    let class = ClassFrame::new(changed.pixels, 2048, 1152).unwrap();
                    tracker.observe_frame(scene::classify(&changed, class), Some(class));
                    assert_eq!(tracker.actionable() == Scene::Warplan, confirmed);
                }
                let restored = warplan::read(&changed, &build, &build.variants[index]);
                let target = restored.marks.iter().find(|m| m.id == 755).unwrap();
                assert_eq!(target.current, Some(number));
                assert!(restored
                    .summary(&build)
                    .contains(&format!("至少还差 {gap} 点")));
            }
        }
        if file == "whispers-choice" {
            tracker.observe(Scene::Unknown);
            assert!(!Feedback::default().visible_in(tracker.actionable(), true, false));
            layer.set_window_active(false);
            assert!(!layer.window_shown);
        }
    }
    layer.set_window_active(false);
}
