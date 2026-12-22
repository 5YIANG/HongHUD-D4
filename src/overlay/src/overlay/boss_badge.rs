use super::*;
use crate::matcher::RectI;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) unsafe fn clock_font(factory: &IDWriteFactory) -> windows::core::Result<IDWriteTextFormat> {
    let font = factory.CreateTextFormat(
        w!("Consolas"),
        None,
        DWRITE_FONT_WEIGHT_BOLD,
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        20.0,
        w!("en-US"),
    )?;
    font.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
    font.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    Ok(font)
}

fn pulse(ms: u128) -> f32 {
    // Align the troughs with even wall seconds so short bursts start and finish softly.
    let phase = (ms % 2000) as f32 * std::f32::consts::PI / 1000.0;
    (1.0 - phase.cos()) * 0.5
}

fn content(badge: BossBadge) -> (&'static str, Option<i64>, f32) {
    match badge {
        BossBadge::Next(t) | BossBadge::Alert(t) => ("世界 Boss", Some(t), 202.0),
        BossBadge::Preview(t) => ("提醒预览", Some(t), 202.0),
        BossBadge::Spawn { next: Some(t), .. } => ("预计已刷新  ·  下场", Some(t), 252.0),
        BossBadge::Spawn { next: None, .. } => ("世界 Boss  ·  预计已刷新", None, 190.0),
    }
}

const BADGE_HEIGHT: f32 = 27.0;

// Outer minimap corner, not the inset parchment used for terrain matching.
// The default HUD scales with client height, including on ultrawide displays.
fn badge_transform(width: i32, height: i32, badge_width: f32) -> Matrix3x2 {
    let scale = height as f32 / 1152.0;
    let right = width as f32 - (19.0 * scale).round();
    Matrix3x2 {
        M11: scale,
        M22: scale,
        M31: right - badge_width * scale,
        M32: (46.0 * scale).round(),
        ..Default::default()
    }
}

#[derive(Clone, Copy)]
pub(super) struct Placement {
    badge: BossBadge,
    transform: Matrix3x2,
}

impl Placement {
    fn new(badge: BossBadge, width: i32, height: i32, obstacles: &[Option<RectI>]) -> Self {
        let logical_width = content(badge).2;
        let mut transform = badge_transform(width, height, logical_width);
        let w = logical_width * transform.M11;
        let h = BADGE_HEIGHT * transform.M22;
        // Reserve the widest glow even during its trough, so the digits
        // stay still throughout an alert. Only this frame's rectangles count.
        let gap = (8.0 * transform.M11).ceil();
        let fits = |x: f32, y: f32| {
            x >= gap && y + h + gap <= height as f32 && obstacles.iter().flatten().all(|r| {
                x + w + gap <= r.x as f32 || x - gap >= (r.x + r.w) as f32
                    || y + h + gap <= r.y as f32 || y - gap >= (r.y + r.h) as f32
            })
        };
        if fits(transform.M31, transform.M32) {
            return Self { badge, transform };
        }
        // Keep the minimap anchor when possible. Otherwise try the nearest
        // gap to its left, then the first clear row below the status/cards.
        let row = |y| {
            std::iter::once(transform.M31)
                .chain(obstacles.iter().flatten().map(|r| r.x as f32 - gap - w))
                .filter(|&x| x <= transform.M31 && fits(x, y))
                .max_by(f32::total_cmp)
                .map(|x| (x, y))
        };
        let pos = row(transform.M32).or_else(|| {
            obstacles.iter().flatten().map(|r| (r.y + r.h) as f32 + gap)
                .filter(|&y| y > transform.M32)
                .filter_map(row)
                .min_by(|a, b| a.1.total_cmp(&b.1))
        });
        if let Some((x, y)) = pos {
            transform.M31 = x;
            transform.M32 = y;
        }
        Self { badge, transform }
    }

    // Translate only the direction indicator. Its orientation and all actual
    // candidate coordinates must survive changes to the countdown.
    pub(super) fn minimap_arrow(self, arrow: [(i32, i32); 3]) -> [(i32, i32); 3] {
        let transform = self.transform;
        let pad = (9.0 * transform.M11).ceil() as i32;
        let bottom = (transform.M32 + BADGE_HEIGHT * transform.M22).ceil() as i32 + pad;
        let right = (transform.M31 + content(self.badge).2 * transform.M11).ceil() as i32 + pad;
        let top = arrow.iter().map(|&(_, y)| y).min().unwrap();
        if top < bottom
            && arrow.iter().any(|&(_, y)| y >= transform.M32.floor() as i32 - pad)
            && arrow.iter().any(|&(x, _)| x >= transform.M31.floor() as i32 - pad)
            && arrow.iter().any(|&(x, _)| x <= right)
        {
            arrow.map(|(x, y)| (x, y + bottom - top))
        } else {
            arrow
        }
    }
}

impl Direct2DOverlay {
    pub(super) fn place_boss(&self, cards: [Option<RectI>; 2], status: RectI) -> Option<Placement> {
        let badge = self.boss_notice.filter(|_| self.visibility.enabled())?;
        let rects = [cards[0], cards[1], self.detail_panel, Some(status)];
        Some(Placement::new(badge, self.width, self.height, &rects))
    }

    pub(super) unsafe fn draw_boss(&self, placement: Placement) {
        let glow = if placement.badge.pulses() {
            pulse(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis(),
            )
        } else {
            0.0
        };
        self.paint_boss(placement, glow);
    }

    unsafe fn paint_boss(&self, placement: Placement, glow: f32) {
        let badge = placement.badge;
        let (label, seconds, width) = content(badge);
        let active = !matches!(badge, BossBadge::Next(_));
        let rt = &self.d2d_rt;
        let brush = &self.brushes.boss;
        let tint = |r, g, b, a| brush.SetColor(&D2D1_COLOR_F { r, g, b, a });
        rt.SetTransform(&placement.transform);
        let frame = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: width,
                bottom: BADGE_HEIGHT,
            },
            radiusX: 3.0,
            radiusY: 3.0,
        };
        if glow > 0.0 {
            for (stroke, alpha) in [(11.0, 0.10), (6.0, 0.24), (3.0, 0.52)] {
                tint(1.0, 0.47, 0.06, alpha * glow);
                rt.DrawRoundedRectangle(&frame, brush, stroke, None);
            }
        }
        if active {
            tint(0.20 + 0.28 * glow, 0.075 + 0.09 * glow, 0.028, 0.94);
        } else {
            tint(0.052, 0.046, 0.045, 0.85);
        }
        rt.FillRoundedRectangle(&frame, brush);
        tint(1.0, 0.71 + 0.18 * glow, 0.32, if active { 0.9 } else { 0.48 });
        rt.DrawRoundedRectangle(&frame, brush, 1.0 + glow, None);

        // Mirrored horns, cheekbones and eyes, drawn in the same brush as the frame.
        tint(1.0, 0.69 + 0.22 * glow, 0.30 + 0.25 * glow, 1.0);
        let line = |x, y, x2, y2, stroke| {
            rt.DrawLine(
                D2D_POINT_2F { x, y },
                D2D_POINT_2F { x: x2, y: y2 },
                brush,
                stroke,
                None,
            )
        };
        for side in [-1.0, 1.0] {
            let x = |offset: f32| 16.0 + side * offset;
            line(x(9.0), 4.5, x(8.5), 10.0, 1.6);
            line(x(8.5), 9.5, x(5.0), 12.0, 2.0);
            line(x(5.5), 12.0, x(3.5), 8.5, 1.6);
            line(x(4.0), 9.0, x(0.0), 8.0, 1.6);
            line(x(6.0), 11.5, x(5.0), 16.5, 1.5);
            line(x(5.5), 16.0, x(2.0), 18.0, 1.6);
            line(x(2.0), 17.5, x(1.5), 21.0, 1.8);
            line(x(3.5), 12.8, x(1.0), 14.2, 1.7);
        }
        let text = |value: &str, font: &IDWriteTextFormat, left, right| {
            let wide: Vec<u16> = value.encode_utf16().collect();
            rt.DrawText(
                &wide,
                font,
                &D2D_RECT_F {
                    left,
                    top: 0.0,
                    right,
                    bottom: BADGE_HEIGHT,
                },
                brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        };
        tint(1.0, 0.84, 0.60, 1.0);
        text(label, &self.hud_font, 32.0, width);
        if let Some(t) = seconds {
            tint(1.0, 0.74, 0.36, 0.52);
            line(width - 102.0, 6.0, width - 102.0, 21.0, 1.0);
            tint(1.0, 0.98, 0.88, 1.0);
            let clock = format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60);
            text(&clock, &self.clock_font, width - 101.0, width - 1.0);
        }
        rt.SetTransform(&Matrix3x2 {
            M11: 1.0,
            M22: 1.0,
            ..Default::default()
        });
    }
}

#[test]
fn stash_comparison_clears_both_cards_target_status_and_full_glow() {
    use BossBadge::*;
    for (width, height) in [(1280, 720), (1920, 1080), (2048, 1152), (2560, 1440), (3440, 1440), (3840, 2160)] {
        let scale = height as f32 / 1152.;
        let px = |n: i32| (n as f32 * scale).round() as i32;
        let card = |x, y| Some(RectI { x: width - px(2048 - x), y: px(y), w: px(423), h: px(845) });
        let status = Some(RectI { x: 14, y: 4, w: 625, h: 44 });
        let obstacles = [card(572, 21), card(1005, 21), card(1445, 30), status];
        for badge in [Next(100), Preview(10), Alert(30), Spawn { elapsed: 0, next: Some(12600) }, Spawn { elapsed: 0, next: None }] {
            let placed = Placement::new(badge, width, height, &obstacles);
            let t = placed.transform;
            let glow = 5.5 * scale;
            let left = t.M31 - glow;
            let top = t.M32 - glow;
            let right = t.M31 + content(badge).2 * scale + glow;
            let bottom = t.M32 + BADGE_HEIGHT * scale + glow;
            assert!(left >= 0. && right <= width as f32 && top >= 0. && bottom <= height as f32);
            for r in obstacles.into_iter().flatten() {
                assert!(left > (r.x + r.w) as f32 || right < r.x as f32
                    || top > (r.y + r.h) as f32 || bottom < r.y as f32, "{width} {badge:?} {r:?}");
            }
            let normal = badge_transform(width, height, content(badge).2);
            let old_arrow = [(normal.M31 as i32 + 2, normal.M32 as i32 + 3); 3];
            assert_eq!(placed.minimap_arrow(old_arrow), old_arrow);
            let moved_arrow = [(t.M31 as i32 + 2, t.M32 as i32 + 3); 3];
            assert!(placed.minimap_arrow(moved_arrow)[0].1 > moved_arrow[0].1);
            let restored = Placement::new(badge, width, height, &[obstacles[0], obstacles[1], status]);
            assert_eq!((restored.transform.M31, restored.transform.M32), (normal.M31, normal.M32));
        }
    }
}

#[test]
fn native_panel_and_game_rail_move_the_actual_painted_clock_only_while_present() {
    use windows::Win32::Graphics::Gdi::GetPixel;
    let mut hud = Direct2DOverlay::layer(2048, 1152, vec![]).unwrap();
    hud.resize_surface(2048, 1152).unwrap();
    hud.boss_notice = Some(BossBadge::Alert(30));
    let rail = RectI { x: 1445, y: 30, w: 417, h: 740 };
    let status = RectI { x: 14, y: 12, w: 688, h: 28 };
    unsafe {
        let area = RECT { left: 0, top: 0, right: 2048, bottom: 100 };
        hud.dc_target.BindDC(hud.mem_dc, &area).unwrap();
        let paint = |hud: &Direct2DOverlay, cards| {
            let pos = hud.place_boss(cards, status).unwrap();
            hud.d2d_rt.BeginDraw();
            hud.d2d_rt.Clear(Some(&D2D1_COLOR_F::default()));
            hud.paint_boss(pos, 1.);
            hud.d2d_rt.EndDraw(None, None).unwrap();
            let lit = |x| GetPixel(hud.mem_dc, x, 57).0 != 0;
            assert!(lit(pos.transform.M31 as i32 + 17));
            (lit(1840), lit(1300))
        };
        assert_eq!(paint(&hud, [None; 2]), (true, false));
        hud.detail_panel = Some(rail);
        assert_eq!(paint(&hud, [None; 2]), (false, true));
        hud.detail_panel = None;
        assert_eq!(paint(&hud, [Some(rail), None]), (false, true));
        assert_eq!(paint(&hud, [None; 2]), (true, false));
    }
}

#[test]
fn glow_repeats_every_two_seconds() {
    assert_eq!(pulse(0), 0.0);
    assert_eq!(pulse(1000), 1.0);
    assert_eq!(pulse(2000), 0.0);
    assert!((pulse(500) - 0.5).abs() < 0.001);
}

#[test]
fn badge_stays_below_clock_and_keeps_digits_visible() {
    use windows::Win32::Graphics::Gdi::{GetObjectW, BITMAP};
    use BossBadge::*;

    // Render the top-right strip only. No desktop capture or presentation.
    let mut layer = Direct2DOverlay::layer(576, 2304, vec![]).unwrap();
    layer.resize_surface(576, 2304).unwrap();
    let output = std::env::var_os("HONGHUD_BADGE_PREVIEW").map(std::path::PathBuf::from);
    unsafe {
        let area = RECT {
            left: 0,
            top: 0,
            right: 576,
            bottom: 156,
        };
        layer.dc_target.BindDC(layer.mem_dc, &area).unwrap();
        let mut bitmap = BITMAP::default();
        let size = std::mem::size_of::<BITMAP>() as i32;
        assert_eq!(
            GetObjectW(layer.bitmap, size, Some(std::ptr::addr_of_mut!(bitmap).cast())),
            size
        );
        assert!(!bitmap.bmBits.is_null());
        assert_eq!(bitmap.bmWidthBytes, 576 * 4);
        let render = |badge, glow| {
            layer.d2d_rt.BeginDraw();
            layer.d2d_rt.Clear(Some(&D2D1_COLOR_F::default()));
            layer.paint_boss(Placement::new(badge, layer.width, layer.height, &[]), glow);
            layer.d2d_rt.EndDraw(None, None).unwrap();
            let pixels = std::slice::from_raw_parts(bitmap.bmBits.cast::<u8>(), 576 * 156 * 4);
            image::RgbaImage::from_fn(576, 156, |x, y| {
                let i = ((y * 576 + x) * 4) as usize;
                let a = pixels[i + 3];
                let channel = |n: usize| (pixels[i + n] as u16 * 255 / a.max(1) as u16).min(255) as u8;
                image::Rgba([channel(2), channel(1), channel(0), a])
            })
        };
        for badge in [
            Next(7545),
            Preview(10),
            Alert(60),
            Spawn {
                elapsed: 0,
                next: Some(12600),
            },
        ] {
            for glow in [0.0, 1.0] {
                let strip = render(badge, glow);
                assert!(strip.rows().take(58).flatten().all(|p| p[3] == 0));
                assert!(
                    strip
                        .enumerate_pixels()
                        .filter(|(x, _, p)| *x > 355 && p[2] > 190 && p[3] > 240)
                        .count()
                        > 200
                );
            }
        }
        if let Some(dir) = output {
            std::fs::create_dir_all(&dir).unwrap();
            for i in 0..192 {
                let second = i / 16;
                let (badge, glow) = match second {
                    0..=1 => (Next(7545 - second), 0.0),
                    2..=7 => (Alert(8 - second), pulse(i as u128 * 1000 / 16)),
                    _ => (
                        Spawn {
                            elapsed: second - 8,
                            next: Some(12608 - second),
                        },
                        pulse(i as u128 * 1000 / 16),
                    ),
                };
                render(badge, glow).save(dir.join(format!("{i:03}.png"))).unwrap();
            }
            render(
                Spawn {
                    elapsed: 0,
                    next: None,
                },
                1.0,
            )
            .save(dir.join("single.png"))
            .unwrap();
        }
    }
}

#[test]
fn minimap_markers_do_not_move_the_badge() {
    use windows::Win32::Graphics::Gdi::GetPixel;
    // Actual client size and outer minimap edges from the reported screenshot.
    let mut hud = Direct2DOverlay::layer(2555, 1438, vec![]).unwrap();
    hud.resize_surface(2555, 1438).unwrap();
    unsafe {
        let area = RECT {
            left: 0,
            top: 0,
            right: 2555,
            bottom: 120,
        };
        hud.dc_target.BindDC(hud.mem_dc, &area).unwrap();
        let paint = |hud: &Direct2DOverlay| {
            hud.d2d_rt.BeginDraw();
            hud.d2d_rt.Clear(Some(&D2D1_COLOR_F::default()));
            let badge = hud.place_boss([None; 2], RectI::default());
            hud.draw_hellwyrms(&hud.hellwyrm.marks, badge);
            hud.paint_boss(badge.unwrap(), 0.);
            hud.d2d_rt.EndDraw(None, None).unwrap();
            let lit = |x, y| GetPixel(hud.mem_dc, x, y).0 != 0;
            let top = (0..120).find(|&y| lit(2400, y));
            let right = (0..2555).rev().find(|&x| lit(x, 74));
            (top, right)
        };
        hud.boss_notice = Some(BossBadge::Next(1554));
        let idle = paint(&hud);
        hud.hellwyrm.marks.mini = true;
        hud.hellwyrm.marks.radius = 8;
        hud.hellwyrm.marks.arrow = Some([(2319, 93), (2331, 75), (2343, 93)]);
        assert_eq!(paint(&hud), idle);
        let arrow = hud.hellwyrm.marks.arrow.unwrap();
        let badge = hud.place_boss([None; 2], RectI::default()).unwrap();
        let moved = badge.minimap_arrow(arrow);
        let shift = moved[1].1 - arrow[1].1;
        assert!(shift > 0 && moved[1].1 > 98);
        // Sample the left arm after the badge and arrow have both been painted.
        assert!(GetPixel(hud.mem_dc, 2325, 84 + shift).0 & 255 > 145);
        assert_eq!(moved, arrow.map(|(x, y)| (x, y + shift)));
        assert_eq!(badge.minimap_arrow(moved), moved);
        let clear = arrow.map(|(x, y)| (x - 160, y));
        assert_eq!(badge.minimap_arrow(clear), clear);
        hud.boss_notice = None;
        assert!(hud.place_boss([None; 2], RectI::default()).is_none());
        hud.boss_notice = Some(BossBadge::Next(1554));
        hud.hellwyrm.marks.arrow = None;
        hud.hellwyrm.marks.points.push((2200, 190));
        assert_eq!(paint(&hud), idle);
        // Antialiased 1px stroke straddles the logical frame.
        assert!(matches!(idle, (Some(56..=57), Some(2530..=2531))), "{idle:?}");
    }
}

#[test]
fn all_boss_states_anchor_to_the_outer_minimap_corner() {
    use BossBadge::*;
    for (w, h, right, top) in [
        (1280, 720, 1268, 29),
        (1920, 1080, 1902, 43),
        (2555, 1438, 2531, 57),
        (2560, 1440, 2536, 58),
        (3440, 1440, 3416, 58),
        (3840, 2160, 3804, 86),
    ] {
        for badge in [
            Next(1554),
            Alert(60),
            Preview(10),
            Spawn {
                elapsed: 0,
                next: Some(12600),
            },
            Spawn {
                elapsed: 0,
                next: None,
            },
        ] {
            let width = content(badge).2;
            let t = badge_transform(w, h, width);
            assert_eq!(t.M31 + width * t.M11, right as f32);
            assert_eq!(t.M32, top as f32);
        }
    }
}
