//! Opt-in bounded presentation probe. No captured pixels, text or player data.
use crate::{feedback::Feedback, Direct2DOverlay};
use std::{
    fs::OpenOptions,
    io::Write,
    time::{Duration, Instant},
};

pub(crate) struct Bench {
    log: std::fs::File,
    start: Instant,
    last: Instant,
    samples: u32,
}

impl Bench {
    pub fn open() -> Option<Self> {
        let path = std::env::var_os("D4_CARD_BENCH")?;
        let log = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .ok()?;
        let start = Instant::now();
        Some(Self {
            log,
            start,
            last: start,
            samples: 0,
        })
    }

    pub fn due(&mut self, ready: bool) -> bool {
        if !ready || self.samples >= 48 || self.last.elapsed() < Duration::from_millis(100) {
            return false;
        }
        self.last = Instant::now();
        self.samples += 1;
        true
    }

    pub fn record(
        &mut self,
        time: Duration,
        forced: bool,
        submitted: bool,
        layer: &Direct2DOverlay,
        feedback: Feedback,
        paired: bool,
    ) {
        let row = serde_json::json!({
            "at_ms":self.start.elapsed().as_millis(), "mode":format!("{:?}",crate::card_mode()),
            "sample":forced.then_some(self.samples), "render_us":time.as_micros(),
            "ok":submitted,"gpu":layer.card_gpu_active(),"static":layer.card_layer_active(),
            "ready":layer.card_ready(),"pair":paired,
            "panel":layer.detail_panel.map(|r| [r.x,r.y,r.w,r.h]),
            "overlap":layer.detail_panel.is_some_and(|r| feedback.overlaps(r)),
        });
        let _ = writeln!(self.log, "{row}");
    }
}
