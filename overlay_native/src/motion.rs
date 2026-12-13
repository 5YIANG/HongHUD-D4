use crate::matcher::{MatchResult, RectI, ViewKind};

const OFFSETS: [f32; 3] = [-3.0, 0.0, 3.0];

#[derive(Clone, Copy)]
struct Motion {
    scale: f32,
    x: f32,
    y: f32,
}

impl Motion {
    const IDENTITY: Self = Self {
        scale: 1.0,
        x: 0.0,
        y: 0.0,
    };

    fn zoom_at(self, scale: f32, (x, y): (f32, f32)) -> Self {
        let ratio = scale / self.scale;
        Self {
            scale,
            x: x + (self.x - x) * ratio,
            y: y + (self.y - y) * ratio,
        }
    }
}

#[derive(Default)]
struct GrayFrame {
    pixels: Vec<u8>,
    width: usize,
    height: usize,
}

impl GrayFrame {
    fn sample_bgra(&mut self, bgra: &[u8], width: usize, height: usize, step: usize) {
        self.width = width.div_ceil(step);
        self.height = height.div_ceil(step);
        self.pixels.resize(self.width * self.height, 0);
        let offset = step / 3;
        for y in 0..self.height {
            let cy = y * step;
            let row1 = cy.saturating_sub(offset) * width;
            let row2 = (cy + offset).min(height - 1) * width;
            for x in 0..self.width {
                let cx = x * step;
                let x1 = cx.saturating_sub(offset);
                let x2 = (cx + offset).min(width - 1);
                let mut sum = 0;
                for p in [row1 + x1, row1 + x2, row2 + x1, row2 + x2] {
                    let p = p * 4;
                    sum += 77 * bgra[p + 2] as u32 + 150 * bgra[p + 1] as u32 + 29 * bgra[p] as u32;
                }
                self.pixels[y * self.width + x] = (sum >> 10) as u8;
            }
        }
    }

    fn pixel(&self, x: usize, y: usize) -> f32 {
        self.pixels[y * self.width + x] as f32
    }

    fn sample(&self, x: f32, y: f32, precise: bool) -> f32 {
        if !precise {
            return self.pixel((x + 0.5) as usize, (y + 0.5) as usize);
        }
        let ix = x as usize;
        let iy = y as usize;
        let fx = x - ix as f32;
        let fy = y - iy as f32;
        let a = self.pixel(ix, iy);
        let b = self.pixel(ix, iy + 1);
        let top = a + (self.pixel(ix + 1, iy) - a) * fx;
        let bottom = b + (self.pixel(ix + 1, iy + 1) - b) * fx;
        top + (bottom - top) * fy
    }
}

struct Anchor {
    x: f32,
    y: f32,
    pixels: [f32; 9],
    contrast: f32,
}

#[derive(Clone, Copy)]
struct Fit {
    motion: Motion,
    quality: f32,
}

#[derive(Default)]
pub struct TreeMotion {
    frame: GrayFrame,
    anchors: Vec<Anchor>,
    reference: Option<MatchResult>,
    last_motion: Option<Motion>,
    reference_cursor: (f32, f32),
    matched_cursor: (f32, f32),
    last_cursor: (f32, f32),
    previous_cursor: (f32, f32),
    frame_size: (usize, usize),
}

impl TreeMotion {
    pub fn reset(&mut self) {
        self.reference = None;
        self.last_motion = None;
        self.anchors.clear();
    }

    pub fn seed(
        &mut self,
        bgra: &[u8],
        width: usize,
        height: usize,
        cursor: (f32, f32),
        matched: MatchResult,
    ) {
        self.frame_size = (width, height);
        let step = width.div_ceil(400);
        self.frame.sample_bgra(bgra, width, height, step);
        self.last_cursor = cursor;
        self.previous_cursor = cursor;
        self.set_reference(matched, cursor, step);
    }

    fn set_reference(&mut self, matched: MatchResult, cursor: (f32, f32), step: usize) {
        self.reference = Some(matched);
        self.reference_cursor = cursor;
        self.matched_cursor = cursor;
        self.last_motion = None;
        self.anchors.clear();
        let Some(RectI { x, y, w, h }) = matched.clip_rect else {
            return;
        };
        let x0 = (x as usize / step + 4).max(self.frame.width / 25);
        let y0 = (y as usize / step + 4).max(self.frame.height / 8);
        let x1 = ((x + w) as usize / step).min(self.frame.width - 4);
        let y1 = ((y + h) as usize / step).min(self.frame.height * 9 / 10);
        let (cols, rows) = (8, 6);
        for row in 0..rows {
            for col in 0..cols {
                let left = x0 + (x1 - x0) * col / cols;
                let top = y0 + (y1 - y0) * row / rows;
                let right = x0 + (x1 - x0) * (col + 1) / cols;
                let bottom = y0 + (y1 - y0) * (row + 1) / rows;
                let mut best: Option<Anchor> = None;
                for py in (top..bottom).step_by(3) {
                    for px in (left..right).step_by(3) {
                        // The points counter, keyword search and allocation bar stay fixed.
                        if matched.view == ViewKind::Fullscreen
                            && ((py < self.frame.height * 23 / 100 && px < self.frame.width / 5)
                                || (py < self.frame.height * 15 / 100
                                    && px > self.frame.width * 3 / 4)
                                || (py > self.frame.height * 86 / 100
                                    && (self.frame.width * 36 / 100..self.frame.width * 64 / 100)
                                        .contains(&px)))
                        {
                            continue;
                        }
                        let mut pixels = [0.0; 9];
                        for (i, dy) in [-3, 0, 3].into_iter().enumerate() {
                            for (j, dx) in [-3, 0, 3].into_iter().enumerate() {
                                pixels[3 * i + j] = self
                                    .frame
                                    .pixel((px as i32 + dx) as usize, (py as i32 + dy) as usize);
                            }
                        }
                        let mean = pixels.iter().sum::<f32>() / 9.0;
                        let contrast = pixels.iter().map(|p| (p - mean).abs()).sum::<f32>() / 9.0;
                        if contrast >= 8.0 && best.as_ref().is_none_or(|a| contrast > a.contrast) {
                            best = Some(Anchor {
                                x: px as f32,
                                y: py as f32,
                                pixels,
                                contrast,
                            });
                        }
                    }
                }
                self.anchors.extend(best);
            }
        }
    }

    fn fit(&self, motion: Motion, precise: bool) -> Fit {
        let border = 3.0 * motion.scale + 1.0;
        let mut sum = 0.0;
        let mut visible = 0;
        let mut inliers = 0;
        let mut first = (0.0f32, 0.0f32);
        let mut spread: f32 = 0.0;
        for anchor in &self.anchors {
            let x = anchor.x * motion.scale + motion.x;
            let y = anchor.y * motion.scale + motion.y;
            if x < border
                || y < border
                || x >= self.frame.width as f32 - border
                || y >= self.frame.height as f32 - border
            {
                continue;
            }
            visible += 1;
            let mut distance = 0.0;
            for (i, dy) in OFFSETS.into_iter().enumerate() {
                for (j, dx) in OFFSETS.into_iter().enumerate() {
                    let pixel =
                        self.frame
                            .sample(x + dx * motion.scale, y + dy * motion.scale, precise);
                    distance += (pixel - anchor.pixels[3 * i + j]).abs();
                }
            }
            let quality = (1.0 - distance / (9.0 * (anchor.contrast * 1.5 + 6.0))).max(0.0);
            sum += quality;
            if quality > 0.58 {
                if inliers == 0 {
                    first = (x, y);
                }
                inliers += 1;
                spread = spread.max((x - first.0).abs().max((y - first.1).abs()));
            }
        }
        let quality = if inliers >= 5 && inliers * 2 >= visible && spread >= 22.0 {
            sum / (visible as f32).max(6.0)
        } else {
            0.0
        };
        Fit {
            motion,
            quality,
        }
    }

    fn search_translation(&self, best: &mut Fit, from: Motion, radius: i32, step: usize) {
        for y in (-radius..=radius).step_by(step) {
            for x in (-radius..=radius).step_by(step) {
                let fit = self.fit(
                    Motion {
                        x: from.x + x as f32,
                        y: from.y + y as f32,
                        ..from
                    },
                    false,
                );
                if fit.quality > best.quality {
                    *best = fit;
                }
            }
        }
    }

    fn refine(&self, from: Motion, pivot: (f32, f32), zoom: bool) -> Fit {
        let mut best = self.fit(from, true);
        for (position, scale) in [(1.5, 0.014), (0.6, 0.005), (0.25, 0.0018), (0.10, 0.0006)] {
            for _ in 0..3 {
                let start = best;
                for (x, y) in [
                    (-position, 0.0),
                    (position, 0.0),
                    (0.0, -position),
                    (0.0, position),
                ] {
                    let m = start.motion;
                    let fit = self.fit(
                        Motion {
                            x: m.x + x,
                            y: m.y + y,
                            ..m
                        },
                        true,
                    );
                    if fit.quality > best.quality {
                        best = fit;
                    }
                }
                if zoom {
                    for ds in [-scale, scale] {
                        let m = start.motion;
                        let fit = self.fit(m.zoom_at(m.scale * (1.0 + ds), pivot), true);
                        if fit.quality > best.quality {
                            best = fit;
                        }
                    }
                }
                if best.quality == start.quality {
                    break;
                }
            }
        }
        best
    }

    pub fn track(
        &mut self,
        bgra: &[u8],
        width: usize,
        height: usize,
        cursor: (f32, f32),
        dragging: bool,
        previous: MatchResult,
    ) -> Option<MatchResult> {
        let reference = self.reference?;
        if self.frame_size != (width, height) || self.anchors.len() < 5 {
            return None;
        }
        let step = width.div_ceil(400);
        self.frame.sample_bgra(bgra, width, height, step);
        let step_px = step as f32;
        let pivot = (cursor.0 / step_px, cursor.1 / step_px);
        if cursor != self.last_cursor {
            self.previous_cursor = self.last_cursor;
            self.last_cursor = cursor;
        }
        let start = self.last_motion.unwrap_or(Motion::IDENTITY);
        let mut fit = self.fit(start, true);
        if fit.quality >= 0.94 {
            if !dragging {
                self.matched_cursor = cursor;
            }
            return Some(MatchResult {
                locked: true,
                ..previous
            });
        }

        if dragging {
            let dx = (cursor.0 - self.matched_cursor.0) / step_px;
            let dy = (cursor.1 - self.matched_cursor.1) / step_px;
            // A fast drag can skip several captured frames, and the camera's movement
            // may differ from the pointer's or be clamped along one axis.
            for (x, y) in [
                (dx, dy),
                (dx * 1.2, dy * 1.2),
                (dx * 1.2, 0.0),
                (0.0, dy * 1.2),
            ] {
                if fit.quality >= 0.82 {
                    break;
                }
                let predicted = Motion {
                    x: start.x + x,
                    y: start.y + y,
                    ..start
                };
                self.search_translation(&mut fit, predicted, 8, 2);
            }
        }
        if fit.quality < 0.82 {
            self.search_translation(&mut fit, start, 12, 3);
        }
        fit = self.refine(fit.motion, pivot, false);
        if fit.quality < 0.83 {
            // The game may use the cursor from its previous rendered frame for a wheel event.
            let mut tested = Vec::with_capacity(3);
            for (x, y) in [cursor, self.previous_cursor, self.reference_cursor] {
                if tested.contains(&(x, y)) {
                    continue;
                }
                tested.push((x, y));
                let center = (x / step_px, y / step_px);
                let mut zoom_fit = self.fit(start, false);
                for tick in -55..=54 {
                    let scale = start.scale * 1.019_f32.powi(tick);
                    let candidate = self.fit(start.zoom_at(scale, center), false);
                    if candidate.quality > zoom_fit.quality {
                        zoom_fit = candidate;
                    }
                }
                let candidate = self.refine(zoom_fit.motion, center, true);
                let improvement = if dragging { 0.10 } else { 0.025 };
                let clear_zoom = !dragging
                    || (candidate.quality >= 0.79
                        && (candidate.motion.scale / start.scale - 1.0).abs() >= 0.025);
                if clear_zoom && candidate.quality > fit.quality + improvement {
                    fit = candidate;
                }
                if fit.quality >= 0.83 {
                    break;
                }
            }
        }
        if fit.quality < 0.59 {
            self.search_translation(&mut fit, start, if dragging { 100 } else { 48 }, 4);
            fit = self.refine(fit.motion, pivot, false);
        }
        let motion = fit.motion;
        let scale = reference.scale * motion.scale;
        if fit.quality < 0.59 || !(0.14..=3.5).contains(&scale) {
            return None;
        }

        let matched = MatchResult {
            locked: true,
            scale,
            tx: reference.tx * motion.scale + motion.x * step_px,
            ty: reference.ty * motion.scale + motion.y * step_px,
            ..reference
        };
        self.last_motion = Some(motion);
        self.matched_cursor = cursor;
        if fit.quality >= 0.71
            && ((motion.scale - 1.0).abs() > 0.11 || motion.x.abs().max(motion.y.abs()) > 18.0)
        {
            self.set_reference(matched, cursor, step);
        }
        Some(matched)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matcher::TrackMode;

    const WIDTH: usize = 960;
    const HEIGHT: usize = 540;

    fn frame(motion: Motion) -> Vec<u8> {
        let mut bgra = vec![0; WIDTH * HEIGHT * 4];
        for (i, pixel) in bgra.chunks_exact_mut(4).enumerate() {
            let x = (i % WIDTH) as f32;
            let y = (i / WIDTH) as f32;
            let u = (x - motion.x) / motion.scale;
            let v = (y - motion.y) / motion.scale;
            let grain = (u * 0.057 + v * 0.097).sin() * (u * 0.163 - v * 0.079).cos();
            let details = (u * 0.121 - v * 0.033).sin() * (u * 0.017 + v * 0.139).cos();
            let value = (92.0 + 51.0 * grain + 34.0 * details) as u8;
            pixel.copy_from_slice(&[value, value, value, 255]);
        }
        bgra
    }

    fn initial_pose() -> MatchResult {
        MatchResult {
            locked: true,
            scale: 0.8,
            tx: -230.0,
            ty: -560.0,
            mode: TrackMode::Pyramid,
            elapsed_ms: 0.0,
            view: ViewKind::Fullscreen,
            clip_rect: Some(RectI {
                x: 0,
                y: 35,
                w: WIDTH as i32,
                h: 480,
            }),
        }
    }

    #[test]
    fn follows_a_fast_drag_that_skips_intermediate_frames() {
        let initial = initial_pose();
        let mut tracker = TreeMotion::default();
        let pointer = (450.0, 360.0);
        tracker.seed(&frame(Motion::IDENTITY), WIDTH, HEIGHT, pointer, initial);
        let pan = Motion {
            x: -380.0,
            y: -192.0,
            ..Motion::IDENTITY
        };
        let landed = frame(pan);
        let end = (pointer.0 + pan.x / 1.2, pointer.1 + pan.y / 1.2);
        let matched = tracker
            .track(&landed, WIDTH, HEIGHT, end, true, initial)
            .unwrap();
        assert!((matched.tx - initial.tx - pan.x).abs() < 2.0, "{matched:?}");
        assert!((matched.ty - initial.ty - pan.y).abs() < 2.0, "{matched:?}");
        let stopped = tracker
            .track(&landed, WIDTH, HEIGHT, end, false, matched)
            .unwrap();
        assert_eq!(
            (stopped.scale, stopped.tx, stopped.ty),
            (matched.scale, matched.tx, matched.ty)
        );
    }

    #[test]
    fn follows_zoom_and_drag_without_a_hub() {
        let mut tracker = TreeMotion::default();
        let initial = initial_pose();
        let pointer = (470.0, 246.0);
        tracker.seed(&frame(Motion::IDENTITY), WIDTH, HEIGHT, pointer, initial);

        let zoom = Motion::IDENTITY.zoom_at(2.35, pointer);
        let zoomed = tracker
            .track(&frame(zoom), WIDTH, HEIGHT, pointer, false, initial)
            .unwrap();
        for (x, y) in [(550.0, 940.0), (800.0, 1110.0)] {
            let (before_x, before_y) = initial.canvas_to_screen(x, y);
            let (after_x, after_y) = zoomed.canvas_to_screen(x, y);
            assert!(
                (after_x - (before_x * zoom.scale + zoom.x)).abs() < 4.0,
                "{zoomed:?}"
            );
            assert!(
                (after_y - (before_y * zoom.scale + zoom.y)).abs() < 4.0,
                "{zoomed:?}"
            );
        }

        let pan = Motion {
            x: zoom.x - 92.0,
            y: zoom.y + 144.0,
            ..zoom
        };
        let dragged = tracker
            .track(
                &frame(pan),
                WIDTH,
                HEIGHT,
                (pointer.0 - 92.0, pointer.1 + 144.0),
                true,
                zoomed,
            )
            .unwrap();
        assert_eq!(dragged.scale, zoomed.scale);
        assert!((dragged.tx - zoomed.tx + 92.0).abs() < 2.0, "{dragged:?}");
        assert!((dragged.ty - zoomed.ty - 144.0).abs() < 2.0, "{dragged:?}");

        let old_cursor = (pointer.0 - 92.0, pointer.1 + 144.0);
        let new_cursor = (old_cursor.0 + 52.0, old_cursor.1 - 110.0);
        let restored = pan.zoom_at(0.94, old_cursor);
        let smaller = tracker
            .track(&frame(restored), WIDTH, HEIGHT, new_cursor, false, dragged)
            .unwrap();
        let (sx, sy) = smaller.canvas_to_screen(800.0, 1110.0);
        let (x, y) = initial.canvas_to_screen(800.0, 1110.0);
        assert!(
            (sx - (x * restored.scale + restored.x)).abs() < 4.0,
            "{smaller:?}"
        );
        assert!(
            (sy - (y * restored.scale + restored.y)).abs() < 4.0,
            "{smaller:?}"
        );
        assert!(tracker
            .track(
                &vec![0; WIDTH * HEIGHT * 4],
                WIDTH,
                HEIGHT,
                pointer,
                false,
                smaller
            )
            .is_none());
    }
}
