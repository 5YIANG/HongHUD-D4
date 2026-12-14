//! Helltide candidate markers. Capture pixels are the only live input.
//! Never carry a pose through a different frame without measuring it again.
use crate::diagnostics_settings::HellwyrmSettings as Options;
use crate::{background::Background, paragon::Frame, scene::Scene};
use std::time::{Duration, Instant};

mod terrain;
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
    worker: Option<Background<Option<Pose>>>,
    view: Option<Viewport>,
    // Reopening the same map gets a one-shot proposal, revalidated from pixels.
    hints: [Option<(Viewport, Pose, Instant)>; 2],
    requested: Option<[u64; 8]>,
    retry_at: Option<Instant>,
}

impl Layer {
    pub fn start(&mut self, dir: &std::path::Path) -> std::io::Result<()> {
        let zones = match terrain::read_zones(dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        let mut worker = Background::new("hellwyrm-search")?;
        terrain::install(zones);
        worker.submit(|_| {
            terrain::warm();
            None
        });
        // An empty warm-up result schedules the current map via the missing stamp.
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
        true
    }

    pub fn active(&self) -> bool {
        self.view.is_some()
    }

    pub fn capture_interval(&self, dragging: bool) -> Option<Duration> {
        let view = self.view?;
        let millis = match view.map {
            Map::World if dragging => 16,
            Map::World => 24,
            Map::Mini => 32,
        };
        Some(Duration::from_millis(millis))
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
        let mini = hud || Viewport::framed_minimap(frame);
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
                        return self.publish(current, vp, frame.height, now) || changed;
                    }
                }
            }
        }
        if let Some((_, previous)) = self.lock {
            if let Some(pose) = scan.track(previous) {
                return self.publish(pose, vp, frame.height, now) || changed;
            }
            self.lock = None;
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
            scan.submit(worker);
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
                return self.publish(current, vp, frame.height, now);
            }
        }
        let stamp = scan.stamp();
        if answer.is_none() || self.moved(&stamp) {
            // A transition or a moving crop superseded the previous request.
            // Submit even if WGC has already stopped at a static map.
            self.search(&scan, stamp);
        } else {
            self.retry_at = Some(now + Duration::from_millis(120));
        }
        false
    }

    fn publish(&mut self, pose: Pose, vp: Viewport, height: usize, now: Instant) -> bool {
        self.retry_at = None;
        self.hints[vp.map as usize] = Some((vp, pose, now));
        self.lock = Some((vp.map, pose));
        let next = project(pose, vp, height);
        if self.marks == next {
            return false;
        }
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
