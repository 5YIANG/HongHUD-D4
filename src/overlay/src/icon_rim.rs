use crate::build_data::SkillNode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RimShape {
    Square,
    Diamond,
    Circle,
}

impl RimShape {
    pub fn for_node(node: &SkillNode) -> Self {
        match node.kind.as_str() {
            "skill" => Self::Square,
            "major" => Self::Diamond,
            _ => Self::Circle,
        }
    }

    /// Half side of the square, half diagonal of the diamond, radius of the circle,
    /// in screen pixels at `scale` 1.0. Measured against the real skill tree.
    fn nominal_radius(self, scale: f32) -> f32 {
        scale
            * match self {
                Self::Square => 33.3,
                Self::Diamond => 23.9,
                Self::Circle => 16.7,
            }
    }

    pub fn nominal_rim(self, x: f32, y: f32, scale: f32) -> IconRim {
        let r = self.nominal_radius(scale);
        IconRim {
            shape: self,
            x,
            y,
            rx: r,
            ry: r,
            measured_width: None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Square => "square",
            Self::Diamond => "diamond",
            Self::Circle => "circle",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct IconRim {
    pub shape: RimShape,
    pub x: f32,
    pub y: f32,
    pub rx: f32,
    pub ry: f32,
    measured_width: Option<f32>,
}

impl IconRim {
    /// Width of the bezel the highlight has to cover.
    pub fn stroke_width(self) -> f32 {
        if let Some(width) = self.measured_width {
            return width;
        }
        let base = match self.shape {
            // The diamond is measured along its half diagonal, so its edge distance is
            // smaller by sqrt(2) and the bezel is correspondingly thicker in that unit.
            RimShape::Square => self.rx.min(self.ry) * 0.090,
            RimShape::Diamond => self.rx.min(self.ry) * 0.085,
            RimShape::Circle => self.rx.min(self.ry) * 0.095,
        };
        base.clamp(0.9, 4.2)
    }

    /// Corner points in clockwise screen order. Only meaningful for the two quads.
    fn vertices(self) -> [(f32, f32); 4] {
        match self.shape {
            RimShape::Square => [
                (self.x - self.rx, self.y - self.ry),
                (self.x + self.rx, self.y - self.ry),
                (self.x + self.rx, self.y + self.ry),
                (self.x - self.rx, self.y + self.ry),
            ],
            _ => [
                (self.x, self.y - self.ry),
                (self.x + self.rx, self.y),
                (self.x, self.y + self.ry),
                (self.x - self.rx, self.y),
            ],
        }
    }
}

pub struct RimFrame<'a> {
    pub pixels: &'a [u8],
    pub width: usize,
    pub height: usize,
}

/// Zero-mean ring template. The weights sum to zero so the response ignores local
/// brightness, and the centre tap is the peak so the response is maximal exactly on the
/// bezel centre line.
const PROFILE: [f32; 7] = [-0.5, -0.5, 0.5, 1.0, 0.5, -0.5, -0.5];
const PROFILE_HALF: f32 = 3.0;
/// Tap spacings in half pixel samples. The bezel thickness scales with the icon and is
/// not known up front, so every plausible width is tried and the best match wins.
const TAP_SPACINGS: [i32; 6] = [1, 2, 3, 4, 5, 6];
const PROFILE_STEP: f32 = 0.5;
/// Weakest ring response that still counts as a real bezel rather than icon art.
const RING_MIN: f32 = 18.0;
const EDGE_PROBES: usize = 7;
const ARC_PROBES: usize = 32;
const MAX_RADIUS_DRIFT: f32 = 0.12;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Signal {
    RedBezel,
    MetalBezel,
    DormantTrim,
}

struct RingSample {
    offset: f32,
    strength: f32,
    width: Option<f32>,
}

impl RimFrame<'_> {
    fn signal(&self, x: usize, y: usize, signal: Signal) -> f32 {
        let i = (y * self.width + x) * 4;
        let b = self.pixels[i] as f32;
        let g = self.pixels[i + 1] as f32;
        let r = self.pixels[i + 2] as f32;
        let red = (r - g.max(b)).max(0.0);
        match signal {
            Signal::RedBezel => red,
            Signal::MetalBezel | Signal::DormantTrim => r.max(g).max(b) + 0.30 * red,
        }
    }

    fn sample(&self, x: f32, y: f32, signal: Signal) -> f32 {
        let x = x.clamp(0.0, self.width as f32 - 1.001);
        let y = y.clamp(0.0, self.height as f32 - 1.001);
        let (xi, yi) = (x as usize, y as usize);
        let (u, v) = (x - xi as f32, y - yi as f32);
        let a = self.signal(xi, yi, signal);
        let b = self.signal(xi, yi + 1, signal);
        let top = a + (self.signal(xi + 1, yi, signal) - a) * u;
        let bottom = b + (self.signal(xi + 1, yi + 1, signal) - b) * u;
        top + (bottom - top) * v
    }

    /// Template response read back from an already sampled normal profile.
    fn response_at(profile: &[f32], centre: i32, spacing: i32) -> Option<f32> {
        let mut acc = 0.0f32;
        for (j, w) in PROFILE.iter().enumerate() {
            let idx = centre + (j as i32 - 3) * spacing;
            if idx < 0 || idx as usize >= profile.len() {
                return None;
            }
            acc += w * profile[idx as usize];
        }
        Some(acc)
    }

    /// Walks the normal outwards and inwards from `(x, y)` and returns how far the bezel
    /// centre line sits from that point, plus the ring response at the peak.
    fn find_ring(
        &self,
        x: f32,
        y: f32,
        nx: f32,
        ny: f32,
        search: f32,
        signal: Signal,
    ) -> Option<RingSample> {
        let widest = TAP_SPACINGS[TAP_SPACINGS.len() - 1] as f32 * PROFILE_STEP;
        let span = search + PROFILE_HALF * widest;
        let reach_x = span * nx.abs() + 1.0;
        let reach_y = span * ny.abs() + 1.0;
        if x < reach_x
            || y < reach_y
            || x > self.width as f32 - reach_x - 1.0
            || y > self.height as f32 - reach_y - 1.0
        {
            return None;
        }
        let half = (span / PROFILE_STEP).ceil() as i32;
        let mut profile = Vec::with_capacity((2 * half + 1) as usize);
        for i in -half..=half {
            let t = i as f32 * PROFILE_STEP;
            profile.push(self.sample(x + t * nx, y + t * ny, signal));
        }
        let window = (search / PROFILE_STEP).floor() as i32;
        let mut best = (f32::MIN, half, 1i32);
        for &spacing in &TAP_SPACINGS {
            for i in (half - window)..=(half + window) {
                if let Some(acc) = Self::response_at(&profile, i, spacing) {
                    if acc > best.0 {
                        best = (acc, i, spacing);
                    }
                }
            }
        }
        let (strength, centre, spacing) = best;
        let threshold = if signal == Signal::DormantTrim {
            12.0
        } else {
            RING_MIN
        };
        if strength < threshold {
            return None;
        }
        if signal == Signal::RedBezel {
            return Self::red_band(&profile, half, window, centre, spacing, strength);
        }
        // A maximum on the search window border is the window ending, not a bezel.
        let (Some(a), Some(c)) = (
            Self::response_at(&profile, centre - 1, spacing),
            Self::response_at(&profile, centre + 1, spacing),
        ) else {
            return None;
        };
        if a > strength || c > strength {
            return None;
        }
        let denom = a - 2.0 * strength + c;
        let frac = if denom < -1e-6 {
            (0.5 * (a - c) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        let t = (centre - half) as f32 * PROFILE_STEP + frac * PROFILE_STEP;
        Some(RingSample {
            offset: t,
            strength,
            width: None,
        })
    }

    /// The bright edge of a bevel can sit off centre. Locate the middle of the full
    /// red band, using the matched peak only to pick the band to measure.
    fn red_band(
        profile: &[f32],
        zero: i32,
        window: i32,
        centre: i32,
        spacing: i32,
        strength: f32,
    ) -> Option<RingSample> {
        let centre = centre as usize;
        let around = spacing.min(2) as usize;
        let start = centre - around;
        let peak = (start..=centre + around).max_by(|&a, &b| profile[a].total_cmp(&profile[b]))?;
        let height = profile[peak];
        if height < 32.0 {
            return None;
        }
        let level = height * 0.48;
        let lo = (0..peak).rev().find(|&i| profile[i] < level)?;
        let hi = (peak + 1..profile.len()).find(|&i| profile[i] < level)?;
        let left = lo as f32 + (level - profile[lo]) / (profile[lo + 1] - profile[lo]);
        let right = hi as f32 - (level - profile[hi]) / (profile[hi - 1] - profile[hi]);
        let mid = (left + right) * 0.5 - zero as f32;
        let width = (right - left) * PROFILE_STEP;
        if !(0.75..=10.0).contains(&width) || mid.abs() > window as f32 {
            return None;
        }
        Some(RingSample {
            offset: mid * PROFILE_STEP,
            strength,
            width: Some(width),
        })
    }

    fn median(values: &mut [f32]) -> f32 {
        values.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
        (values[(values.len() - 1) / 2] + values[values.len() / 2]) * 0.5
    }

    /// Fits the four bezel edges as lines and rebuilds the quad from their intersections.
    fn fit_quad(&self, start: IconRim, signal: Signal) -> Option<(IconRim, f32)> {
        let base = start.rx.min(start.ry);
        let search = match signal {
            Signal::RedBezel => (base * 0.50).clamp(5.5, 29.0),
            Signal::MetalBezel => (base * 0.22).clamp(5.5, 11.0),
            Signal::DormantTrim => (base * 0.19).clamp(3.0, 6.0),
        };
        let mut rim = start;
        let mut attempts = 0usize;
        let mut strength = 0.0f32;
        let passes = if signal == Signal::DormantTrim { 1 } else { 3 };
        for _ in 0..passes {
            let corners = rim.vertices();
            let mut lines = [(0.0f32, 0.0f32, 0.0f32); 4];
            let mut widths = Vec::new();
            attempts = 0;
            strength = 0.0;
            for i in 0..4 {
                let a = corners[i];
                let b = corners[(i + 1) % 4];
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len = dx.hypot(dy);
                if len < 4.0 {
                    return None;
                }
                // Clockwise corner order, so this perpendicular points away from the centre.
                let (nx, ny) = (dy / len, -dx / len);
                let mut offsets: Vec<f32> = Vec::with_capacity(EDGE_PROBES);
                for k in 0..EDGE_PROBES {
                    // Stay clear of the ornate corners.
                    let f = 0.22 + 0.56 * (k as f32 / (EDGE_PROBES - 1) as f32);
                    let (px, py) = (a.0 + dx * f, a.1 + dy * f);
                    attempts += 1;
                    if let Some(sample) = self.find_ring(px, py, nx, ny, search, signal) {
                        offsets.push(nx * px + ny * py + sample.offset);
                        widths.extend(sample.width);
                        strength += sample.strength;
                    }
                }
                let min_probes = if signal == Signal::RedBezel { 4 } else { 3 };
                if offsets.len() < min_probes {
                    return None;
                }
                lines[i] = (nx, ny, Self::median(&mut offsets));
            }
            let mut fitted = [(0.0f32, 0.0f32); 4];
            for i in 0..4 {
                let (n1x, n1y, d1) = lines[i];
                let (n2x, n2y, d2) = lines[(i + 1) % 4];
                let det = n1x * n2y - n1y * n2x;
                if det.abs() < 1e-4 {
                    return None;
                }
                fitted[i] = ((d1 * n2y - n1y * d2) / det, (n1x * d2 - d1 * n2x) / det);
            }
            let (mut x0, mut x1) = (f32::MAX, f32::MIN);
            let (mut y0, mut y1) = (f32::MAX, f32::MIN);
            for (x, y) in fitted {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
            rim = IconRim {
                shape: start.shape,
                x: (x0 + x1) * 0.5,
                y: (y0 + y1) * 0.5,
                rx: (x1 - x0) * 0.5,
                ry: (y1 - y0) * 0.5,
                measured_width: (!widths.is_empty()).then(|| Self::median(&mut widths)),
            };
        }
        Some((rim, strength / attempts.max(1) as f32))
    }

    /// Collects bezel points around the circle and solves a least squares circle through
    /// them (Kasa fit), twice, so the second pass probes from the corrected centre.
    fn fit_circle(&self, start: IconRim, signal: Signal) -> Option<(IconRim, f32)> {
        let base = start.rx.min(start.ry);
        let search = match signal {
            Signal::RedBezel => (base * 0.80).clamp(5.5, 29.0),
            Signal::MetalBezel => (base * 0.30).clamp(5.0, 10.0),
            Signal::DormantTrim => (base * 0.17).clamp(2.0, 3.5),
        };
        let mut rim = start;
        let mut attempts = 0usize;
        let mut strength = 0.0f32;
        let passes = if signal == Signal::DormantTrim { 1 } else { 2 };
        for pass in 0..passes {
            // Once the centre is established, close the window around the bezel so a
            // red connector or icon detail cannot pull the second fit off the ring.
            let search = if pass > 0 && signal == Signal::RedBezel {
                (base * 0.10).clamp(2.0, 3.5)
            } else {
                search
            };
            let mut points: Vec<(f32, f32)> = Vec::with_capacity(ARC_PROBES);
            let mut widths = Vec::new();
            attempts = 0;
            strength = 0.0;
            for k in 0..ARC_PROBES {
                let angle = k as f32 / ARC_PROBES as f32 * std::f32::consts::TAU;
                let (nx, ny) = (angle.cos(), angle.sin());
                let (px, py) = (rim.x + nx * rim.rx, rim.y + ny * rim.ry);
                attempts += 1;
                if let Some(sample) = self.find_ring(px, py, nx, ny, search, signal) {
                    points.push((px + sample.offset * nx, py + sample.offset * ny));
                    widths.extend(sample.width);
                    strength += sample.strength;
                }
            }
            let min_probes = if signal == Signal::RedBezel {
                ARC_PROBES / 2
            } else {
                ARC_PROBES * 3 / 8
            };
            if points.len() < min_probes {
                return None;
            }
            // Algebraic circle fit (Kasa). The points are centred first and solved in
            // f64: at screen coordinates the raw normal equations cancel catastrophically.
            let count = points.len() as f64;
            let (mx, my) = points.iter().fold((0.0f64, 0.0f64), |acc, p| {
                (acc.0 + p.0 as f64, acc.1 + p.1 as f64)
            });
            let (mx, my) = (mx / count, my / count);
            let (mut sxx, mut sxy, mut syy, mut sx, mut sy) =
                (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
            let (mut sxz, mut syz, mut sz) = (0.0f64, 0.0f64, 0.0f64);
            for &(x, y) in &points {
                let (u, v) = (x as f64 - mx, y as f64 - my);
                let z = u * u + v * v;
                sxx += u * u;
                sxy += u * v;
                syy += v * v;
                sx += u;
                sy += v;
                sxz += u * z;
                syz += v * z;
                sz += z;
            }
            let det = sxx * (syy * count - sy * sy) - sxy * (sxy * count - sy * sx)
                + sx * (sxy * sy - syy * sx);
            if det.abs() < 1e-9 {
                return None;
            }
            let a = (-sxz * (syy * count - sy * sy) + sxy * (syz * count - sy * sz)
                - sx * (syz * sy - syy * sz))
                / det;
            let b = (-sxx * (syz * count - sy * sz) + sxz * (sxy * count - sy * sx)
                - sx * (sxy * sz - syz * sx))
                / det;
            let c = (-sxx * (syy * sz - sy * syz) + sxy * (sxy * sz - sy * sxz)
                - sxz * (sxy * sy - syy * sx))
                / det;
            let r2 = a * a * 0.25 + b * b * 0.25 - c;
            if r2 <= 0.0 {
                return None;
            }
            let radius = r2.sqrt();
            rim = IconRim {
                shape: start.shape,
                x: (mx - a * 0.5) as f32,
                y: (my - b * 0.5) as f32,
                rx: radius as f32,
                ry: radius as f32,
                measured_width: (!widths.is_empty()).then(|| Self::median(&mut widths)),
            };
        }
        Some((rim, strength / attempts.max(1) as f32))
    }

    pub fn locate(&self, shape: RimShape, x: f32, y: f32, scale: f32) -> Option<(IconRim, f32)> {
        self.locate_with(shape, x, y, scale, &[Signal::RedBezel, Signal::MetalBezel])
    }

    pub fn locate_skill(
        &self,
        shape: RimShape,
        x: f32,
        y: f32,
        scale: f32,
    ) -> Option<(IconRim, f32)> {
        use Signal::*;
        let signals: &[Signal] = match shape {
            RimShape::Square => &[RedBezel, DormantTrim, MetalBezel],
            RimShape::Circle => &[RedBezel, MetalBezel, DormantTrim],
            RimShape::Diamond => &[RedBezel, MetalBezel],
        };
        self.locate_with(shape, x, y, scale, signals)
    }

    fn locate_with(
        &self,
        shape: RimShape,
        x: f32,
        y: f32,
        scale: f32,
        signals: &[Signal],
    ) -> Option<(IconRim, f32)> {
        let r = shape.nominal_radius(scale);
        if r < 6.0
            || !x.is_finite()
            || !y.is_finite()
            || !r.is_finite()
            || x < -r
            || y < -r
            || x >= self.width as f32 + r
            || y >= self.height as f32 + r
        {
            return None;
        }
        // Active nodes have a red band alongside brighter, differently shaped metal
        // trim. Try that band first and search the metal frame on unspent nodes.
        let (rim, quality) = signals.iter().copied().find_map(|signal| {
            // Unlearned square skills expose a smaller, continuous metal frame.
            // Stay close to it to avoid mixing the artwork and the outer bevel.
            let inset = if signal == Signal::DormantTrim && shape == RimShape::Square {
                0.84
            } else {
                1.0
            };
            let start = shape.nominal_rim(x, y, scale * inset);
            let r = start.rx;
            let drift = r * MAX_RADIUS_DRIFT;
            let max_shift = match signal {
                Signal::RedBezel => (r * 0.80).clamp(5.0, 30.0),
                Signal::MetalBezel | Signal::DormantTrim => (r * 0.22).clamp(4.0, 12.0),
            };
            let (rim, quality) = match shape {
                RimShape::Circle => self.fit_circle(start, signal)?,
                _ => self.fit_quad(start, signal)?,
            };
            ((rim.x - x).abs() <= max_shift
                && (rim.y - y).abs() <= max_shift
                && (rim.rx - r).abs() <= drift
                && (rim.ry - r).abs() <= drift
                && (rim.rx - rim.ry).abs() <= drift)
                .then_some((rim, quality))
        })?;
        // The search reads pixels by index, where pixel `i` sits at coordinate `i`. A
        // drawn primitive covers pixel `i` from `i` to `i + 1`, so shift by half a pixel
        // to hand back a centre in the same space the overlay draws in.
        Some((
            IconRim {
                x: rim.x + 0.5,
                y: rim.y + 0.5,
                ..rim
            },
            quality,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws a bright bezel of the given shape on a dark canvas, offset from the
    /// nominal pose the matcher would hand over. The inside carries mid-bright art so
    /// the search cannot win by locking onto the icon instead of the frame. The bezel
    /// thickness is the perpendicular one the overlay strokes with.
    fn synthetic(
        shape: RimShape,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        active: bool,
    ) -> (Vec<u8>, usize, usize) {
        let (w, h) = (260usize, 260usize);
        let mut px = vec![0u8; w * h * 4];
        let half = IconRim {
            shape,
            x: cx,
            y: cy,
            rx,
            ry,
            measured_width: None,
        }
        .stroke_width()
            * 0.5;
        let edge_distance = rx * ry / rx.hypot(ry);
        for y in 0..h {
            for x in 0..w {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                // Signed perpendicular distance to the outline, negative inside.
                let signed = match shape {
                    RimShape::Square => dx.abs().max(dy.abs()) - rx.min(ry),
                    RimShape::Diamond => (dx.abs() / rx + dy.abs() / ry - 1.0) * edge_distance,
                    RimShape::Circle => ((dx / rx).hypot(dy / ry) - 1.0) * rx.min(ry),
                };
                let rgb = if signed.abs() <= half {
                    if active {
                        [175, 18, 12]
                    } else {
                        [205; 3]
                    }
                } else if active && (signed - half - 3.0).abs() < 0.8 {
                    [246; 3]
                } else if signed < 0.0 {
                    [60 + ((x * 7 + y * 13) % 60) as u8; 3]
                } else {
                    [22; 3]
                };
                let i = (y * w + x) * 4;
                px[i..i + 4].copy_from_slice(&[rgb[2], rgb[1], rgb[0], 255]);
            }
        }
        (px, w, h)
    }

    fn assert_locates(shape: RimShape, scale: f32, active: bool, offset: (f32, f32)) {
        let nominal = shape.nominal_rim(130.0, 130.0, scale);
        let (cx, cy) = (nominal.x + offset.0, nominal.y + offset.1);
        let (rx, ry) = (nominal.rx + 0.8, nominal.ry + 0.8);
        let (px, w, h) = synthetic(shape, cx, cy, rx, ry, active);
        let frame = RimFrame {
            pixels: &px,
            width: w,
            height: h,
        };
        let (rim, quality) = frame
            .locate(shape, nominal.x, nominal.y, scale)
            .unwrap_or_else(|| panic!("{shape:?} not located at scale {scale}"));
        assert!(
            (rim.x - cx).abs() <= 0.35
                && (rim.y - cy).abs() <= 0.35
                && (rim.rx - rx).abs() <= 0.35
                && (rim.ry - ry).abs() <= 0.35,
            "{shape:?} off: got ({:.2},{:.2},{:.2},{:.2}) want ({cx:.2},{cy:.2},{rx:.2},{ry:.2}) q={quality:.1}",
            rim.x, rim.y, rim.rx, rim.ry
        );
        if active {
            let expected_width = IconRim {
                measured_width: None,
                ..rim
            }
            .stroke_width();
            let actual_width = rim.measured_width.expect("active bezel width");
            assert!(
                (actual_width - expected_width).abs() < 0.6,
                "{shape:?} width {actual_width:.2}, expected {expected_width:.2}"
            );
        }
    }

    #[test]
    fn locates_every_shape_from_an_offset_nominal_pose() {
        for shape in [RimShape::Square, RimShape::Diamond, RimShape::Circle] {
            assert_locates(shape, 1.0, false, (3.4, -2.7));
            assert_locates(shape, 1.6, false, (3.4, -2.7));
        }
    }

    #[test]
    fn locates_active_bezels_with_brighter_metal_trim() {
        for shape in [RimShape::Square, RimShape::Diamond, RimShape::Circle] {
            assert_locates(shape, 1.0, true, (3.4, -2.7));
            assert_locates(shape, 1.6, true, (3.4, -2.7));
            assert_locates(shape, 1.85, true, (-18.4, 11.7));
        }
    }

    #[test]
    fn locates_unlearned_lunging_strike_from_a_real_skill_tree() {
        // Lossless crop from a 2560 × 1440 game capture with the overlay hidden.
        let mut pixels =
            image::load_from_memory(include_bytes!("../../../test/fixtures/lunging-unlearned.png"))
                .unwrap()
                .to_rgba8();
        let (w, h) = pixels.dimensions();
        for pixel in pixels.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let frame = RimFrame {
            pixels: pixels.as_raw(),
            width: w as usize,
            height: h as usize,
        };
        for (x, y) in [(149.0, 173.0), (152.0, 175.0), (147.0, 171.0)] {
            let (rim, _) = frame.locate_skill(RimShape::Square, x, y, 0.89).unwrap();
            assert!(
                (rim.x - 150.4).abs() < 2.0 && (rim.y - 174.0).abs() < 2.0,
                "{rim:?}"
            );
            assert!(
                (rim.rx - 25.0).abs() < 2.0 && (rim.ry - 24.0).abs() < 2.0,
                "{rim:?}"
            );
        }
        let (rim, _) = frame
            .locate_skill(RimShape::Circle, 45.0, 40.0, 0.89)
            .unwrap();
        assert!((rim.x - 45.0).hypot(rim.y - 40.0) < 3.0, "{rim:?}");
    }

    #[test]
    fn rejects_a_blank_canvas() {
        let px = vec![18u8; 260 * 260 * 4];
        let frame = RimFrame {
            pixels: &px,
            width: 260,
            height: 260,
        };
        for shape in [RimShape::Square, RimShape::Diamond, RimShape::Circle] {
            assert!(frame.locate_skill(shape, 130.0, 130.0, 1.0).is_none());
        }
        assert!(frame.locate(RimShape::Square, 130.0, 130.0, 1.0).is_none());
        assert!(frame.locate(RimShape::Diamond, 130.0, 130.0, 1.0).is_none());
        assert!(frame.locate(RimShape::Circle, 130.0, 130.0, 1.0).is_none());
    }

    #[test]
    fn stays_inside_the_frame_at_the_edges() {
        let (px, w, h) = synthetic(RimShape::Square, 130.0, 130.0, 33.3, 33.3, false);
        let frame = RimFrame {
            pixels: &px,
            width: w,
            height: h,
        };
        for (x, y) in [(0.0, 0.0), (259.0, 259.0), (2.0, 257.0), (257.0, 2.0)] {
            let _ = frame.locate(RimShape::Square, x, y, 1.0);
            let _ = frame.locate(RimShape::Diamond, x, y, 1.0);
            let _ = frame.locate(RimShape::Circle, x, y, 1.0);
        }
    }
}
