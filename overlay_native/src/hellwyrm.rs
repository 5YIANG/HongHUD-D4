//! Helltide candidate markers. Capture pixels are the only live input.
//! Never carry a pose through a different frame without measuring it again.
use crate::diagnostics_settings::HellwyrmSettings as Options;
use crate::{background::Background, paragon::Frame, scene::Scene};
use std::time::{Duration, Instant};

mod terrain;
pub(crate) use terrain::precompute;
use terrain::{atlas, Pose};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Map {
    World,
    Mini,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Viewport {
    map: Map,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Viewport {
    fn new(map: Map, width: usize, height: usize) -> Self {
        let w = width as i32;
        let h = |portion: f32| (height as f32 * portion).round() as i32;
        match map {
            // The game anchors its HUD to the right client edge, even on ultrawide displays.
            Map::Mini => Self {
                map,
                // The inner parchment at 1080p is x=1608..1896, y=48..256.
                // Leave the quest title, outer frame and under-map labels out.
                left: w - h(0.289),
                top: h(0.044),
                right: w - h(0.022),
                bottom: h(0.237),
            },
            Map::World => Self {
                map,
                left: h(0.012),
                top: h(0.080),
                right: w - h(0.012),
                bottom: h(0.892),
            },
        }
    }

    // At wide zoom, the world map itself can look like a framed parchment
    // in the upper right. Check the active map tab and close button together.
    fn world_header(frame: &Frame<'_>) -> bool {
        let h = frame.height;
        let red = |cx: usize| {
            let mut count = 0;
            for j in 0..6 {
                for i in 0..8 {
                    let x = cx + h * (i * 3) / 1000 - h * 10 / 1000;
                    let y = h * (18 + j * 4) / 1000;
                    let k = (y * frame.width + x) * 4;
                    let [b, g, r] = [frame.pixels[k], frame.pixels[k + 1], frame.pixels[k + 2]];
                    count += usize::from(r > 65 && r.saturating_sub(g.max(b)) > 38);
                }
            }
            count >= 8
        };
        red(frame.width - h * 23 / 1000) && red(frame.width / 2 - h * 154 / 1000)
    }

    // A compressed or scaled HUD can lose the life-globe/skill-bar probe.
    // Check the parchment and its three outer borders independently of it.
    fn framed_minimap(frame: &Frame<'_>) -> bool {
        let vp = Self::new(Map::Mini, frame.width, frame.height);
        let pad = (frame.height / 50) as i32;
        let parchment = |x: i32, y: i32| {
            let i = (y as usize * frame.width + x as usize) * 4;
            let [b, g, r] = [frame.pixels[i], frame.pixels[i + 1], frame.pixels[i + 2]];
            (r > g && g > b && (65..190).contains(&g))
                || terrain::tide_ink(r.into(), g.into(), b.into())
        };
        let mut inside = 0;
        let mut outside = [0; 3];
        for i in 0..20 {
            let x = vp.left + (2 * i + 1) * (vp.right - vp.left) / 40;
            let y = vp.top + (2 * i + 1) * (vp.bottom - vp.top) / 40;
            inside +=
                i32::from(parchment(x, y)) + i32::from(parchment(x, vp.top + vp.bottom - 1 - y));
            outside[0] += i32::from(parchment(vp.left - pad, y));
            outside[1] += i32::from(parchment(x, vp.top - pad));
            outside[2] += i32::from(parchment(x, vp.bottom + pad));
        }
        inside >= 30 && outside.into_iter().filter(|&n| n <= 8).count() >= 2
    }

    fn contains(self, x: i32, y: i32, pad: i32) -> bool {
        x >= self.left + pad && x < self.right - pad && y >= self.top + pad && y < self.bottom - pad
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct Marks {
    pub zone: String,
    pub mini: bool,
    // Radii are in physical client pixels.
    pub radius: i32,
    pub points: Vec<(i32, i32)>,
    pub arrow: Option<[(i32, i32); 3]>,
}

impl Marks {
    pub fn visible(&self) -> bool {
        self.arrow.is_some() || !self.points.is_empty()
    }
}

#[derive(Default)]
pub(crate) struct Layer {
    options: Options,
    pub marks: Marks,
    lock: Option<(Map, Pose)>,
    displayed: Option<(Viewport, Pose)>,
    world_reference: Vec<(u8, bool)>,
    mini_reference: Option<[u64; 8]>,
    verified: Option<Instant>,
    quiet: u8,
    burst: u8,
    misses: u8,
    pending: Option<(std::path::PathBuf, std::path::PathBuf)>,
    scratch: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    world_still: bool,
    worker: Option<Background<Option<Pose>>>,
    view: Option<Viewport>,
    // Reopening the same map gets a one-shot proposal, revalidated from pixels.
    hints: [Option<(Viewport, Pose, Instant)>; 2],
    requested: Option<[u64; 8]>,
    retry_at: Option<Instant>,
}

impl Layer {
    pub fn start(&mut self, home: &std::path::Path, data: &std::path::Path) -> std::io::Result<()> {
        if !self.options.minimap && !self.options.world {
            self.pending = Some((home.to_owned(), data.to_owned()));
            return Ok(());
        }
        let zones = match crate::hellwyrm_data::load(home, data) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        let worker = Background::new("hellwyrm-search")?;
        terrain::install(zones, data.join("hellwyrm"));
        self.worker = Some(worker);
        Ok(())
    }

    pub fn enabled(&self) -> bool {
        self.worker.is_some() && (self.options.minimap || self.options.world)
    }

    pub fn set_options(&mut self, options: Options) -> bool {
        if self.options == options {
            return false;
        }
        self.options = options;
        self.clear();
        if options.minimap || options.world {
            if let Some((home, data)) = self.pending.take() {
                if let Err(e) = self.start(&home, &data) {
                    crate::telemetry::event(
                        crate::telemetry::Level::Warn,
                        "hellwyrm_unavailable",
                        e,
                    );
                }
            }
        }
        true
    }

    pub fn active(&self) -> bool {
        self.view.is_some()
    }

    pub fn capture_interval(&self, dragging: bool) -> Option<Duration> {
        let view = self.view?;
        let millis = match view.map {
            Map::World if dragging || self.burst > 0 => 16,
            _ if self.misses >= 2 => 96,
            Map::World if self.quiet >= 4 => 96,
            Map::Mini if self.quiet >= 4 => 64,
            Map::World => 24,
            Map::Mini => 32,
        };
        Some(Duration::from_millis(millis))
    }

    pub fn world_active(&self) -> bool {
        self.view.is_some_and(|v| v.map == Map::World)
    }

    pub fn drag(&mut self) -> bool {
        if self.view.is_some_and(|v| v.map == Map::World) {
            self.burst = 6;
            self.quiet = 0;
            return true;
        }
        false
    }

    pub fn fast_poll(&self) -> bool {
        self.active() && (self.burst > 0 || (self.quiet < 4 && self.misses < 2))
    }

    pub fn clear(&mut self) -> bool {
        self.hints = [None; 2];
        self.hide()
    }

    fn hide(&mut self) -> bool {
        if self.view.take().is_some() {
            if let Some(worker) = &mut self.worker {
                worker.invalidate();
            }
        }
        self.retry_at = None;
        self.requested = None;
        self.lock = None;
        self.displayed = None;
        self.world_reference.clear();
        self.mini_reference = None;
        self.verified = None;
        self.quiet = 0;
        self.burst = 0;
        self.misses = 0;
        self.world_still = false;
        std::mem::take(&mut self.marks) != Marks::default()
    }

    pub fn observe(&mut self, frame: &Frame<'_>, scene: Scene, hud: bool, now: Instant) -> bool {
        if !matches!(scene, Scene::Idle | Scene::Unknown)
            || frame.height < 360
            || frame.width < frame.height
            || frame
                .width
                .checked_mul(frame.height)
                .and_then(|n| n.checked_mul(4))
                != Some(frame.pixels.len())
        {
            return self.clear();
        }
        if !self.enabled() {
            return self.clear();
        }
        let mini = (hud || Viewport::framed_minimap(frame)) && !Viewport::world_header(frame);
        let map = if mini { Map::Mini } else { Map::World };
        if (mini && !self.options.minimap) || (!mini && !self.options.world) {
            return self.clear();
        }
        let vp = Viewport::new(map, frame.width, frame.height);
        let switched = self.view != Some(vp);
        let mut changed = false;
        if switched {
            changed = self.hide();
            self.view = Some(vp);
        }
        let Some(scan) = terrain::Scan::new(frame, vp) else {
            return self.hide() || changed;
        };
        if switched {
            if let Some((last, hint, when)) = self.hints[map as usize].take() {
                if vp == last && now.saturating_duration_since(when) < Duration::from_secs(30) {
                    if let Some(current) = scan.track(hint) {
                        return self.measured(current, vp, frame, now) || changed;
                    }
                }
            }
        }
        self.burst = self.burst.saturating_sub(1);
        if let Some((_, previous)) = self.lock {
            let still = match map {
                Map::World => self.same_world(frame, vp),
                Map::Mini => self.mini_reference.is_some_and(|last| {
                    last.iter()
                        .zip(scan.stamp())
                        .map(|(a, b)| (a ^ b).count_ones())
                        .sum::<u32>()
                        < 8
                }),
            };
            if still {
                self.quiet = self.quiet.saturating_add(1);
                if self.burst == 0
                    && self.verified.is_some_and(|t| {
                        now.saturating_duration_since(t) < Duration::from_millis(400)
                    })
                {
                    crate::telemetry::count("hellwyrm_still_reused");
                    return changed;
                }
            } else {
                self.quiet = 0;
                if map == Map::World {
                    self.burst = 6;
                }
            }
            crate::telemetry::count("hellwyrm_track");
            if let Some(pose) = scan.track(previous) {
                return self.measured(pose, vp, frame, now) || changed;
            }
            crate::telemetry::count("hellwyrm_lost");
            self.lock = None;
            // Withdraw immediately. Keep only a reference for a short,
            // independently verified reacquisition of this same world view.
            self.world_still = false;
            changed |= self.marks.visible();
            self.marks = Marks::default();
        }
        changed |= self.poll(frame, now);
        if self.view == Some(vp)
            && self.lock.is_none()
            && self.worker.as_ref().is_some_and(|w| w.ready())
        {
            let stamp = scan.stamp();
            if self.retry_at.is_none_or(|time| now >= time) || self.moved(&stamp) {
                self.search(&scan, stamp);
            }
        }
        changed
    }

    fn moved(&self, stamp: &[u64; 8]) -> bool {
        self.requested.is_none_or(|last| {
            last.iter()
                .zip(stamp)
                .map(|(a, b)| (a ^ b).count_ones())
                .sum::<u32>()
                >= 12
        })
    }

    fn search(&mut self, scan: &terrain::Scan<'_>, stamp: [u64; 8]) {
        if let Some(worker) = self.worker.as_mut().filter(|w| w.ready()) {
            self.requested = Some(stamp);
            self.retry_at = None;
            scan.submit(worker, self.scratch.clone());
        }
    }

    // WGC can stop sending frames while the world map is stationary. Consume
    // the result against the latest valid buffer even on an unchanged tick.
    pub fn poll(&mut self, frame: &Frame<'_>, now: Instant) -> bool {
        let Some(vp) = self.view else { return false };
        let Some(worker) = self.worker.as_mut().filter(|w| !w.ready()) else {
            return false;
        };
        let answer = worker.poll();
        if !worker.ready() || self.lock.is_some() {
            return false;
        }
        if vp != Viewport::new(vp.map, frame.width, frame.height)
            || frame
                .width
                .checked_mul(frame.height)
                .and_then(|n| n.checked_mul(4))
                != Some(frame.pixels.len())
        {
            return self.clear();
        }
        let Some(scan) = terrain::Scan::new(frame, vp) else {
            return self.hide();
        };
        if let Some(Some(pose)) = answer {
            if let Some(current) = scan.track(pose) {
                return self.measured(current, vp, frame, now);
            }
        }
        let stamp = scan.stamp();
        if answer.is_none() || self.moved(&stamp) {
            // A transition or a moving crop superseded the previous request.
            // Submit even if WGC has already stopped at a static map.
            self.search(&scan, stamp);
        } else {
            self.misses = (self.misses + 1).min(4);
            self.retry_at = Some(now + Duration::from_millis(120 << (self.misses - 1)));
        }
        false
    }

    fn world_samples<'a>(
        frame: &'a Frame<'_>,
        vp: Viewport,
    ) -> impl Iterator<Item = (u8, bool)> + 'a {
        (0..72).flat_map(move |j| {
            let y = vp.top + (2 * j + 1) * (vp.bottom - vp.top) / 144;
            (0..128).map(move |i| {
                let x = vp.left + (2 * i + 1) * (vp.right - vp.left) / 256;
                let i = (y as usize * frame.width + x as usize) * 4;
                let [b, g, r] = [frame.pixels[i], frame.pixels[i + 1], frame.pixels[i + 2]];
                (g, terrain::Scan::red(r.into(), g.into(), b.into()))
            })
        })
    }

    fn same_world(&self, frame: &Frame<'_>, vp: Viewport) -> bool {
        if self.world_reference.is_empty() {
            return false;
        }
        let limit = self.world_reference.len() / 50;
        let (mut brightness_changes, mut terrain_changes, mut terrain_samples) = (0, 0, 0);
        for ((g, red), &(prev_g, prev_red)) in
            Self::world_samples(frame, vp).zip(&self.world_reference)
        {
            brightness_changes += usize::from(g.abs_diff(prev_g) > 40);
            if brightness_changes > limit {
                return false;
            }
            terrain_samples += usize::from(red || prev_red);
            terrain_changes += usize::from(red != prev_red);
        }
        // A zoomed-out region may occupy less than 2% of the viewport. Compare
        // its red mask against its own footprint, allowing a few noisy samples.
        terrain_changes <= (terrain_samples / 10).max(8)
    }

    fn measured(&mut self, pose: Pose, vp: Viewport, frame: &Frame<'_>, now: Instant) -> bool {
        self.verified = Some(now);
        self.misses = 0;
        self.world_still = vp.map == Map::World && self.same_world(frame, vp);
        let changed = self.publish(pose, vp, frame.height, now);
        if vp.map == Map::World {
            if changed || self.world_reference.is_empty() || !self.marks.visible() {
                self.world_reference.clear();
                self.world_reference.extend(Self::world_samples(frame, vp));
            }
        } else {
            self.mini_reference = terrain::Scan::new(frame, vp).map(|s| s.stamp());
        }
        changed
    }

    fn publish(&mut self, pose: Pose, vp: Viewport, height: usize, now: Instant) -> bool {
        self.retry_at = None;
        if self.world_still && !self.marks.visible() {
            if let Some((last, shown)) = self.displayed {
                if last == vp
                    && shown.zone == pose.zone
                    && self.hints[vp.map as usize].is_some_and(|(_, _, t)| {
                        now.saturating_duration_since(t) < Duration::from_millis(400)
                    })
                {
                    self.marks = project(shown, vp, height);
                    self.lock = Some((vp.map, pose));
                    self.hints[vp.map as usize] = Some((vp, pose, now));
                    return true;
                }
            }
        }
        self.hints[vp.map as usize] = Some((vp, pose, now));
        self.lock = Some((vp.map, pose));
        // Keep measuring against the latest frame, but anchor drawing to the
        // last displayed transform. Subpixel motion accumulates during a pan.
        if let Some((last, shown)) = self.displayed {
            if last == vp && shown.zone == pose.zone && self.marks.visible() {
                if self.world_still && vp.map == Map::World {
                    return false;
                }
                let zoom = pose.scale / shown.scale;
                // Measure displacement in screen space. Comparing tx alone
                // mistakes zoom around a distant atlas origin for a large pan.
                let drift = |lo: i32, hi: i32, old: f32, new: f32| {
                    let delta = |x: i32| ((x as f32 - old) * zoom + new - x as f32).abs();
                    delta(lo).max(delta(hi))
                };
                let tolerance = (height as f32 * 0.003).clamp(2., 5.);
                if drift(vp.left, vp.right, shown.tx, pose.tx) <= tolerance
                    && drift(vp.top, vp.bottom, shown.ty, pose.ty) <= tolerance
                {
                    return false;
                }
            }
        }
        self.displayed = Some((vp, pose));
        let next = project(pose, vp, height);
        if self.marks == next {
            return false;
        }
        crate::telemetry::count("hellwyrm_marks_changed");
        self.marks = next;
        true
    }
}

fn project(pose: Pose, vp: Viewport, height: usize) -> Marks {
    let zone = &atlas().zones[pose.zone];
    let mini = vp.map == Map::Mini;
    let radius = ((height as f32 / 1080.0) * if mini { 6.0 } else { 7.0 })
        .round()
        .clamp(3., 14.) as i32;
    let mut points = Vec::new();
    for &[x, y] in &zone.points {
        let (sx, sy) = pose.screen(x as f32, y as f32);
        let (sx, sy) = (sx.round() as i32, sy.round() as i32);
        if vp.contains(sx, sy, radius + 3) {
            points.push((sx, sy));
        }
    }
    // A small viewport often contains no spawn at the current zoom. Keep the
    // nearest direction distinct from an actual candidate inside the viewport.
    let arrow = if mini && points.is_empty() {
        let cx = (vp.left + vp.right) as f32 * 0.5;
        let cy = (vp.top + vp.bottom) as f32 * 0.5;
        let (dx, dy) = zone
            .points
            .iter()
            .map(|&[x, y]| {
                let (x, y) = pose.screen(x as f32, y as f32);
                (x - cx, y - cy)
            })
            .min_by(|(x, y), (u, v)| (x * x + y * y).total_cmp(&(u * u + v * v)))
            .unwrap();
        let pad = (radius + 4) as f32;
        let edge =
            ((cx - vp.left as f32 - pad) / dx.abs()).min((cy - vp.top as f32 - pad) / dy.abs());
        let size = (radius as f32 * 2.2).max(8.);
        let (ux, uy) = (dx / dx.hypot(dy), dy / dx.hypot(dy));
        let (px, py) = (cx + edge * dx, cy + edge * dy);
        let vertex = |side: f32| {
            (
                (px - size * (ux + 0.65 * side * uy)).round() as i32,
                (py - size * (uy - 0.65 * side * ux)).round() as i32,
            )
        };
        Some([
            vertex(-1.),
            (px.round() as i32, py.round() as i32),
            vertex(1.),
        ])
    } else {
        None
    };
    if points.is_empty() && arrow.is_none() {
        return Marks::default();
    }
    Marks {
        zone: zone.name.clone(),
        mini,
        radius,
        points,
        arrow,
    }
}

#[cfg(test)]
mod tests;
