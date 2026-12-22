use crate::background::{Background, SearchBackoff};
use crate::matcher::{MatchResult, RectI, SkillTreeMatcher};
use crate::telemetry;
use std::time::Instant;

type Stamp = [u8; 384];
type Lock = (SkillTreeMatcher, MatchResult, Vec<u8>);

pub struct SkillSearch {
    worker: Background<Option<Lock>>,
    backoff: SearchBackoff,
    stamp: Option<Stamp>,
    reanchor: bool,
    sent_reanchor: bool,
    waiting_class: bool,
}

impl SkillSearch {
    pub fn new() -> std::io::Result<Self> {
        Ok(Self {
            worker: Background::new("skill-search")?,
            backoff: SearchBackoff::default(),
            stamp: None,
            reanchor: false,
            sent_reanchor: false,
            waiting_class: false,
        })
    }

    pub fn reset(&mut self) {
        self.worker.invalidate();
        self.backoff.reset();
        self.stamp = None;
        self.waiting_class = false;
        self.reanchor = false;
    }

    pub fn observe(&mut self, pixels: &[u8], width: usize, clip: RectI) {
        let stamp = stamp(pixels, width, clip);
        if self.stamp.as_ref().is_some_and(|prior| {
            prior
                .iter()
                .zip(stamp)
                .filter(|(a, b)| a.abs_diff(*b) > 18)
                .count()
                >= 16
        }) {
            self.reset();
        }
        self.stamp.get_or_insert(stamp);
    }

    #[cfg(test)]
    pub fn pending(&self) -> bool {
        !self.worker.ready()
    }

    pub fn request_reanchor(&mut self) {
        self.reset();
        self.reanchor = true;
    }

    pub fn recovered_tracking(&mut self) {
        self.waiting_class = false;
        self.backoff.reset();
        if !self.sent_reanchor && !self.worker.ready() {
            self.worker.invalidate();
        }
    }

    pub fn poll(
        &mut self,
        matcher: &mut SkillTreeMatcher,
        now: Instant,
    ) -> Option<(MatchResult, Vec<u8>)> {
        match self.worker.poll()? {
            Some((solved, matched, pixels)) => {
                self.waiting_class = false;
                self.backoff.reset();
                matcher.take_lock(solved);
                Some((matched, pixels))
            }
            None => {
                if !self.sent_reanchor {
                    // A stationary tree without distinctive hubs cannot supply new
                    // class evidence. A new scene, drag, class or stamp resets this.
                    self.waiting_class = matcher.needs_class_evidence();
                    self.backoff.failed(now);
                }
                None
            }
        }
    }

    pub fn submit(
        &mut self,
        matcher: &SkillTreeMatcher,
        pixels: &[u8],
        width: usize,
        height: usize,
        cursor: (f32, f32),
        dragging: bool,
        unlocked: bool,
        now: Instant,
    ) {
        let reanchor = self.reanchor && matcher.has_reference();
        if !self.worker.ready()
            || (self.waiting_class && matcher.needs_class_evidence() && !reanchor)
            || (!reanchor && (!unlocked || dragging || !self.backoff.ready(now)))
        {
            return;
        }
        let start = telemetry::start();
        self.stamp = Some(stamp(pixels, width, matcher.view_clip(width, height)));
        let pixels = pixels.to_vec();
        telemetry::elapsed("skill_dispatch_copy", start);
        let mut matcher = matcher.search_copy();
        self.reanchor = false;
        self.sent_reanchor = reanchor;
        self.worker.submit(move |ticket| {
            let start = telemetry::start();
            let result = if reanchor {
                matcher.reanchor_after_drag(&pixels, width, height, cursor)
            } else {
                Some(
                    matcher.acquire_until_cancelled(&pixels, width, height, cursor, || {
                        ticket.cancelled()
                    }),
                )
            };
            let matched = result.filter(|m| m.locked && !ticket.cancelled());
            let stage = if ticket.cancelled() {
                "skill_search_cancelled"
            } else if reanchor {
                "skill_reanchor"
            } else if matched.is_some() {
                "skill_cold"
            } else if matcher.needs_class_evidence() {
                "skill_waiting_class"
            } else {
                "skill_failed_search"
            };
            telemetry::elapsed(stage, start);
            matched.map(|m| (matcher, m, pixels))
        });
    }
}

fn stamp(pixels: &[u8], width: usize, clip: RectI) -> Stamp {
    std::array::from_fn(|i| {
        let x = clip.x as usize + (i % 24 * 2 + 1) * clip.w as usize / 48;
        let y = clip.y as usize + (i / 24 * 2 + 1) * clip.h as usize / 32;
        pixels[(y * width + x) * 4 + 1]
    })
}
