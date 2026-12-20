use crate::affix::{tooltip_crop, AffixFrameTiming, AffixView};
use crate::matcher::RectI;
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::time::{Duration, Instant};

const STEP: usize = 2;

pub struct AffixTrace {
    output: File,
    epoch: Instant,
    pointer: Option<(i32, i32)>,
    hover: Option<Instant>,
    last_dispatch: u64,
    before_hover: u64,
    pending: [Option<u64>; 2],
    presented: [bool; 2],
    frames: VecDeque<Sample>,
}

struct Sample {
    at: Instant,
    source: Option<Instant>,
    grab_ms: f64,
    left: usize,
    cols: usize,
    rows: usize,
    pixels: Vec<u8>,
    scanner: Option<AffixFrameTiming>,
}

impl AffixTrace {
    pub fn open() -> Option<Self> {
        let path = std::env::var_os("D4_AFFIX_TRACE")?;
        let output = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()?;
        Some(Self::with_output(output))
    }

    fn with_output(output: File) -> Self {
        Self {
            output,
            epoch: Instant::now(),
            pointer: None,
            hover: None,
            last_dispatch: 0,
            before_hover: 0,
            pending: [None; 2],
            presented: [false; 2],
            frames: VecDeque::with_capacity(48),
        }
    }

    pub fn write(&mut self, value: serde_json::Value) {
        let _ = writeln!(self.output, "{value}");
    }

    pub fn observe_pointer(
        &mut self,
        cursor: (f32, f32),
        size: (usize, usize),
        active: bool,
        now: Instant,
    ) -> Option<Instant> {
        let point = (cursor.0 as i32, cursor.1 as i32);
        if !active || tooltip_crop(size.0, size.1, point).is_none() {
            self.end_hover();
        } else if self
            .pointer
            .is_none_or(|(x, y)| (point.0 - x).abs().max((point.1 - y).abs()) > 5)
        {
            self.end_hover();
            // The pointer is used for latency measurement only.
            self.pointer = Some(point);
            self.hover = Some(now);
            self.before_hover = self.last_dispatch;
            self.presented = [false; 2];
            // A scene interruption can split a stationary hover. Preserve
            // the actual gap, including frames that had no valid scene.
            self.write(serde_json::json!({
                "event":"hover", "point":[point.0,point.1], "start_ms":millis(now - self.epoch)
            }));
        }
        self.hover.filter(|t| t.elapsed() <= Duration::from_secs(2))
    }

    pub fn end_hover(&mut self) {
        if let Some(hover) = self.hover.take() {
            let point = self.pointer.take();
            self.write(serde_json::json!({
                "event":"hover_end", "point":point, "ms":millis(hover.elapsed()),
                "presented":self.presented,
                "scanner_frames":self.frames.iter().filter_map(|f| f.scanner.as_ref()).collect::<Vec<_>>(),
            }));
            self.pending = [None; 2];
            self.frames.clear();
        }
    }

    pub fn capture(
        &mut self,
        frame: &[u8],
        size: (usize, usize),
        cursor: (f32, f32),
        grabbed: Option<(Instant, Instant)>,
        source: Option<Instant>,
        scanner: Option<AffixFrameTiming>,
    ) {
        let (Some(hover), Some((began, at))) = (self.hover, grabbed) else {
            return;
        };
        if self.presented == [true; 2]
            || at.saturating_duration_since(hover) > Duration::from_secs(2)
        {
            return;
        }
        let (width, height) = size;
        let Some(crop) = tooltip_crop(width, height, (cursor.0 as i32, cursor.1 as i32)) else {
            return;
        };
        let left = (crop.x as usize / STEP) * STEP;
        let cols = (crop.w as usize + crop.x as usize - left) / STEP;
        let rows = height / STEP;
        let mut pixels = Vec::with_capacity(rows * cols);
        for row in (0..rows * STEP).step_by(STEP) {
            let start = (row * width + left) * 4;
            for pixel in frame[start..start + cols * STEP * 4].chunks_exact(STEP * 4) {
                pixels.push(pixel[0].max(pixel[1]).max(pixel[2]));
            }
        }
        if self.frames.len() == 48 {
            self.frames.pop_front();
        }
        self.frames.push_back(Sample {
            at,
            source,
            grab_ms: millis(at - began),
            left,
            cols,
            rows,
            pixels,
            scanner,
        });
    }

    pub fn dispatch(&mut self, scan: u64, now: Instant) {
        self.last_dispatch = scan;
        let since_hover = |at: Instant| {
            self.hover
                .map(|hover| millis(at.saturating_duration_since(hover)))
        };
        self.write(serde_json::json!({
            "event":"scan", "scan":scan, "hover_ms":since_hover(now),
            "frame_ms":self.frames.back().and_then(|frame| since_hover(frame.at)),
            "scanner":self.frames.back().and_then(|frame| frame.scanner.as_ref()),
        }));
    }

    // Another card can already be queued in the tick that delivers this reply.
    // Attribute the render to the applied scan, never the latest dispatch.
    pub fn completion(&mut self, value: serde_json::Value) {
        if let (Some(scan), Some(card @ 0..=1)) = (value["scan"].as_u64(), value["card"].as_u64()) {
            if scan > self.before_hover && value["changed"] == true && value["result"] == "view" {
                self.pending[card as usize] = Some(scan);
            }
        }
        self.write(value);
    }

    pub fn present(
        &mut self,
        views: [Option<&AffixView>; 2],
        draw_start: Instant,
        presented: Instant,
        rss: f64,
    ) {
        for (card, view) in views.into_iter().enumerate() {
            if let (Some(scan), Some(view)) = (self.pending[card].take(), view) {
                self.presented[card] = true;
                self.record_view((card, scan), view, draw_start, presented, rss);
            }
        }
    }

    fn record_view(
        &mut self,
        (card, scan): (usize, u64),
        view: &AffixView,
        draw_start: Instant,
        presented: Instant,
        rss: f64,
    ) {
        let Some(hover) = self.hover else {
            return;
        };
        let since_hover = |at: Instant| millis(at.saturating_duration_since(hover));
        let mut observed = None;
        let mut readable = None;
        let mut gains = Vec::new();
        if let Some(reference) = self.frames.back() {
            // Track the eventual header and first marked line in earlier captures.
            // A gain below 1 is expected while the tooltip fades in.
            let points: Vec<_> = std::iter::once(view.tooltip_header())
                .chain(view.rows.first().map(|first| RectI { w: first.w.min(200), ..*first }))
                .flat_map(|rect| reference.signals(rect))
                .collect();
            if points.len() >= 20 {
                gains = self.frames.iter().map(|f| f.gain(&points)).collect();
                let mut first_visible = None;
                let mut first_readable = None;
                for (sample, &gain) in self.frames.iter().zip(&gains).rev() {
                    if gain >= 0.35 {
                        first_visible = Some(sample);
                    } else {
                        break;
                    }
                    if gain >= 0.85 && first_readable != Some(false) {
                        readable = Some(since_hover(sample.at));
                        first_readable = Some(true);
                    } else {
                        first_readable = Some(false);
                    }
                }
                observed = first_visible.map(|frame| since_hover(frame.at));
            }
        }
        self.write(serde_json::json!({
            "event":"present", "scan":scan, "slot":view.slot, "title":view.title, "rows":view.rows.len(),
            "card":card, "header_x":view.tooltip_header().x, "power":view.item_power(),
            "row_centers":view.rows.iter().map(|r| r.y as f32 + r.h as f32 / 2.0).collect::<Vec<_>>(),
            "socket_marks":view.sockets.marks.iter().map(|(r, kind)| {
                (format!("{kind:?}"), r.x, r.y, r.w, r.h)
            }).collect::<Vec<_>>(),
            "ms":since_hover(presented), "draw_ms":millis(presented - draw_start),
            "visible_ms":observed, "readable_ms":readable, "working_set_mib":rss,
            "gains":gains,
            "source_ms":self.frames.iter().map(|f| f.source.map(|t| {
                if t < hover { -millis(hover - t) } else { millis(t - hover) }
            })).collect::<Vec<_>>(),
            "frames":self.frames.iter().map(|f| [since_hover(f.at), f.grab_ms]).collect::<Vec<_>>(),
            "scanner_frames":self.frames.iter().filter_map(|f| f.scanner.as_ref()).collect::<Vec<_>>(),
        }));
    }
}

impl Drop for AffixTrace {
    fn drop(&mut self) {
        self.end_hover();
    }
}

impl Sample {
    fn edge(&self, x: usize, y: usize) -> f64 {
        let col = (x.saturating_sub(self.left)) / STEP;
        let row = y / STEP;
        if x < self.left || col == 0 || col + 1 >= self.cols || row >= self.rows {
            return 0.0;
        }
        let pos = row * self.cols + col;
        let base = (f64::from(self.pixels[pos - 1]) + f64::from(self.pixels[pos + 1])) / 2.0;
        (f64::from(self.pixels[pos]) - base).max(0.0)
    }

    fn signals(&self, rect: RectI) -> Vec<(usize, usize, f64)> {
        let mut points = Vec::new();
        for y in (rect.y.max(0) as usize..(rect.y + rect.h).max(0) as usize).step_by(STEP) {
            for x in (rect.x.max(0) as usize..(rect.x + rect.w).max(0) as usize).step_by(STEP) {
                let edge = self.edge(x, y);
                if edge >= 39.0 {
                    points.push((x, y, edge));
                }
            }
        }
        points
    }

    fn gain(&self, points: &[(usize, usize, f64)]) -> f64 {
        let mut strength = 0.0;
        let mut matched = 0.0;
        for &(x, y, edge) in points {
            matched += self.edge(x, y).min(edge);
            strength += edge;
        }
        matched / strength
    }
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn applied_scan_belongs_to_its_own_side_and_hover() {
        let path = std::env::temp_dir().join(format!("honghud-trace-{}.jsonl", std::process::id()));
        {
            let mut trace = AffixTrace::with_output(File::create(&path).unwrap());
            let size = (2560, 1440);
            let hover = trace.observe_pointer((2018.0, 1013.0), size, true, Instant::now()).unwrap();
            trace.dispatch(1, hover);
            trace.dispatch(2, hover);
            let reply = |scan, card, changed| {
                json!({
                    "scan":scan, "card":card, "changed":changed, "result":"view"
                })
            };
            trace.completion(reply(1, 1, true));
            trace.completion(reply(2, 0, false));
            assert_eq!(trace.pending, [None, Some(1)]);
            trace.observe_pointer((1722.0, 1011.0), size, true, Instant::now()).unwrap();
            trace.completion(reply(2, 0, true));
            assert_eq!(trace.pending, [None; 2]);
            trace.dispatch(3, Instant::now());
            trace.completion(reply(3, 0, true));
            assert_eq!(trace.pending, [Some(3), None]);
        }
        let log = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(log.matches("hover_end").count(), 2);
        let starts: Vec<_> = log.lines().map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .filter_map(|event| event["start_ms"].as_f64()).collect();
        assert_eq!(starts.len(), 2);
        assert!(starts[1] >= starts[0]);
    }
}
