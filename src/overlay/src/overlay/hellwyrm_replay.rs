//! Check the actual Direct2D bitmap before and after clearing both sizes.
use super::*;
use windows::Win32::Graphics::Gdi::GetPixel;
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, HTTRANSPARENT, WM_NCHITTEST};

#[test]
#[ignore = "requires Windows desktop"]
fn offscreen_hellwyrm_rings() {
    let build = BuildData::load(std::path::Path::new("../../data/build_25BM.json")).unwrap();
    let mut layer =
        Direct2DOverlay::layer(1280, 720, vec![build.variants[0].name.clone()]).unwrap();
    let target = WindowTarget {
        hwnd: layer.hwnd,
        left: -30000,
        top: -30000,
        width: 1280,
        height: 720,
    };
    let draw = |layer: &mut Direct2DOverlay| {
        assert!(layer.render(
            &build,
            &MatchResult::idle(0.0),
            target,
            None,
            None,
            None,
            None,
            [None, None],
            Feedback::default(),
            None
        ));
    };
    for (mini, x, y, radius) in [(false, 624, 360, 7), (true, 1170, 109, 4)] {
        layer.hellwyrm.marks = crate::hellwyrm::Marks {
            zone: "哈维泽".into(),
            mini,
            radius,
            points: vec![(x, y)],
            arrow: None,
        };
        draw(&mut layer);
        assert_eq!(
            unsafe { SendMessageW(layer.hwnd, WM_NCHITTEST, WPARAM(0), LPARAM(0)).0 },
            HTTRANSPARENT as i32 as isize
        );
        let pixel = |layer: &Direct2DOverlay, x| unsafe { GetPixel(layer.mem_dc, x, y) }.0;
        for dx in [-radius, radius] {
            let color = pixel(&layer, x + dx);
            assert!(
                color & 255 > 145 && (color >> 8) & 255 > 105 && (color >> 16) & 255 < 100,
                "{color:x}"
            );
        }
        assert!(layer.hellwyrm.clear());
        draw(&mut layer);
        assert_eq!(pixel(&layer, x + radius), 0);
        assert_eq!(pixel(&layer, x), 0);
    }
    layer.hellwyrm.marks = crate::hellwyrm::Marks {
        zone: "哈维泽".into(),
        mini: true,
        radius: 4,
        points: Vec::new(),
        arrow: Some([(1150, 100), (1160, 108), (1150, 116)]),
    };
    draw(&mut layer);
    let gold = |layer: &Direct2DOverlay| {
        (102..107).any(|y| unsafe { GetPixel(layer.mem_dc, 1155, y) }.0 & 255 > 145)
    };
    assert!(gold(&layer));
    assert!(layer.hellwyrm.clear());
    draw(&mut layer);
    assert!(!gold(&layer));
}

// Feed the actual first-frame registration through the normal idle render path.
impl Direct2DOverlay {
    pub(crate) fn check_minimap_pixels(map: crate::hellwyrm::Layer) {
        let build = BuildData::load(std::path::Path::new("../../data/build_25BM.json")).unwrap();
        let mut hud = Self::layer(1920, 1080, vec![build.variants[0].name.clone()]).unwrap();
        let target = WindowTarget {
            hwnd: hud.hwnd,
            left: -30000,
            top: -30000,
            width: 1920,
            height: 1080,
        };
        hud.hellwyrm = map;
        hud.boss_notice = Some(BossBadge::Alert(60));
        let draw = |hud: &mut Direct2DOverlay| {
            assert!(hud.render(
                &build,
                &MatchResult::idle(0.),
                target,
                None,
                None,
                None,
                None,
                [None, None],
                Feedback::default(),
                None
            ));
        };
        draw(&mut hud);
        let marks = &hud.hellwyrm.marks;
        let mut probes = Vec::new();
        for &(x, y) in &marks.points {
            probes.push((x - marks.radius, y));
            probes.push((x + marks.radius, y));
        }
        let badge = hud.place_boss([None; 2], Default::default()).unwrap();
        if let Some([a, b, c]) = marks.arrow.map(|arrow| badge.minimap_arrow(arrow)) {
            for (x, y) in [a, c] {
                probes.push(((x + b.0) / 2, (y + b.1) / 2));
            }
        }
        assert!(!probes.is_empty());
        let visible = |hud: &Direct2DOverlay, x: i32, y: i32| {
            (x - 1..=x + 1).any(|u| {
                (y - 1..=y + 1).any(|v| {
                    let color = unsafe { GetPixel(hud.mem_dc, u, v) }.0;
                    color & 255 > 145 && (color >> 8) & 255 > 105 && (color >> 16) & 255 < 100
                })
            })
        };
        for &(x, y) in &probes {
            assert!(visible(&hud, x, y), "missing marker at {x},{y}");
        }
        hud.visibility.request(false);
        draw(&mut hud);
        for (x, y) in probes {
            assert!(!visible(&hud, x, y), "hidden marker at {x},{y}");
        }
    }
}
