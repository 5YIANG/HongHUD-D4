//! Estimate displacement and zoom against a fixed region in the reference map.
//! Each row is a bit set. One shift compares 64 samples at once.
use super::{atlas, Map, Pose, Scan};

const ROWS: usize = 48;
const MARGIN: i32 = 26;

struct Patch {
    pivot: (f32, f32),
    step: f32,
    dark: [u64; ROWS],
    valid: [u64; ROWS],
    total: f32,
    black: f32,
}

impl Patch {
    fn sample(scan: &Scan<'_>, old: Pose) -> Option<Self> {
        let vp = scan.vp;
        let z = &atlas().zones[old.zone];
        let [l, t] = z.origin;
        let (x1, y1) = old.screen(l as f32, t as f32);
        let (x2, y2) = old.screen((l + z.size[0]) as f32, (t + z.size[1]) as f32);
        let height = (vp.bottom - vp.top) as f32;
        let width = (vp.right - vp.left) as f32;
        let step = if vp.map == Map::Mini {
            height / 50.
        } else {
            (old.scale * 5.).clamp(height / 106., height / 50.)
        }
        .min(width / 66.);
        // Keep the patch centred on visible terrain, including near region borders.
        let centre = |a: f32, b: f32, lo: i32, hi: i32, pad: f32| {
            let mid = 0.5 * (a.max(lo as f32) + b.min(hi as f32));
            mid.clamp(lo as f32 + pad * step, hi as f32 - 1. - pad * step)
        };
        let pivot = (
            centre(x1, x2, vp.left, vp.right, 32.),
            centre(y1, y2, vp.top, vp.bottom, 24.),
        );
        let mut patch = Self {
            pivot,
            step,
            dark: [0; ROWS],
            valid: [0; ROWS],
            total: 0.,
            black: 0.,
        };
        for j in 0..ROWS {
            let y = (pivot.1 + (j as f32 - 24.) * step).round() as i32;
            for i in 0..64 {
                let x = (pivot.0 + (i as f32 - 32.) * step).round() as i32;
                if vp.map == Map::Mini && !scan.road_sample(x, y) {
                    continue;
                }
                patch.valid[j] |= 1u64 << i;
                patch.dark[j] |= (scan.dark(x, y) as u64) << i;
            }
            patch.total += patch.valid[j].count_ones() as f32;
            patch.black += patch.dark[j].count_ones() as f32;
        }
        (patch.total > 900. && patch.black >= 40. && patch.black < patch.total * 0.95)
            .then_some(patch)
    }

    fn best_translation(&self, old: Pose, zoom: f32, radius: i32) -> (f32, Pose) {
        let z = &atlas().zones[old.zone];
        let (px, py) = self.pivot;
        let x0 = (px - old.tx) / old.scale;
        let y0 = (py - old.ty) / old.scale;
        let spacing = self.step / (old.scale * zoom);
        let mut rows = [0u128; ROWS + 2 * MARGIN as usize];
        let mut xs = [0i32; 64 + 2 * MARGIN as usize];
        for i in 0..64 + radius * 2 {
            xs[i as usize] = (x0 + (i - radius - 32) as f32 * spacing).round() as i32;
        }
        for j in 0..ROWS as i32 + radius * 2 {
            let ry = (y0 + (j - radius - 24) as f32 * spacing).round() as i32;
            let mut bits = 0u128;
            for (i, &rx) in xs[..(64 + radius * 2) as usize].iter().enumerate() {
                bits |= (z.dark(rx, ry) as u128) << i;
            }
            rows[j as usize] = bits;
        }
        let mut best = (0., old);
        for y in 0..=2 * radius {
            let area = &rows[y as usize..y as usize + ROWS];
            for x in 0..=2 * radius {
                let (mut count, mut common) = (0u32, 0u32);
                for (j, &row) in area.iter().enumerate() {
                    let bits = (row >> x) as u64;
                    count += (bits & self.valid[j]).count_ones();
                    common += (bits & self.dark[j]).count_ones();
                }
                if common < 24 || count as f32 >= self.total {
                    continue;
                }
                let (a, b, n) = (self.black, count as f32, self.total);
                let score = (n * common as f32 - a * b) / (a * b * (n - a) * (n - b)).sqrt();
                if score > best.0 {
                    let dx = (radius - x) as f32 * self.step;
                    let dy = (radius - y) as f32 * self.step;
                    best = (score, old.adjusted(self.pivot, zoom, dx, dy));
                }
            }
        }
        best
    }
}

impl Scan<'_> {
    pub(super) fn follow(&self, old: Pose) -> Option<Pose> {
        let patch = Patch::sample(self, old)?;
        let mini = self.vp.map == Map::Mini;
        let mut best = patch.best_translation(old, 1., 5);
        if best.0 < 0.86 {
            best = patch.best_translation(old, 1., MARGIN);
        }
        if !mini && best.0 < 0.65 {
            // Search both zoom directions. Resolve translations independently
            // because the zoom pivot need not be at the viewport centre.
            // A good match on the leading side of a zoom peak can still
            // drift several pixels at the far edge. Check the next scale
            // before stopping, and keep searching while overlap improves.
            for delta in 1..=10 {
                let previous_score = best.0;
                for direction in [1, -1] {
                    let zoom = 1.04f32.powi(direction * delta);
                    let guess = patch.best_translation(old, zoom, MARGIN);
                    if guess.0 > best.0 {
                        best = guess;
                    }
                }
                if previous_score > 0.74 && best.0 <= previous_score {
                    break;
                }
            }
        }
        if best.0 < if mini { 0.45 } else { 0.24 } {
            return None;
        }
        // Joint steps prevent a subpixel translation from biasing zoom,
        // especially for a patch offset from the map centre.
        let mut pose = best.1;
        let mut delta = patch.step * 0.5;
        // Consecutive coarse scale probes are 4% apart. Cover half a step
        // on the first pass, then jointly refine zoom and offset.
        let mut scale_step = if mini { 0.0 } else { 0.020 };
        for grid in [26, 34, 44, 54] {
            let mut fit = (self.score(pose, grid), pose);
            for zoom in if mini { 0..=0 } else { -1..=1 } {
                for i in -1..=1 {
                    for j in -1..=1 {
                        if i == 0 && j == 0 && zoom == 0 {
                            continue;
                        }
                        let p = pose.adjusted(
                            patch.pivot,
                            1. + zoom as f32 * scale_step,
                            i as f32 * delta,
                            j as f32 * delta,
                        );
                        let score = self.score(p, grid);
                        if score > fit.0 {
                            fit = (score, p);
                        }
                    }
                }
            }
            pose = fit.1;
            delta *= 0.5;
            scale_step *= 0.5;
            if fit.0 > 0.975 {
                break;
            }
        }
        let score = self.score(pose, 102);
        // Require an independent dense check across the full intersection.
        (score >= if mini { 0.61 } else { 0.52 }).then_some(pose)
    }
}
