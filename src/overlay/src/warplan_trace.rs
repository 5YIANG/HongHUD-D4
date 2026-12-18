//! Opt-in, bounded acceptance log. No images, build names, character names,
//! or clipboard text. Times refer to software observations and submissions.
use crate::{diagnostics_log::RollingLog, warplan::WarplanView};
use serde_json::json;
use std::time::Instant;

pub(crate) struct Trace {
    log: RollingLog,
    start: Instant,
    shown: bool,
}

impl Trace {
    pub fn open() -> Option<Self> {
        Some(Self {
            log: RollingLog::new(std::env::var_os("D4_WARPLAN_TRACE")?.into()),
            start: Instant::now(),
            shown: false,
        })
    }

    fn write(&mut self, entry: serde_json::Value) {
        let _ = self.log.write(&entry, || Ok(Some(2 * 1024 * 1024)));
    }

    pub fn hide(&mut self) {
        if self.shown {
            self.shown = false;
            self.write(json!({"event":"hide", "us":self.start.elapsed().as_micros()}));
        }
    }

    pub fn press(&mut self) {
        self.write(json!({"event":"press", "us":self.start.elapsed().as_micros()}));
    }

    pub fn submitted(
        &mut self,
        view: &WarplanView,
        variant: usize,
        capture: Option<(Instant, Instant)>,
        draw: Instant,
    ) {
        let at = Instant::now();
        self.shown = true;
        let nodes: Vec<_> = view
            .marks
            .iter()
            .map(|m| (m.id, m.x, m.y, m.current, m.target, m.locked))
            .collect();
        self.write(json!({
            "event":"present", "us":at.duration_since(self.start).as_micros(),
            "grab":capture.map(|(before,after)| after.duration_since(before).as_micros()),
            "untilDraw":capture.map(|(_,after)| draw.saturating_duration_since(after).as_micros()),
            "draw":at.duration_since(draw).as_micros(), "variant":variant+1,
            "branch":view.branch, "level":view.level, "available":view.available,
            "located":view.located, "planned":view.has_targets, "nodes":nodes,
        }));
    }
}
