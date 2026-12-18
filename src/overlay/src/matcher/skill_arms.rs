use crate::icon_rim::{RimFrame, RimShape};
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct Layout {
    pub center: [f32; 2],
    pub arms: Vec<Vec<Tip>>,
}

#[derive(Deserialize)]
pub(super) struct Tip {
    pub(super) from: [f32; 2],
    pub(super) to: [f32; 2],
    pub(super) diamond: bool,
}

// Compare the narrow connector with the canvas immediately to either side.
// D4 draws an outline on dormant links, so sample across its centre as well.
fn connector(frame: &RimFrame<'_>, from: [f32; 2], to: [f32; 2], scale: f32, radius: f32) -> bool {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let length = dx.hypot(dy);
    let (start, end) = (10.0 * scale, length - radius - 3.0 * scale);
    if end - start < 6.0 * scale {
        return false;
    }
    let (ux, uy) = (dx / length, dy / length);
    let luma = |x: f32, y: f32| {
        let i = (y as usize * frame.width + x as usize) * 4;
        let p = &frame.pixels[i..i + 3];
        (p[0] as f32 + 2.0 * p[1] as f32 + p[2] as f32) * 0.25
    };
    let mut supported = 0;
    for i in 0..9 {
        let s = start + (end - start) * (i as f32 + 0.5) / 9.0;
        let (x, y) = (from[0] + ux * s, from[1] + uy * s);
        let at = |offset: f32| luma(x - uy * scale * offset, y + ux * scale * offset);
        let line = at(-2.0).max(at(0.0)).max(at(2.0));
        let sides = at(-7.0).max(at(7.0));
        if line - sides >= 5.0 {
            supported += 1;
        }
    }
    supported >= 6
}

pub(super) fn fit(
    frame: &RimFrame<'_>,
    roi: crate::matcher::RectI,
    origin: (f32, f32),
    estimated: f32,
    arms: &[Vec<Tip>],
) -> Option<f32> {
    let project = |p: [f32; 2], s: f32| [origin.0 + p[0] * s, origin.1 + p[1] * s];
    let inside = |p: [f32; 2], r: f32| {
        p[0] - r > roi.x as f32
            && p[1] - r > roi.y as f32
            && p[0] + r < (roi.x + roi.w) as f32
            && p[1] + r < (roi.y + roi.h) as f32
    };
    let mut best = None;
    let mut best_support = (0, 0);
    let mut best_error = f32::INFINITY;
    for i in -12..=12 {
        let scale = estimated * (1.0 + i as f32 * 0.01);
        let (mut groups, mut tips) = (0, 0);
        let (mut sum, mut norm, mut error) = (0.0, 0.0, 0.0);
        for arm in arms {
            let mut matched = false;
            for tip in arm {
                let shape = if tip.diamond {
                    RimShape::Diamond
                } else {
                    RimShape::Circle
                };
                let from = project(tip.from, scale);
                let to = project(tip.to, scale);
                let r = shape.nominal_rim(to[0], to[1], scale).rx;
                if !inside(from, 9.0 * scale)
                    || !inside(to, r + 9.0 * scale)
                    || !connector(frame, from, to, scale, r)
                {
                    continue;
                }
                let Some((rim, _)) = frame.locate_skill(shape, to[0], to[1], scale) else {
                    continue;
                };
                let offset = (rim.x - to[0]).hypot(rim.y - to[1]);
                if offset > 3.5 * scale {
                    continue;
                }
                matched = true;
                tips += 1;
                sum += tip.to[0] * (rim.x - origin.0) + tip.to[1] * (rim.y - origin.1);
                norm += tip.to[0] * tip.to[0] + tip.to[1] * tip.to[1];
                error += offset;
            }
            if matched {
                groups += 1;
            }
        }
        if groups >= 2 && tips >= 4 {
            // Two rims can agree on an incorrect zoom. Prefer independent arms,
            // then the number of supported tips before comparing residuals.
            let support = (groups, tips);
            let mean_error = error / tips as f32;
            if support > best_support || (support == best_support && mean_error < best_error) {
                best_support = support;
                best_error = mean_error;
                best = Some(sum / norm);
            }
        }
    }
    best
}
