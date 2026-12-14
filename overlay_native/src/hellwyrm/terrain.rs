//! North-up map registration. A 64-bit neighbourhood proposes a pose, then
//! correlation over the visible terrain rejects repeated patterns and UI icons.
use super::{Frame, Map, Viewport};
use serde::Deserialize;
use std::sync::OnceLock;

mod motion;

#[derive(Deserialize)]
pub(super) struct Zone {
    pub name: String,
    pub points: Vec<[i32; 2]>,
    waypoints: Vec<[i32; 2]>,
    pub origin: [i32; 2],
    pub size: [i32; 2],
    #[serde(skip)]
    bits: Vec<u8>,
}

impl Zone {
    pub fn dark(&self, x: i32, y: i32) -> bool {
        let (x, y) = (x - self.origin[0], y - self.origin[1]);
        if x < 0 || y < 0 || x >= self.size[0] || y >= self.size[1] {
            return false;
        }
        let i = (y * self.size[0] + x) as usize;
        self.bits[i / 8] >> (i % 8) & 1 != 0
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Pose {
    pub zone: usize,
    pub scale: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Pose {
    pub fn screen(self, x: f32, y: f32) -> (f32, f32) {
        (self.tx + x * self.scale, self.ty + y * self.scale)
    }

    fn adjusted(self, pivot: (f32, f32), zoom: f32, dx: f32, dy: f32) -> Self {
        Self {
            scale: self.scale * zoom,
            tx: pivot.0 + (self.tx - pivot.0) * zoom + dx,
            ty: pivot.1 + (self.ty - pivot.1) * zoom + dy,
            ..self
        }
    }
}

struct Anchor {
    bits: u64,
    x: i16,
    y: i16,
    zone: u8,
}
pub(super) struct Atlas {
    pub zones: Vec<Zone>,
    terrain: OnceLock<Index>,
    close: OnceLock<Index>,
}

struct Index {
    anchors: Vec<Anchor>,
    buckets: Vec<Vec<u32>>,
}

// Interleaved 4x4 subgrids preserve both axes of the descriptor.
fn descriptor(mut dark: impl FnMut(i32, i32) -> bool) -> u64 {
    let mut bits = 0;
    for y in 0..8 {
        for x in 0..8 {
            let bit = (x % 2 + y % 2 * 2) * 16 + (y / 2) * 4 + x / 2;
            bits |= (dark(2 * x - 7, 2 * y - 7) as u64) << bit;
        }
    }
    bits
}

fn keys(bits: u64) -> impl Iterator<Item = usize> {
    (0..4).filter_map(move |i| {
        let k = ((bits >> (16 * i)) & 65535) as usize;
        (3..=13).contains(&k.count_ones()).then_some(i * 65536 + k)
    })
}

// The user-supplied atlas stays outside the source tree and the executable.
static ATLAS: OnceLock<Atlas> = OnceLock::new();

pub(super) fn read_zones(dir: &std::path::Path) -> std::io::Result<Vec<Zone>> {
    use std::io::{Error, ErrorKind, Read};
    let invalid = || Error::new(ErrorKind::InvalidData, "地图数据格式或长度不正确");
    let read = |name: &str, limit: u64| -> std::io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        std::fs::File::open(dir.join(name))?
            .take(limit + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(invalid());
        }
        Ok(bytes)
    };
    let mut zones: Vec<Zone> =
        serde_json::from_slice(&read("zones.json", 128 * 1024)?).map_err(|_| invalid())?;
    if !(1..=16).contains(&zones.len()) {
        return Err(invalid());
    }
    let masks = read("terrain.bin", 1024 * 1024)?;
    let mut remaining = masks.as_slice();
    for z in &mut zones {
        let [w, h] = z.size;
        let [x, y] = z.origin;
        if !(64..=4096).contains(&w)
            || !(64..=4096).contains(&h)
            || !(0..=8192).contains(&x)
            || !(0..=8192).contains(&y)
            || z.name.trim().is_empty()
            || z.name.len() > 128
            || z.name.contains(char::is_control)
            || !(1..=256).contains(&z.points.len())
            || z.waypoints.len() > 32
            || z.points
                .iter()
                .chain(&z.waypoints)
                .any(|&[u, v]| !(x..x + w).contains(&u) || !(y..y + h).contains(&v))
        {
            return Err(invalid());
        }
        let (bits, rest) = remaining
            .split_at_checked(((w * h) as usize).div_ceil(8))
            .ok_or_else(invalid)?;
        z.bits = bits.to_vec();
        remaining = rest;
    }
    if !remaining.is_empty() {
        return Err(invalid());
    }
    Ok(zones)
}

fn build_atlas(zones: Vec<Zone>) -> Atlas {
    Atlas {
        zones,
        terrain: OnceLock::new(),
        close: OnceLock::new(),
    }
}

pub(super) fn atlas() -> &'static Atlas {
    #[cfg(test)]
    return ATLAS.get_or_init(|| build_atlas(fixtures::zones()));
    #[cfg(not(test))]
    ATLAS
        .get()
        .expect("atlas installed before starting the map worker")
}

// Bind validated data before scheduling any cancellable index work.
pub(super) fn install(zones: Vec<Zone>) {
    ATLAS.get_or_init(|| build_atlas(zones));
}

pub(super) fn warm() {
    let atlas = atlas();
    atlas.terrain.get_or_init(|| Index::build(&atlas.zones, 3));
    atlas.close.get_or_init(|| Index::build(&atlas.zones, 2));
}

#[cfg(test)]
mod fixtures;

impl Index {
    fn build(zones: &[Zone], spacing: i32) -> Self {
        let mut anchors = Vec::new();
        let mut buckets = vec![Vec::new(); 4 * 65536];
        let half = 7 * spacing;
        for (zone, z) in zones.iter().enumerate() {
            let [w, h] = z.size;
            let [l, t] = z.origin;
            // At close zoom, the whole viewport spans less than 85 x 60
            // reference pixels. Only index neighbourhoods that could show a point.
            let mut near = Vec::new();
            for y in (t + half..t + h - half).step_by(spacing as usize) {
                if spacing == 2 {
                    near.clear();
                    near.extend(
                        z.points
                            .iter()
                            .filter(|[_, v]| (y - v).abs() <= 46)
                            .map(|[x, _]| *x),
                    );
                }
                for x in (l + half..l + w - half).step_by(spacing as usize) {
                    if spacing == 2 && !near.iter().any(|u| (x - u).abs() <= 66) {
                        continue;
                    }
                    let bits = descriptor(|dx, dy| z.dark(x + dx * spacing, y + dy * spacing));
                    if !(12..=50).contains(&bits.count_ones()) {
                        continue;
                    }
                    for k in keys(bits) {
                        buckets[k].push(anchors.len() as u32);
                    }
                    anchors.push(Anchor {
                        bits,
                        x: x as i16,
                        y: y as i16,
                        zone: zone as u8,
                    });
                }
            }
        }
        Self { anchors, buckets }
    }
}

// Dark Helltide areas can have almost no green or blue. Limit the red
// range to avoid the saturated monster dots and the gold quest icons.
pub(super) fn tide_ink(r: i32, g: i32, b: i32) -> bool {
    (44..155).contains(&r) && r - g >= 23 && g >= b && (31..=104).contains(&(r - b)) && g < 85
}

pub(super) struct Scan<'a> {
    pixels: &'a [u8],
    width: usize,
    first: usize,
    frame_height: usize,
    vp: Viewport,
    threshold: i32,
    tide: bool,
}

impl<'a> Scan<'a> {
    pub fn new(frame: &Frame<'a>, vp: Viewport) -> Option<Self> {
        let mut scan = Self {
            pixels: frame.pixels,
            width: frame.width,
            first: 0,
            frame_height: frame.height,
            vp,
            threshold: 0,
            tide: false,
        };
        let mut hist = [0usize; 256];
        let (mut total, mut warm, mut red, mut ink) = (0usize, 0usize, 0usize, 0usize);
        let stride = ((vp.bottom - vp.top) / 70).max(1) as usize;
        for y in (vp.top..vp.bottom).step_by(stride) {
            for x in (vp.left..vp.right).step_by(stride) {
                let [r, g, b] = scan.rgb(x, y);
                total += 1;
                if r > g && g > b && (50..205).contains(&g) {
                    warm += 1;
                    hist[g as usize] += 1;
                } else if vp.map == Map::Mini && tide_ink(r, g, b) {
                    ink += 1;
                }
                if Self::red(r, g, b) {
                    red += 1;
                }
            }
        }
        if vp.map == Map::World {
            if warm * 5 < total || red * 300 < total {
                return None;
            }
        } else {
            // Count the warm parchment and dark red background separately.
            scan.tide = red * 22 >= total;
            let terrain = if scan.tide { warm + ink } else { warm };
            if terrain * 2 < total || warm * 5 < total {
                return None;
            }
            let quantile = |p| {
                let mut count = 0;
                hist.iter()
                    .position(|n| {
                        count += n;
                        count * 100 >= warm * p
                    })
                    .unwrap_or(0) as i32
            };
            let (low, high) = (quantile(15), quantile(85));
            if scan.tide {
                // Parchment brightness varies with the world underneath the HUD.
                // Anchor the split to the light roads, including the dark hatching.
                scan.threshold = (high * 2 / 3).clamp(36, 62);
            } else {
                if high - low < 14 {
                    return None;
                }
                scan.threshold = (low + high) / 2;
            }
        }
        Some(scan)
    }

    // Sparse samples detect a changed crop while a background job is running.
    // This is used to schedule searches only, never as evidence for drawing.
    pub(super) fn stamp(&self) -> [u64; 8] {
        let vp = self.vp;
        std::array::from_fn(|row| {
            let mut word = 0;
            for k in 0..64 {
                let x = vp.left + (2 * (k % 32) + 1) * (vp.right - vp.left) / 64;
                let y = vp.top + (4 * row as i32 + 2 * (k / 32) + 1) * (vp.bottom - vp.top) / 32;
                word |= (self.dark(x, y) as u64) << k;
            }
            word
        })
    }

    // Keep only the relevant rectangle for one outstanding search. Retain
    // screen coordinates so the returned transform needs no conversion.
    pub(super) fn submit(&self, worker: &mut crate::background::Background<Option<Pose>>) {
        let vp = self.vp;
        let width = (vp.right - vp.left) as usize;
        let mut pixels = Vec::with_capacity(width * (vp.bottom - vp.top) as usize * 4);
        for y in vp.top..vp.bottom {
            let start = (y as usize * self.width + vp.left as usize) * 4;
            pixels.extend_from_slice(&self.pixels[start..start + width * 4]);
        }
        let threshold = self.threshold;
        let tide = self.tide;
        let frame_height = self.frame_height;
        worker.submit(move |ticket| {
            let _span = crate::telemetry::span("hellwyrm_search");
            let scan = Scan {
                pixels: &pixels,
                width,
                vp,
                threshold,
                tide,
                frame_height,
                first: vp.top as usize * width + vp.left as usize,
            };
            scan.locate(|| ticket.cancelled())
        });
    }

    fn rgb(&self, x: i32, y: i32) -> [i32; 3] {
        let i = (y as usize * self.width + x as usize - self.first) * 4;
        [
            self.pixels[i + 2].into(),
            self.pixels[i + 1].into(),
            self.pixels[i].into(),
        ]
    }

    fn red(r: i32, g: i32, b: i32) -> bool {
        r - g >= 38 && g < 85 && r - b >= 44
    }

    // Reject the player arrow, labels, enemy dots and saturated map icons.
    fn road_sample(&self, x: i32, y: i32) -> bool {
        let [r, g, b] = self.rgb(x, y);
        let parchment = r > g && g > b && (45..210).contains(&g) && r - b < 90;
        if !self.tide {
            return parchment;
        }
        // Translucent hatching near the split changes with the terrain behind
        // the HUD. Use only the unambiguous samples in final verification.
        (g - self.threshold).abs() > 6 && (parchment || tide_ink(r, g, b))
    }

    fn dark(&self, x: i32, y: i32) -> bool {
        let [r, g, b] = self.rgb(x, y);
        if self.vp.map == Map::World {
            Self::red(r, g, b)
        } else if self.tide {
            g < self.threshold && tide_ink(r, g, b)
        } else {
            g < self.threshold
        }
    }

    // Normalized binary correlation. Comparing a large number of light pixels
    // alone would allow a blank UI to score well against a sparse map.
    fn score(&self, pose: Pose, grid: i32) -> f32 {
        self.correlate(pose, grid, None)
    }

    fn correlate(&self, pose: Pose, grid: i32, obscured: Option<[i32; 2]>) -> f32 {
        let z = &atlas().zones[pose.zone];
        let [x, y] = z.origin;
        let (l, t) = pose.screen(x as f32, y as f32);
        let (r, b) = pose.screen((x + z.size[0]) as f32, (y + z.size[1]) as f32);
        let vp = self.vp;
        let (l, t) = (vp.left.max(l.ceil() as i32), vp.top.max(t.ceil() as i32));
        let (r, b) = (vp.right.min(r as i32), vp.bottom.min(b as i32));
        if r - l < (vp.right - vp.left) / 15 || b - t < (vp.bottom - vp.top) / 12 {
            return 0.;
        }
        if vp.map == Map::Mini
            && (r - l < (vp.right - vp.left) * 4 / 5 || b - t < (vp.bottom - vp.top) * 4 / 5)
        {
            return 0.;
        }
        let mut counts = [0u32; 4];
        let mut support = [0u32; 4];
        let inv = pose.scale.recip();
        let step = ((r - l).max(b - t) / grid).max(1) as usize;
        for sy in (t..b).step_by(step) {
            let ry = ((sy as f32 - pose.ty) * inv).round() as i32;
            for sx in (l..r).step_by(step) {
                let rx = ((sx as f32 - pose.tx) * inv).round() as i32;
                if obscured.is_some_and(|[x, y]| (rx - x).pow(2) + (ry - y).pow(2) <= 21 * 21) {
                    continue;
                }
                if vp.map == Map::Mini && grid >= 100 && !self.road_sample(sx, sy) {
                    continue;
                }
                let expected = z.dark(rx, ry);
                let observed = self.dark(sx, sy);
                counts[2 * expected as usize + observed as usize] += 1;
                if grid >= 100 && observed && expected {
                    let quadrant = (sx >= (l + r) / 2) as usize + 2 * (sy >= (t + b) / 2) as usize;
                    support[quadrant] += 1;
                }
            }
        }
        let [a, b, c, d] = counts.map(|n| n as f32);
        let n = a + b + c + d;
        if d < n * 0.035 || a < n * 0.10 || d < 12. {
            return 0.;
        }
        // A single red ornament at the edge of the map must not register a zone.
        if grid >= 100
            && vp.map == Map::World
            && support.iter().filter(|&&v| v as f32 >= d * 0.06).count() < 3
        {
            return 0.;
        }
        (a * d - b * c) / ((a + b) * (c + d) * (a + c) * (b + d)).sqrt()
    }

    fn refine(&self, mut pose: Pose, mut pivot: (f32, f32), mut zoom: f32) -> (f32, Pose) {
        let mut step = (pose.scale * 2.0).max(1.);
        for grid in [36, 46, 58, 72, 86, 98] {
            let mut best = (self.score(pose, grid), pose);
            for dir in [-1., 1.] {
                for candidate in [
                    pose.adjusted(pivot, 1. + dir * zoom, 0., 0.),
                    pose.adjusted(pivot, 1., dir * step, 0.),
                    pose.adjusted(pivot, 1., 0., dir * step),
                ] {
                    let score = self.score(candidate, grid);
                    if score > best.0 {
                        best = (score, candidate);
                    }
                }
            }
            pose = best.1;
            pivot = self.center();
            step *= 0.62;
            zoom *= 0.5;
        }
        (self.score(pose, 102), pose)
    }

    fn center(&self) -> (f32, f32) {
        (
            (self.vp.left + self.vp.right) as f32 / 2.,
            (self.vp.top + self.vp.bottom) as f32 / 2.,
        )
    }

    // A waypoint's on-screen size is independent of map zoom. Locate cyan
    // clusters separately, then check many terrain samples around each fit.
    fn waypoints(&self) -> Vec<(f32, f32)> {
        let vp = self.vp;
        let height = self.frame_height;
        let step = (height / 360).max(1);
        let radius = (height as f32 * 0.019).max(7.0);
        let mut clusters: Vec<(f32, f32, usize)> = Vec::new();
        for y in (vp.top..vp.bottom).step_by(step) {
            for x in (vp.left..vp.right).step_by(step) {
                let [r, g, b] = self.rgb(x, y);
                if b - r <= 15 || g - r <= 15 || g < 123 || b < 131 || (g - b).abs() >= 35 {
                    continue;
                }
                let (x, y) = (x as f32, y as f32);
                if let Some((cx, cy, n)) = clusters
                    .iter_mut()
                    .find(|(cx, cy, _)| (x - cx).abs().max((y - cy).abs()) < radius)
                {
                    *n += 1;
                    *cx += (x - *cx) / *n as f32;
                    *cy += (y - *cy) / *n as f32;
                } else if clusters.len() < 96 {
                    clusters.push((x, y, 1));
                }
            }
        }
        clusters
            .into_iter()
            .filter(|c| (6..=200).contains(&c.2))
            .take(40)
            .map(|(x, y, _)| (x, y))
            .collect()
    }

    fn waypoint_pose(&self) -> Option<Pose> {
        let visible = self.waypoints();
        let mini = self.vp.map == Map::Mini;
        let height = (self.vp.bottom - self.vp.top) as f32;
        let mut best = (0.0, None);
        for (zone, z) in atlas().zones.iter().enumerate() {
            for &pt @ [x, y] in &z.waypoints {
                for &(sx, sy) in visible.iter().take(if mini { 2 } else { 40 }) {
                    let at = |scale: f32| Pose {
                        zone,
                        scale,
                        tx: sx - x as f32 * scale,
                        ty: sy - y as f32 * scale,
                    };
                    if mini {
                        // Near a waypoint the reference glyph can fill much of the crop.
                        // Exclude it from the independent check of surrounding roads.
                        let mut scale = height / 145.;
                        while scale < height / 33. {
                            let p = at(scale);
                            let coarse = self.correlate(p, 23, Some(pt));
                            if coarse > 0.42 {
                                let score = self.correlate(p, 102, Some(pt));
                                if score > 0.54 && score > best.0 {
                                    best = (score, Some(p));
                                }
                            }
                            scale *= 1.055;
                        }
                    } else {
                        for &[u, v] in &z.waypoints {
                            if (u, v) <= (x, y) {
                                continue;
                            }
                            let (dx, dy) = ((u - x) as f32, (v - y) as f32);
                            let size = dx * dx + dy * dy;
                            for &(tx, ty) in &visible {
                                let s = ((tx - sx) * dx + (ty - sy) * dy) / size;
                                if s < height / 3600.
                                    || s > height / 200.
                                    || s * s * size < (height * 0.09).powi(2)
                                {
                                    continue;
                                }
                                if (tx - sx - s * dx).abs().max((ty - sy - s * dy).abs())
                                    > height * 0.009
                                {
                                    continue;
                                }
                                let p = at(s);
                                if self.score(p, 31) < 0.26 {
                                    continue;
                                }
                                let (score, p) = self.refine(p, (sx, sy), 0.012);
                                if score > 0.42 && score > best.0 {
                                    best = (score, Some(p));
                                }
                            }
                        }
                    }
                }
            }
        }
        best.1
    }

    // Only a current-frame measurement can turn a worker proposal into marks.
    pub(super) fn track(&self, old: Pose) -> Option<Pose> {
        let mini = self.vp.map == Map::Mini;
        let quality = self.score(old, 102);
        if quality >= 0.93 {
            return Some(old);
        }
        if let Some(measured) = self.follow(old) {
            return Some(measured);
        }
        // A landmark-assisted registration can be weaker than full terrain.
        // Require its original landmark(s) to be present in the current frame.
        if !mini && quality < 0.42 {
            return None;
        }
        let landmarks = self.waypoints();
        let tolerance = (self.frame_height as f32 * 0.009).max(3.0);
        let mut matched = 0;
        for &pt @ [x, y] in &atlas().zones[old.zone].waypoints {
            let (sx, sy) = old.screen(x as f32, y as f32);
            if !landmarks
                .iter()
                .any(|&(u, v)| (u - sx).abs().max((v - sy).abs()) <= tolerance)
            {
                continue;
            }
            matched += 1;
            if (mini && self.correlate(old, 102, Some(pt)) > 0.54) || (!mini && matched >= 2) {
                return Some(old);
            }
        }
        None
    }

    pub(super) fn locate(&self, cancelled: impl Fn() -> bool) -> Option<Pose> {
        let atlas = atlas();
        let index = atlas.terrain.get_or_init(|| Index::build(&atlas.zones, 3));
        let h = (self.vp.bottom - self.vp.top) as f32;
        let mini = self.vp.map == Map::Mini;
        if self.tide {
            // Standard HUD, two common reference-map scales. Search the whole
            // region, including places with no candidate inside the viewport.
            for units in [72.5, 58.] {
                let scale = h / units;
                if let Some(p) = self.search(index, 3., scale, scale, &cancelled) {
                    return Some(p);
                }
            }
            if cancelled() {
                return None;
            }
        }
        let (lo, hi) = if mini {
            (h / 140., h / 42.)
        } else {
            (h / 3600., h / 200.)
        };
        let found = self.search(index, 3., lo, hi, &cancelled);
        if !mini || found.is_some_and(|p| self.score(p, 102) > 0.93) || cancelled() {
            return found.or_else(|| {
                if cancelled() {
                    None
                } else {
                    self.waypoint_pose()
                }
            });
        }
        // Several small bends can resemble a larger road at a different
        // scale. Compare both fits before accepting a partial match.
        let close = atlas.close.get_or_init(|| Index::build(&atlas.zones, 2));
        let nearby = self.search(close, 2., h / 58., h / 28., &cancelled);
        if cancelled() {
            return None;
        }
        found
            .into_iter()
            .chain(nearby)
            .max_by(|a, b| self.score(*a, 102).total_cmp(&self.score(*b, 102)))
            .or_else(|| self.waypoint_pose())
    }

    fn search(
        &self,
        index: &Index,
        spacing: f32,
        mut scale: f32,
        max: f32,
        cancelled: impl Fn() -> bool,
    ) -> Option<Pose> {
        let vp = self.vp;
        let mini = vp.map == Map::Mini;
        let close = spacing == 2.;
        let h = (vp.bottom - vp.top) as f32;
        let accept = if close {
            0.76
        } else if mini {
            0.68
        } else {
            0.56
        };
        let fixed_scale = scale == max;
        let mut best = Vec::with_capacity(32);
        while scale <= max {
            if cancelled() {
                return None;
            }
            let half = (scale * spacing * 7.).ceil() as i32;
            let stride = if fixed_scale {
                (h / 36.).max(2.)
            } else if close {
                (h / 20.).max(2.)
            } else if mini {
                (h / 6.).max(2.)
            } else {
                (scale * 42.).max(h / 16.)
            } as usize;
            for y in (vp.top + half..vp.bottom - half).step_by(stride) {
                for x in (vp.left + half..vp.right - half).step_by(stride) {
                    // Outside Helltide most of the full map is empty. A cheap
                    // central test discards these windows before building all 64 bits.
                    if !mini
                        && !self.dark(x, y)
                        && !self.dark(x + half / 2, y)
                        && !self.dark(x, y + half / 2)
                    {
                        continue;
                    }
                    let stamp = descriptor(|dx, dy| {
                        self.dark(
                            x + (dx as f32 * spacing * scale).round() as i32,
                            y + (dy as f32 * spacing * scale).round() as i32,
                        )
                    });
                    if !(13..=50).contains(&stamp.count_ones()) {
                        continue;
                    }
                    let mut nearest = (if mini { 12 } else { 8 }, None);
                    for key in keys(stamp) {
                        for &id in index.buckets[key].iter().take(100) {
                            let a = &index.anchors[id as usize];
                            let err = (stamp ^ a.bits).count_ones();
                            if err < nearest.0 {
                                nearest = (err, Some(a));
                            }
                        }
                    }
                    let Some(a) = nearest.1 else { continue };
                    let p = Pose {
                        zone: a.zone as usize,
                        scale,
                        tx: x as f32 - a.x as f32 * scale,
                        ty: y as f32 - a.y as f32 * scale,
                    };
                    let score = self.score(p, 21);
                    if score > 0.72 && (!mini || score > 0.82) {
                        let (quality, pose) =
                            self.refine(p, (x as f32, y as f32), if mini { 0.035 } else { 0.010 });
                        if quality > if mini { 0.95 } else { 0.84 } {
                            return Some(pose);
                        }
                    }
                    if score > if mini { 0.43 } else { 0.16 } {
                        best.push((score, p, (x as f32, y as f32)));
                    }
                }
            }
            scale *= if close {
                1.032
            } else if mini {
                1.065
            } else {
                1.035
            };
        }
        best.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let mut found: Option<(f32, Pose)> = None;
        for (_, p, pivot) in best.into_iter().take(if close { 9 } else { 5 }) {
            let (score, p) = self.refine(p, pivot, if mini { 0.035 } else { 0.010 });
            if score >= accept && found.is_none_or(|(s, _)| s < score) {
                found = Some((score, p));
            }
        }
        found.map(|(_, p)| p)
    }
}
