//! Translation of a recognized preview, measured against the original capture.
//! The board identity, quarter-turn and pitch come from the absolute matcher.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct PreviewMask {
    pub field: Field,
    pub card: Option<RectI>,
    cursor: (f32, f32),
}

impl PreviewMask {
    pub fn new(frame: &Frame<'_>, cursor: (f32, f32)) -> Self {
        Self {
            field: preview_field(frame),
            card: hover_card(frame, cursor),
            cursor,
        }
    }

    pub fn visible(&self, frame: &Frame<'_>, x: f32, y: f32, margin: f32) -> bool {
        let h = frame.height as f32;
        let near = |r: RectI| {
            x + margin >= r.x as f32
                && x - margin < (r.x + r.w) as f32
                && y + margin >= r.y as f32
                && y - margin < (r.y + r.h) as f32
        };
        let title = area(frame.width as f32 * 0.5, h * 0.133, h * 0.45, h * 0.07);
        self.field.covers(x - margin, y - margin, frame)
            && self.field.covers(x + margin, y + margin, frame)
            && !near(title)
            && !self.card.is_some_and(near)
            && ((x - self.cursor.0).abs() > margin + h * 0.021
                || (y - self.cursor.1).abs() > margin + h * 0.021)
    }
}

const SAMPLES: usize = 25;

struct Patch {
    block: usize,
    x: i32,
    y: i32,
    unit: [f32; SAMPLES],
}

pub(super) struct PreviewTrack {
    pub board: String,
    pub rotation: u8,
    parent: Option<(String, u8)>,
    child_count: usize,
    can_extend: bool,
    origin: (f32, f32),
    pitch: f32,
    size: (usize, usize),
    offsets: [isize; SAMPLES],
    margin: f32,
    patches: Vec<Patch>,
    shift: (i32, i32),
    velocity: (i32, i32),
    cursor: (f32, f32),
}

// Mean subtraction removes a local brightness offset. Normalized correlation
// also tolerates a change of contrast. The small box sample suppresses single
// pixel sparks and resampling noise on the icon.
fn samples(frame: &Frame<'_>, x: i32, y: i32, offsets: &[isize; SAMPLES]) -> ([f32; SAMPLES], f32) {
    let center = (y as isize * frame.width as isize + x as isize) * 4;
    let mut values = offsets.map(|d| {
        let i = (center + d) as usize + 1;
        let j = i + frame.width * 4;
        (frame.pixels[i] as u16
            + frame.pixels[i + 4] as u16
            + frame.pixels[j] as u16
            + frame.pixels[j + 4] as u16) as f32
            * 0.25
    });
    let mean = values.iter().sum::<f32>() / SAMPLES as f32;
    for v in &mut values {
        *v -= mean;
    }
    let norm = values.iter().map(|v| v * v).sum::<f32>().sqrt();
    (values, norm)
}

impl PreviewTrack {
    pub fn seed(
        frame: &Frame<'_>,
        mask: &PreviewMask,
        model: &Rotated<'_>,
        x: f32,
        y: f32,
        pitch: f32,
    ) -> Self {
        let step = (pitch * 0.18).round().max(1.0) as i32;
        let offsets = std::array::from_fn(|i| {
            let dx = (i as i32 % 5 - 2) * step;
            let dy = (i as i32 / 5 - 2) * step;
            (dy as isize * frame.width as isize + dx as isize) * 4
        });
        let margin = (2 * step + 2) as f32;
        let patches = Self::patches(frame, mask, model, (x, y), pitch, &offsets, margin, &[]);
        Self {
            board: model.id.into(),
            rotation: model.rotation,
            parent: None,
            child_count: patches.len(),
            can_extend: true,
            origin: (x, y),
            pitch,
            size: (frame.width, frame.height),
            offsets,
            margin,
            patches,
            shift: (0, 0),
            velocity: (0, 0),
            cursor: mask.cursor,
        }
    }

    fn patches(
        frame: &Frame<'_>,
        mask: &PreviewMask,
        model: &Rotated<'_>,
        (x, y): (f32, f32),
        pitch: f32,
        offsets: &[isize; SAMPLES],
        margin: f32,
        previous: &[Patch],
    ) -> Vec<Patch> {
        let mut patches = Vec::new();
        let mut occupied = [false; SIDE.div_ceil(3).pow(2)];
        for p in previous {
            occupied[p.block] = true;
        }
        // One textured node per 3x3 block. A card over one corner or a cluster
        // of bright nodes cannot dominate the translation estimate.
        for row in (0..SIDE).step_by(3) {
            for col in (0..SIDE).step_by(3) {
                let block = row / 3 * SIDE.div_ceil(3) + col / 3;
                if occupied[block] {
                    continue;
                }
                let mut strongest = 5.0 * (SAMPLES as f32).sqrt();
                let mut best = None;
                for r in row..(row + 3).min(SIDE) {
                    for c in col..(col + 3).min(SIDE) {
                        if matches!(model.cells[r * SIDE + c], 0 | super::super::GATE) {
                            continue;
                        }
                        let (cx, cy) = (
                            (x + c as f32 * pitch).round(),
                            (y + r as f32 * pitch).round(),
                        );
                        if !mask.visible(frame, cx, cy, margin) {
                            continue;
                        }
                        let (mut unit, norm) = samples(frame, cx as i32, cy as i32, offsets);
                        if norm <= strongest {
                            continue;
                        }
                        strongest = norm;
                        for v in &mut unit {
                            *v /= norm;
                        }
                        best = Some(Patch {
                            block,
                            x: cx as i32,
                            y: cy as i32,
                            unit,
                        });
                    }
                }
                patches.extend(best);
            }
        }
        patches
    }

    pub fn has_parent(&self, board: &ParagonBoard) -> bool {
        self.parent
            .as_ref()
            .is_some_and(|(id, r)| *id == board.id && *r == board.rotation)
    }

    pub fn set_parent(
        &mut self,
        frame: &Frame<'_>,
        mask: &PreviewMask,
        found: Option<&Match<'_>>,
        alignment: &Alignment,
    ) {
        let Some(m) = found else {
            self.patches.truncate(self.child_count);
            self.parent = None;
            return;
        };
        let same_parent = self
            .parent
            .as_ref()
            .is_some_and(|(id, r)| id == m.board.id && *r == m.board.rotation);
        if !same_parent {
            self.patches.truncate(self.child_count);
        }
        if self.can_extend {
            let additional = self.newly_visible(
                frame,
                mask,
                m.board,
                alignment.point(m.x, m.y),
                &self.patches[self.child_count..],
            );
            self.patches.extend(additional);
        }
        if same_parent {
            return;
        }
        self.parent = Some((m.board.id.into(), m.board.rotation));
    }

    // Keep each descriptor in the original board coordinates. Newly exposed regions
    // are enrolled only after independent patches have verified the displacement.
    fn newly_visible(
        &self,
        frame: &Frame<'_>,
        mask: &PreviewMask,
        model: &Rotated<'_>,
        origin: (f32, f32),
        previous: &[Patch],
    ) -> Vec<Patch> {
        let mut added = Self::patches(
            frame,
            mask,
            model,
            origin,
            self.pitch,
            &self.offsets,
            self.margin,
            previous,
        );
        for p in &mut added {
            p.x -= self.shift.0;
            p.y -= self.shift.1;
        }
        added
    }

    fn score(&self, frame: &Frame<'_>, mask: &PreviewMask, shift: (i32, i32)) -> (f32, bool) {
        let mut visible = 0;
        let mut inliers = 0;
        let mut sum = 0.0;
        let (mut child_visible, mut child_inliers) = (0, 0);
        let mut bounds = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for (i, p) in self.patches.iter().enumerate() {
            let (x, y) = (p.x + shift.0, p.y + shift.1);
            if !mask.visible(frame, x as f32, y as f32, self.margin) {
                continue;
            }
            visible += 1;
            child_visible += usize::from(i < self.child_count);
            let (v, norm) = samples(frame, x, y, &self.offsets);
            if norm < 12.0 {
                continue;
            }
            let corr = v.iter().zip(&p.unit).map(|(a, b)| a * b).sum::<f32>() / norm;
            sum += corr.max(0.0);
            if corr >= 0.76 {
                inliers += 1;
                child_inliers += usize::from(i < self.child_count);
                bounds = (
                    bounds.0.min(x),
                    bounds.1.min(y),
                    bounds.2.max(x),
                    bounds.3.max(y),
                );
            }
        }
        if visible < 6 {
            return (0.0, false);
        }
        let agreed = child_inliers >= 3
            && child_inliers * 3 >= child_visible * 2
            && inliers >= 6
            && inliers * 3 >= visible * 2
            && ((bounds.2 - bounds.0).max(bounds.3 - bounds.1) as f32) >= self.pitch * 3.0;
        (sum / visible as f32, agreed)
    }

    pub fn follow(
        &mut self,
        frame: &Frame<'_>,
        mask: &PreviewMask,
        down: bool,
        model: &Rotated<'_>,
    ) -> Option<(f32, f32, f32)> {
        if self.size != (frame.width, frame.height) || self.patches.len() < 6 {
            return None;
        }
        let prev = self.shift;
        let mut best = prev;
        let mut quality = self.score(frame, mask, prev);
        if quality.0 < 0.985 || !quality.1 {
            let predicted = (prev.0 + self.velocity.0, prev.1 + self.velocity.1);
            let pointer = if down {
                (
                    prev.0 + (mask.cursor.0 - self.cursor.0).round() as i32,
                    prev.1 + (mask.cursor.1 - self.cursor.1).round() as i32,
                )
            } else {
                prev
            };
            let stride = (self.pitch * 0.09).round().clamp(2.0, 6.0) as i32;
            // Try the most likely small neighborhoods first. Refine several peaks:
            // a repeated icon can outscore the true position on the coarse lattice.
            for (center, radius) in [
                (predicted, 3 * stride),
                (pointer, 3 * stride),
                (prev, 18 * stride),
            ] {
                let mut peaks = [(center, -1.0); 4];
                for dy in (-radius..=radius).step_by(stride as usize) {
                    for dx in (-radius..=radius).step_by(stride as usize) {
                        let d = (center.0 + dx, center.1 + dy);
                        let score = self.score(frame, mask, d).0;
                        if let Some(i) = peaks.iter().position(|&(_, s)| score > s) {
                            peaks[i..].rotate_right(1);
                            peaks[i] = (d, score);
                        }
                    }
                }
                for (coarse, score) in peaks {
                    if score < 0.35 {
                        continue;
                    }
                    for dy in 1 - stride..stride {
                        for dx in 1 - stride..stride {
                            let d = (coarse.0 + dx, coarse.1 + dy);
                            let q = self.score(frame, mask, d);
                            if (q.1 && !quality.1) || (q.1 == quality.1 && q.0 > quality.0) {
                                best = d;
                                quality = q;
                            }
                        }
                    }
                    if quality.1 && quality.0 >= 0.96 {
                        break;
                    }
                }
                if quality.1 && quality.0 >= 0.91 {
                    break;
                }
            }
        }
        if !quality.1 || quality.0 < 0.73 {
            return None;
        }
        self.velocity = (best.0 - prev.0, best.1 - prev.1);
        self.shift = best;
        self.cursor = mask.cursor;
        let origin = (self.origin.0 + best.0 as f32, self.origin.1 + best.1 as f32);
        self.can_extend = quality.0 >= 0.90;
        if self.can_extend && prev != best {
            let extra = self.newly_visible(
                frame,
                mask,
                model,
                origin,
                &self.patches[..self.child_count],
            );
            let insert = self.child_count;
            self.child_count += extra.len();
            self.patches.splice(insert..insert, extra);
        }
        Some((origin.0, origin.1, self.pitch))
    }
}
