//! The fullscreen tree scrolls under a fixed, expanding allocation drawer.
//! Probe the arrow and the heading together, not the skill icons themselves.
use crate::{
    icon_rim::RimFrame,
    matcher::{RectI, ViewKind},
};

pub(crate) fn bounds(frame: &RimFrame<'_>, view: ViewKind) -> Option<RectI> {
    let (w, h) = (frame.width, frame.height);
    if view != ViewKind::Fullscreen || h < 540 || w < h || frame.pixels.len() != w * h * 4 {
        return None;
    }
    // Game controls scale with height and stay centred on wider canvases.
    let scale = h as f32 / 1152.;
    let px = |x: i32| (w as f32 * 0.5 + x as f32 * scale).round() as usize;
    let py = |y: i32| (y as f32 * scale).round() as usize;
    let button = |y: i32| {
        let (mut red, mut white) = (0, 0);
        for dy in (-12..=12).step_by(3) {
            for dx in (-14..=14).step_by(3) {
                let i = (py(y + dy) * w + px(dx)) * 4;
                let (b, g, r) = (frame.pixels[i], frame.pixels[i + 1], frame.pixels[i + 2]);
                red += usize::from(r > 65 && r.saturating_sub(g.max(b)) > 40);
                white += usize::from(g >= 130 && b >= 100 && r >= 120);
            }
        }
        red >= 20 && white >= 7
    };
    let heading = |y: i32| {
        let mut bright = 0;
        for dy in (-10..=10).step_by(3) {
            for dx in (-36..=36).step_by(3) {
                let i = (py(y + dy) * w + px(dx)) * 4;
                bright += usize::from(frame.pixels[i + 1] >= 130);
            }
        }
        bright >= 20
    };
    // Prefer the two stationary positions. Also protect the drawer while it slides.
    if button(1010) && heading(1056) {
        return None;
    }
    if !std::iter::once(880)
        .chain((886..1006).step_by(6))
        .any(|y| button(y) && heading(y + 46))
    {
        return None;
    }
    Some(RectI {
        x: px(-276) as i32,
        y: py(851) as i32,
        w: (px(276) - px(-276)) as i32,
        h: (py(1094) - py(851)) as i32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captured_drawer_respects_scale_and_horizontal_center() {
        for (state, open) in [("closed", false), ("open", true)] {
            let mut crop = image::open(format!(
                "../../test/fixtures/class/skill-drawer-{state}.png"
            ))
            .unwrap()
            .into_rgba8();
            for pixel in crop.pixels_mut() {
                pixel.0.swap(0, 2);
            }
            for (w, h) in [(2560, 1440), (1920, 1080), (1280, 720), (3440, 1440)] {
                let mut frame = image::RgbaImage::new(w, h);
                let scaled = image::imageops::resize(
                    &crop,
                    220 * h / 1440,
                    320 * h / 1440,
                    image::imageops::FilterType::Triangle,
                );
                image::imageops::replace(
                    &mut frame,
                    &scaled,
                    (w / 2 - 140 * h / 1440).into(),
                    (1060 * h / 1440).into(),
                );
                let input = RimFrame {
                    pixels: frame.as_raw(),
                    width: w as usize,
                    height: h as usize,
                };
                assert_eq!(
                    bounds(&input, ViewKind::Fullscreen).is_some(),
                    open,
                    "{w} {state}"
                );
                assert!(bounds(&input, ViewKind::Panel).is_none());
            }
        }
    }

    #[test]
    fn arrow_needs_the_heading_and_only_blocks_the_open_fullscreen_drawer() {
        for (width, height) in [(1280, 720), (2560, 1440), (3440, 1440)] {
            let mut pixels = vec![0; width * height * 4];
            let probe = |pixels: &[u8], view| {
                bounds(
                    &RimFrame {
                        pixels,
                        width,
                        height,
                    },
                    view,
                )
            };
            let fill = |pixels: &mut [u8], top: usize, bottom: usize, color: [u8; 4]| {
                for y in top * height / 1152..bottom * height / 1152 {
                    for x in width / 2 - 48 * height / 1152..width / 2 + 48 * height / 1152 {
                        let i = (y * width + x) * 4;
                        pixels[i..i + 4].copy_from_slice(&color);
                    }
                }
            };
            for y in [880, 940, 1010] {
                pixels.fill(0);
                fill(&mut pixels, y - 14, y + 5, [5, 10, 120, 255]);
                fill(&mut pixels, y + 5, y + 14, [175, 180, 190, 255]);
                assert_eq!(probe(&pixels, ViewKind::Fullscreen), None);
                fill(&mut pixels, y + 38, y + 56, [205; 4]);
                assert_eq!(probe(&pixels, ViewKind::Panel), None);
                let rect = probe(&pixels, ViewKind::Fullscreen);
                assert_eq!(rect.is_some(), y != 1010);
                if let Some(rect) = rect {
                    assert_eq!(rect.x + rect.w / 2, width as i32 / 2);
                    assert!(
                        rect.y < (height * 9 / 10) as i32
                            && rect.y + rect.h > (height * 9 / 10) as i32
                    );
                }
            }
        }
    }
}
