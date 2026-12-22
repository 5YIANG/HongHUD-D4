use crate::affix_card::CardLocator;
use crate::build_data::{gear_effects::EffectKind, BuildData, GearAffixes};
use std::collections::{HashMap, VecDeque};
use crate::matcher::RectI;
use serde::{Deserialize, Serialize};
use std::path::Path;
use crate::native_ocr::OcrWorker;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

mod comparison;
mod repeat;
pub(crate) mod gems;
pub(crate) mod sockets;
mod traits;
pub(crate) mod prisms;
mod rune_item;
mod talisman_card;

const LOCATE_WHILE_TRACKING: Duration = Duration::from_millis(100);
const MAX_OPENING_WAIT: Duration = Duration::from_millis(85);
const MAX_ATTEMPTS: u8 = 2;

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AffixStyle {
    Edge,
    #[default]
    Wash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CardStatus {
    #[default]
    Absent,
    Reading,
    Unknown,
    NoTarget,
    NoMatch,
    // Core, weapon type, aspect and socket marks are independent of affix counts.
    MarkedOnly,
    Matched { hits: usize, total: usize, uncertain: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AffixIssue {
    OcrUnavailable,
    ReadFailed,
    Incomplete,
    NoTarget,

    NoTooltip,
}

impl AffixIssue {
    pub fn message(self) -> &'static str {
        match self {
            Self::OcrUnavailable => "装备词条不可用：PP-OCRv6 启动失败。请确认模型文件存在和 onnxruntime.dll 完整，再重启悬浮层。",
            Self::ReadFailed => "装备提示框读取失败，请移开鼠标后重新悬停。",
            Self::Incomplete => "装备词条读取不完整，请让提示框完整显示后重新悬停。",
            Self::NoTarget => "当前变体没有此部位的装备对照，请检查所选变体。",

            Self::NoTooltip => "未识别到装备提示框，请在背包或仓库里悬停装备并让提示框完整显示。",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AffixView {
    pub slot: String,
    pub title: String,
    pub rows: Vec<RectI>,
    // (affix row rect, prism item SNOs) for every affix we can recognize,
    // independent of whether it is a build target.
    pub prism_rows: Vec<(RectI, &'static [u32])>,
    pub stats: Vec<(usize, String, bool)>, // Row index, normalized name, core selection.
    rolls: Vec<comparison::Roll>,
    changes: Vec<comparison::Change>,
    traits: traits::Observed,
    pub(crate) effect_details: Vec<String>,
    pub(crate) rune_summary: Option<String>,
    pub(crate) talisman_summary: Option<String>,
    pub(crate) sockets: sockets::Hints,
    pub weapon_type: Option<WeaponTypeCheck>,
    power_line: Option<(u32, RectI)>,
    power_target: Option<u32>,
    pub missing: Vec<String>,
    pub unresolved: usize,
    pub total: usize,
    pub card: RectI,
    pub(crate) target_index: usize,
    pub choices: Vec<usize>,
    kind_rect: RectI,
    title_rect: RectI,
    legendary: bool,
    complete: bool,
    has_affix_body: bool,
    header: RectI,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponTypeCheck {
    pub actual: &'static str,
    pub expected: &'static str,
}

impl WeaponTypeCheck {
    pub fn matched(&self) -> bool {
        self.actual == self.expected
    }
}

fn paired_effects(focus: &[String], equipped: &[String], guide: Option<&[String]>) -> Vec<String> {
    // A guide row is replaced in place by its reading. Compare each
    // component independently so a seal never hides the main effect
    // and its activation condition stays next to the value.
    let Some(guide) = guide.filter(|g| g.len() == focus.len() && g.len() == equipped.len()) else {
        return focus.iter().map(|s| format!("焦点 · {s}"))
            .chain(equipped.iter().map(|s| format!("已装 · {s}"))).collect();
    };
    let mut lines = Vec::with_capacity(guide.len());
    for ((a, b), target) in focus.iter().zip(equipped).zip(guide) {
        if a == b {
            lines.push(if a == target { a.clone() } else { format!("焦点与已装 · {a}") });
        } else {
            if a != target { lines.push(format!("焦点 · {a}")); }
            if b != target { lines.push(format!("已装 · {b}")); }
        }
    }
    lines
}

impl AffixView {
    // Compare this card with this target. Never count power as an affix.
    pub fn item_power(&self) -> Option<(u32, u32)> {
        Some((self.power_line?.0, self.power_target?))
    }

    pub fn power_matches(&self) -> bool {
        self.item_power().is_some_and(|(actual, target)| actual == target)
    }

    pub fn power_marker(&self, scale: f32) -> Option<RectI> {
        let (_, line) = self.power_line?;
        let gap = (4.0 * scale).ceil() as i32;
        let w = (3.0 * scale).round() as i32;
        let x = line.x - gap - w;
        // A single recommendation stripe denotes exact agreement. Never
        // paint over digits, including in wash mode, or imply a minimum.
        (self.power_matches() && x >= 0 && line.h > 4).then_some(RectI {
            x, y: line.y + 2, w, h: line.h - 4,
        })
    }

    // Only compare evidence for the very same Alt target. The equipped
    // view can fall back to another slot when there is no such match.
    pub(crate) fn effect_group(&self, equipped: Option<&Self>, targets: &[GearAffixes]) -> Vec<String> {
        let Some(other) = equipped else { return self.effect_details.clone() };
        let guide = targets.get(self.target_index)
            .filter(|_| self.target_index == other.target_index)
            .and_then(|target| target.effects.as_deref())
            .map(|plan| plan.effects().guide_details());
        paired_effects(&self.effect_details, &other.effect_details, guide.as_deref())
    }

    pub fn missing_is_known(&self) -> bool {
        self.total > 0 && self.unresolved == 0 && self.complete && self.has_affix_body
    }

    fn status(&self) -> CardStatus {
        if self.rune_summary.is_some() || self.talisman_summary.is_some() {
            return if !self.rows.is_empty() { CardStatus::MarkedOnly }
                else if self.complete { CardStatus::NoMatch } else { CardStatus::Unknown };
        }
        let hits = self.total - self.unresolved - self.missing.len();
        if hits > 0 {
            CardStatus::Matched { hits, total: self.total, uncertain: !self.missing_is_known() }
        } else if !self.rows.is_empty() || !self.sockets.marks.is_empty()
            || (self.total == 0 && self.power_matches())
        {
            CardStatus::MarkedOnly
        } else if self.total == 0 {
            CardStatus::NoTarget
        } else if self.missing_is_known() {
            CardStatus::NoMatch
        } else {
            CardStatus::Unknown
        }
    }

    pub fn tooltip_header(&self) -> RectI {
        self.header
    }

    pub(crate) fn highlighted_rows(&self) -> impl Iterator<Item = RectI> + '_ {
        self.rows.iter().copied().chain(self.prism_rows.iter().map(|(row, _)| *row))
    }

    fn translate(&mut self, offset: (i32, i32)) {
        self.card = translated(self.card, offset);
        self.header = translated(self.header, offset);
        if let Some(line) = &mut self.traits.indestructible { *line = translated(*line, offset); }
        if let Some((_, line)) = &mut self.power_line {
            *line = translated(*line, offset);
        }
        for (row, _) in &mut self.sockets.marks {
            *row = translated(*row, offset);
        }
        for row in &mut self.rows {
            *row = translated(*row, offset);
        }
        for (row, _) in &mut self.prism_rows {
            *row = translated(*row, offset);
        }
    }
}

#[derive(Debug)]
struct Line {
    text: String,
    rect: RectI,
    number_x: Option<i32>,
}

enum ScanRequest {
    Prepare,
    Read(ScanJob, ScanTarget),
}

// Share the model and cancellation protocol, never the matching rules.
enum ScanTarget {
    Equipment(Option<Vec<OcrLine>>),
    Rune(Arc<rune_item::Plan>),
    Talisman(Arc<crate::talisman::Plan>),
}

struct ScanJob {
    core: Vec<String>,
    card: usize,
    generation: u64,
    crop: RectI,
    height: usize,
    pixels: Vec<u8>,
    targets: Vec<GearAffixes>,
    vocabulary: Arc<AffixVocabulary>,
    timing: Option<ScanDispatch>,
}

struct ScanDispatch {
    scan: u64,
    hover_started: Option<Instant>,
    queued_at: Instant,
    copy_ms: f64,
}

struct ScanReply {
    fresh: Option<(RectI, Vec<OcrLine>)>,
    card: usize,
    generation: u64,
    outcome: ScanOutcome,
    pixels: Vec<u8>,
    timing: Option<(Instant, serde_json::Value)>,
}

#[derive(Serialize)]
pub(crate) struct AffixFrameTiming {
    pub started_ms: f64,
    pub scan_work_ms: f64,
    pub locate_ms: Option<f64>,
    pub located: Option<[i32; 4]>,
    pub equipped: Option<[i32; 4]>,
    pub candidate_since_ms: Option<f64>,
    pub stable: Option<bool>,
    pub ready: Option<&'static str>,
}

struct ScanResult {
    stamp: TextStamp,
    views: Vec<AffixView>,
    issue: Option<AffixIssue>,
}

type ScanOutcome = Result<Option<ScanResult>, AffixIssue>;

#[derive(Default)]
struct BagHover {
    repeats: repeat::History,
    previewed: bool,
    cell: Option<(i32, i32)>,
    resume: Option<Instant>,
    previous: Option<((i32, i32), CachedCard)>,
}

impl BagHover {
    fn moved(&mut self, cell: Option<(i32, i32)>, now: Instant) -> bool {
        let switched = self.cell.is_some() && self.cell != cell;
        self.cell = cell;
        if switched {
            self.previewed = false;
            // WGC can still show the previous rail for two 30 ms samples.
            self.resume = Some(now + Duration::from_millis(70));
        }
        switched
    }

    fn accepts_frame(&mut self, frame: &[u8], size: (usize, usize), now: Instant) -> bool {
        let Some(resume) = self.resume else { return true };
        if let Some((origin, card)) = &self.previous {
            // A stalled capture can repeat fully lit text well past the rail
            // delay. Watch even the skipped frames for disappearance. Once
            // the old rim is gone allow identical items at identical positions.
            if self.cell != Some(*origin)
                && (now < resume + Duration::from_millis(430)
                    || rune_item::highlighted(frame, size, *origin))
                && card.stamp.matches(frame, size, card.offset)
            {
                return false;
            }
            self.previous = None;
        }
        now >= resume
    }
}

pub struct AffixScanner {
    core: Vec<String>,
    request: SyncSender<ScanRequest>,
    prepare_sent: bool,
    response: Receiver<ScanReply>,
    wake: Receiver<()>,
    unavailable: Arc<OnceLock<AffixIssue>>,
    in_flight: Option<(usize, u64)>,
    queued_equipped: Option<u64>,
    generations: Arc<[AtomicU64; 2]>,
    crop_buffer: Vec<u8>,
    vocabulary: Arc<AffixVocabulary>,
    locator: CardLocator,
    pub(crate) body_edges: Option<crate::affix_card::BodyEdges>,
    runes: Option<Arc<rune_item::Plan>>,
    focus: rune_item::Focus,
    inventory_y: Option<i32>,
    bag_hover: BagHover,
    next_locate: Instant,
    cards: [CardTrack; 2],
    scans_started: u64,
    trace: bool,
    scan_traces: VecDeque<serde_json::Value>,
    frame_timing: Option<AffixFrameTiming>,
}

/// One immutable selection of the two tracks for the current tick. The borrow
/// prevents any consumer from changing selection midway through publication.
#[derive(Clone, Copy, Default)]
pub(crate) struct CardReadings<'a> {
    pub views: [Option<&'a AffixView>; 2],
    pub status: [CardStatus; 2],
}

impl AffixScanner {
    pub fn new(data_dir: &Path, trace: bool) -> Self {
        // One model owner. A focus scan can wait behind Prepare. Only the
        // stable comparison may queue behind it, on a later fresh frame.
        let (request, jobs) = mpsc::sync_channel::<ScanRequest>(2);
        let (results, response) = mpsc::channel();
        let (signal, wake) = mpsc::sync_channel(1);
        let unavailable = Arc::new(OnceLock::new());
        let worker_unavailable = Arc::clone(&unavailable);
        let generations = Arc::new([AtomicU64::new(0), AtomicU64::new(0)]);
        let current = Arc::clone(&generations);
        let assets = data_dir.join("assets/ocr");
        thread::spawn(move || {
            crate::background::lower_priority();
            let mut engine = None;
            let mut prewarm_ms = None;
            for request in jobs {
                let started = match &request {
                    ScanRequest::Prepare => trace.then(Instant::now),
                    ScanRequest::Read(job, _) => job.timing.as_ref().map(|_| Instant::now()),
                };
                let worker = match &mut engine {
                    Some(worker) => worker,
                    None => match OcrWorker::start(&assets) {
                        Ok(worker) => engine.insert(worker),
                        Err(_) => {
                            let _ = worker_unavailable.set(AffixIssue::OcrUnavailable);
                            break;
                        }
                    },
                };
                let ScanRequest::Read(job, mut target) = request else {
                    prewarm_ms = started.map(|at| at.elapsed().as_secs_f64() * 1000.0);
                    continue;
                };
                let opened = started.map(|_| Instant::now());

                let mut worker_timing = None;
                let mut fresh = None;
                let reuse = match &mut target {
                    ScanTarget::Equipment(lines) => lines.take(),
                    _ => None,
                };
                let reused = reuse.is_some();
                let mut read_complete = None;
                // Skip either queued card on a page change or a different
                // item. This is only a work-saving hint: the consumer still
                // validates both the generation and the actual pixels.
                let cancelled = || job.generation != current[job.card].load(Ordering::Relaxed);
                let result = if cancelled() {
                    Ok(Ok(None))
                } else {
                    let _ocr = crate::telemetry::span("equipment_ocr");
                    let read = if let Some(lines) = reuse {
                        Ok(Some(OcrResponse { lines, timing: None }))
                    } else {
                        worker.read_cancellable(
                            job.crop, job.height, &job.pixels, matches!(target, ScanTarget::Equipment(_)),
                            job.timing.is_some(), &cancelled,
                        )
                    };
                    read.map(|mut response| {
                        read_complete = opened.map(|_| Instant::now());
                        if cancelled() { return Ok(None); }
                        let _match = crate::telemetry::span("ocr_affix_match");
                        if let Some(response) = response.as_mut() {
                            worker_timing = response.timing.take();
                        }
                        match &target {
                            ScanTarget::Equipment(_) => {
                                if !reused && job.card == 0 && job.height == 1440 {
                                    fresh = response.as_ref().map(|r| (job.crop, r.lines.clone()));
                                }
                                finish_scan(&job, response)
                            }
                            ScanTarget::Rune(plan) => scan_lines(&job, response)
                                .and_then(|lines| rune_item::finish(&job, &lines, plan)),
                            ScanTarget::Talisman(plan) => scan_lines(&job, response)
                                .and_then(|lines| talisman_card::finish(&job, &lines, plan)),
                        }
                    })
                };
                let outcome = match result {
                    Ok(outcome) => outcome,
                    Err(_) => {
                        // Retry model initialization on the next scan.
                        engine = None;
                        Err(AffixIssue::ReadFailed)
                    }
                };
                let finished = opened.map(|_| Instant::now());
                let timing = job.timing.as_ref().zip(started).zip(opened).zip(finished)
                    .map(|(((dispatch, started), opened), finished)| {
                        let elapsed = |span: Duration| span.as_secs_f64() * 1000.0;
                        let trace = serde_json::json!({
                            "event":"scan_done", "scan":dispatch.scan, "card":job.card,
                            "ready_ms":dispatch.hover_started.map(|start| elapsed(finished - start)),
                            "copy_ms":dispatch.copy_ms, "queue_ms":elapsed(started - dispatch.queued_at),
                            "startup_ms":elapsed(opened - started), "prewarm_ms":prewarm_ms.take(),
                            "read_and_match_ms":elapsed(finished - opened),
                            "ocr_ms":read_complete.map(|at| elapsed(at - opened)),
                            "match_ms":read_complete.map(|at| elapsed(finished - at)),
                            "issue":match &outcome {
                                Ok(Some(result)) => result.issue.map(|issue| format!("{issue:?}")),
                                Err(issue) => Some(format!("{issue:?}")),
                                Ok(None) => None,
                            },
                            "ocr":worker_timing, "reused":reused,
                            "result":match &outcome {
                                Ok(Some(result)) if !result.views.is_empty() => "view",
                                Ok(Some(_)) => "header_only",
                                Ok(None) if cancelled() => "cancelled",
                                Ok(None) => "no_tooltip",
                                Err(_) => "error",
                            },
                            "rows":match &outcome {
                                Ok(Some(result)) => result.views.first().map(|view| {
                                    view.rows.iter().map(|r| [r.x, r.y]).collect::<Vec<_>>()
                                }),
                                _ => None,
                            },
                            "crop":[job.crop.x, job.crop.y, job.crop.w, job.crop.h],
                        });
                        (finished, trace)
                    });
                if results
                    .send(ScanReply {
                        fresh,
                        card: job.card,
                        generation: job.generation,
                        outcome,
                        pixels: job.pixels,
                        timing,
                    })
                    .is_err()
                {
                    break;
                }
                let _ = signal.try_send(());
            }
        });
        Self {
            request,
            prepare_sent: false,
            core: Vec::new(),
            response,
            wake,
            unavailable,
            in_flight: None,
            queued_equipped: None,
            generations,
            crop_buffer: Vec::new(),
            vocabulary: Arc::default(),
            locator: CardLocator::default(),
            body_edges: None,
            runes: None,
            focus: rune_item::Focus::Equipment,
            inventory_y: None,
            bag_hover: BagHover::default(),
            next_locate: Instant::now(),
            cards: Default::default(),
            scans_started: 0,
            trace,
            scan_traces: VecDeque::new(),
            frame_timing: None,
        }
    }

    /// The desktop may publish the same selection under a new transport revision.
    /// Keep the vocabulary, socket targets, hover history and pending reads together.
    pub(crate) fn apply_selection(
        &mut self, build: &BuildData, variant: usize, core: Vec<String>, context_changed: bool,
    ) -> bool {
        if !context_changed && self.core == core {
            return false;
        }
        self.set_build(build, core);
        self.select_sockets(build, variant);
        true
    }

    pub fn set_build(&mut self, build: &BuildData, core: Vec<String>) {
        // Core terms affect OCR matching on both sides, even within the same
        // build and variant. Style-only updates must leave the cards intact.
        if self.core != core { self.clear(); }
        self.bag_hover.repeats = repeat::History::default();
        self.vocabulary = Arc::new(AffixVocabulary::new(
            build.affix_vocabulary.iter()
                .chain(build.variants.iter().flat_map(|variant| &variant.gear_affixes).flat_map(|gear| &gear.labels))
                .chain(&core)
                .map(String::as_str),
        ));
        self.core = core;
    }

    pub fn issue(&self) -> Option<AffixIssue> {
        self.unavailable.get().copied().or(self.cards[0].issue)
    }

    pub fn views(&self) -> [Option<&AffixView>; 2] {
        let hovered = self.cards[0].active();
        let equipped = &self.cards[1];
        let same_slot = hovered.and_then(|h| equipped.views.iter().find(|v| v.target_index == h.target_index));
        [hovered, same_slot.or_else(|| equipped.active())]
    }

    /// Focused card and equipped comparison, using the same Alt selection as the marks.
    #[cfg(test)]
    pub fn card_status(&self) -> [CardStatus; 2] {
        self.readings().status
    }

    pub(crate) fn readings(&self) -> CardReadings<'_> {
        let views = self.views();
        let status = std::array::from_fn(|i| {
            let track = &self.cards[i];
            if track.missed_frames != 0 {
                CardStatus::Absent
            } else if let Some(view) = views[i] {
                view.status()
            } else if let Some(opening) = &track.opening {
                // The final reply can be rejected on stamp mismatch without an issue.
                if opening.attempts < MAX_ATTEMPTS || self.in_flight == Some((i, track.generation)) {
                    CardStatus::Reading
                } else {
                    CardStatus::Unknown
                }
            } else if track.cached.is_none() {
                CardStatus::Absent
            } else if track.issue == Some(AffixIssue::NoTarget) {
                CardStatus::NoTarget
            } else {
                CardStatus::Unknown
            }
        });
        CardReadings { views, status }
    }

    pub fn card_bounds(&self) -> [Option<RectI>; 2] {
        self.cards.each_ref().map(|track| {
            if track.missed_frames != 0 { return None; }
            track.cached.as_ref().map(|card| card.bounds)
                .or_else(|| track.opening.as_ref().map(|card| card.bounds))
        })
    }

    pub fn cycle_comparison(&mut self) -> bool {
        let index = usize::from(self.cards[0].active().is_none());
        let track = &mut self.cards[index];
        if track.views.len() < 2 { return false; }
        track.selected = (track.selected + 1) % track.views.len();
        true
    }

    pub fn clear(&mut self) -> bool {
        self.bag_hover = BagHover::default();
        self.clear_cards().0
    }

    fn clear_cards(&mut self) -> (bool, Option<CachedCard>) {
        self.body_edges = None;
        let [hovered, equipped] = &mut self.cards;
        let (changed, cached) = hovered.clear_with_cache();
        let changed = changed | equipped.clear();
        if self.in_flight.is_some() {
            self.publish_generations();
        }
        (changed, cached)
    }

    fn publish_generations(&self) {
        for (live, track) in self.generations.iter().zip(&self.cards) {
            live.store(track.generation, Ordering::Relaxed);
        }
    }

    pub fn take_scan_trace(&mut self) -> Option<serde_json::Value> {
        self.scan_traces.pop_front()
    }

    pub(crate) fn take_frame_timing(&mut self) -> Option<AffixFrameTiming> {
        self.frame_timing.take()
    }

    pub fn scans_started(&self) -> u64 {
        self.scans_started
    }

    pub fn comparison_waiting_for_frame(&self) -> bool {
        self.in_flight == Some((0, self.cards[0].generation))
            && self.queued_equipped.is_none()
            && self.cards[1].missed_frames == 0
            && self.cards[1].opening.as_ref().is_some_and(|card| card.attempts == 0)
    }

    pub fn wait_for_reply(&self, timeout: Duration) {
        // Only wake the loop. The next tick still validates the cursor,
        // scene, generation and frame before consuming either response.
        if self.in_flight.is_none() {
            thread::sleep(timeout);
        } else {
            let _ = self.wake.recv_timeout(timeout);
        }
    }

    /// A newly located hovered card and whether it can already be submitted.
    pub fn hovered_card_ocr_ready(&self, hover: Instant) -> Option<bool> {
        let hovered = &self.cards[0];
        hovered.opening.as_ref()
            .filter(|opening| hovered.missed_frames == 0 && opening.first_seen >= hover)
            // A rejected preview can still occupy the worker. Keep the
            // bounded confirmation cadence until its replacement can run.
            .map(|opening| !opening.preview && (opening.attempts != 0
                || (self.in_flight.is_none() && opening.can_scan(Instant::now()))))
    }

    pub fn equipment_hover_empty(&self) -> bool {
        self.focus == rune_item::Focus::Equipment
            && self.in_flight.is_none() && self.queued_equipped.is_none()
            && self.cards.iter().all(|track| track.opening.is_none() && track.cached.is_none())
    }

    pub fn capture_activity(&self, now: Instant) -> bool {
        self.cards.iter().any(|track| {
            track.missed_frames == 1 || track.opening.as_ref().is_some_and(|card| {
                card.attempts == 0 && now.saturating_duration_since(card.first_seen) < MAX_OPENING_WAIT
            })
        })
    }

    pub fn update(
        &mut self,
        frame: &[u8],
        size: (usize, usize),
        targets: &[GearAffixes],
        equipment_tab: bool,
        cursor_x: i32,
        new_frame: bool,
        trace_hover: Option<Instant>,
    ) -> bool {
        self.update_cards(frame, size, targets, equipment_tab, cursor_x, new_frame, trace_hover, None)
    }

    pub(crate) fn update_talisman(
        &mut self,
        frame: &[u8],
        size: (usize, usize),
        plan: &Arc<crate::talisman::Plan>,
        cursor_x: i32,
        new_frame: bool,
        trace_hover: Option<Instant>,
    ) -> bool {
        // The scene router has already confirmed the wheel. Do not start
        // the OCR worker for a wheel with no visible item tooltip.
        self.update_cards(frame, size, &[], false, cursor_x, new_frame, trace_hover, Some(plan))
    }

    /// Release completed work even if the current page has no OCR tasks. No
    /// pixels or results are authorized here, including on an A -> B -> A switch.
    pub(crate) fn retire_cancelled(&mut self) {
        if self.in_flight.is_some() {
            self.collect_replies(None, Instant::now(), false);
        }
    }

    fn collect_replies(&mut self, source: Option<(&[u8], (usize,usize))>, now: Instant, equipment_tab: bool) -> bool {
        let mut changed = false;
        // Both replies can already be waiting after a frame or a cancellation.
        // Retire them before dispatch so a stale pair cannot cost a fresh frame.
        while self.in_flight.is_some() {
            match self.response.try_recv() {
                Ok(ScanReply { card, generation, outcome, pixels, timing, fresh }) => {
                    self.in_flight = self.queued_equipped.take().map(|generation| (1, generation));
                    self.crop_buffer = pixels;
                    let track = &mut self.cards[card];
                    let current = source.is_some() && generation == track.generation;
                    let applied = current && source.is_some_and(|(frame,size)| track.apply_scan(outcome, frame, size, now));
                    if applied && card == 0 && equipment_tab
                        && self.focus == rune_item::Focus::Equipment && source.is_some_and(|(_,size)| size == (2560, 1440))
                    {
                        if let (Some(cell), Some((crop, lines))) = (self.bag_hover.cell, fresh) {
                            self.bag_hover.repeats.remember(cell, crop, lines, &self.crop_buffer, track);
                        }
                    }
                    changed |= applied;
                    if let Some((finished, mut trace)) = timing {
                        trace["result_delivery_ms"] =
                            serde_json::json!(finished.elapsed().as_secs_f64() * 1000.0);
                        trace["current_generation"] = serde_json::json!(current);
                        trace["changed"] = serde_json::json!(applied);
                        self.scan_traces.push_back(trace);
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.in_flight = None;
                    self.queued_equipped = None;
                    let _ = self.unavailable.set(AffixIssue::OcrUnavailable);
                    return self.clear() || changed;
                }
            }
        }
        changed
    }

    fn update_cards(
        &mut self,
        frame: &[u8],
        size: (usize, usize),
        targets: &[GearAffixes],
        equipment_tab: bool,
        cursor_x: i32,
        new_frame: bool,
        trace_hover: Option<Instant>,
        wheel: Option<&Arc<crate::talisman::Plan>>,
    ) -> bool {
        if (targets.is_empty() && wheel.is_none()) || self.unavailable.get().is_some() {
            return self.clear();
        }
        // The scene router only enters this path on confirmed equipment
        // pages. A warm session has no card identity: keep it across clear.
        if new_frame && equipment_tab && !self.prepare_sent {
            match self.request.try_send(ScanRequest::Prepare) {
                Ok(()) => self.prepare_sent = true,
                Err(mpsc::TrySendError::Full(_)) => {}
                Err(mpsc::TrySendError::Disconnected(_)) => {
                    let _ = self.unavailable.set(AffixIssue::OcrUnavailable);
                    return self.clear();
                }
            }
        }
        let now = Instant::now();
        let mut changed = false;
        let mut new_frame = new_frame;
        if equipment_tab && wheel.is_none() && self.inventory_y.is_some() {
            let cell = rune_item::bag_cells(size, cursor_x, self.inventory_y).next();
            let origin = self.bag_hover.cell;
            if self.bag_hover.moved(cell, now) {
                let (cleared, cached) = self.clear_cards();
                changed |= cleared;
                if self.focus == rune_item::Focus::Equipment {
                    if let (Some(origin), Some(card)) = (origin, cached) {
                        self.bag_hover.previous = Some((origin, card));
                    }
                }
            }
            // Drain cancelled replies normally, even while ignoring the old pixels.
            new_frame = new_frame && self.bag_hover.accepts_frame(frame, size, now);
        }
        self.frame_timing = trace_hover.filter(|_| new_frame).map(|hover| AffixFrameTiming {
            started_ms: now.saturating_duration_since(hover).as_secs_f64() * 1000.0,
            scan_work_ms: 0.0,
            locate_ms: None,
            located: None,
            equipped: None,
            candidate_since_ms: None,
            stable: None,
            ready: None,
        });
        if !new_frame && self.focus.left_cell(cursor_x, self.inventory_y, size.1) {
            changed |= self.clear();
            self.focus = rune_item::Focus::Empty;
        }
        if new_frame {
            let focus = if wheel.is_some() {
                // Wheel cards have full paired rails even at the bag grid.
                rune_item::Focus::Equipment
            } else {
                rune_item::Focus::detect(frame, size, cursor_x, self.inventory_y)
            };
            if focus != self.focus {
                changed |= self.clear();
                self.focus = focus;
            }
            if matches!(focus, rune_item::Focus::Equipment | rune_item::Focus::Worn { .. })
                || (self.runes.is_some() && matches!(focus, rune_item::Focus::Cell { .. }))
            {
                changed |= self.observe_frame(frame, size, equipment_tab, cursor_x, now, wheel.is_some());
            }
        }
        if new_frame && (self.in_flight.is_some() || self.cards.iter().any(|t| t.opening.is_some())) {
            self.publish_generations();
        }
        if let Some(timing) = &mut self.frame_timing {
            timing.scan_work_ms = now.elapsed().as_secs_f64() * 1000.0;
            if let (Some(opening), Some(hover)) = (&self.cards[0].opening, trace_hover) {
                timing.candidate_since_ms =
                    Some(opening.first_seen.saturating_duration_since(hover).as_secs_f64() * 1000.0);
                timing.stable = Some(opening.stable);
            }
        }
        changed |= self.collect_replies(Some((frame,size)), now, equipment_tab && wheel.is_none());
        if self.unavailable.get().is_some() { return changed; }
        if !new_frame || self.queued_equipped.is_some() {
            return changed;
        }
        // Only a fresh, fully lit bag card may overlap the confirmation
        // interval with OCR. Never extend this to retries or comparisons.
        let preview = equipment_tab && wheel.is_none() && self.focus == rune_item::Focus::Equipment
            && self.bag_hover.cell.is_some() && !self.bag_hover.previewed
            && self.bag_hover.resume.is_some_and(|t| now >= t && now - t < Duration::from_millis(250))
            && self.cards[0].opening.as_ref().is_some_and(|c| {
                c.attempts == 0 && c.sample.white == 4 && !c.dispatchable(now, true)
            });
        // While the focus owns the worker we may stage exactly one confirmed
        // comparison so OCR can start as soon as the focus finishes.
        let comparison_only = match self.in_flight {
            None => false,
            Some((0, generation)) if generation == self.cards[0].generation
                && self.cards[0].missed_frames == 0
                && self.cards[1].opening.as_ref().is_some_and(|card| card.stable && card.attempts == 0)
                => true,
            _ => return changed,
        };
        let Some((card_index, generation, card)) = self.cards.iter_mut().enumerate()
            .filter(|(i, track)| track.missed_frames == 0 && (!comparison_only || *i == 1))
            .filter_map(|(index, track)| {
                let card = track.opening.as_mut().filter(|card| {
                    (index == 0 && preview)
                        || card.dispatchable(now, index == 0 && self.focus == rune_item::Focus::Equipment)
                })?;
                Some((index, track.generation, card))
            })
            .min_by_key(|(_, _, card)| card.attempts)
        else {
            return changed;
        };
        let crop = self.focus.crop(card.bounds, size.1);
        let mut target = if let Some(plan) = wheel {
            ScanTarget::Talisman(Arc::clone(plan))
        } else if matches!(self.focus, rune_item::Focus::Cell { .. }) {
            let Some(plan) = &self.runes else { return changed };
            ScanTarget::Rune(Arc::clone(plan))
        } else {
            ScanTarget::Equipment(None)
        };
        let copy_started = self.trace.then(Instant::now);
        let (width, height) = size;
        let mut pixels = std::mem::take(&mut self.crop_buffer);
        pixels.clear();
        pixels.reserve((crop.w * crop.h * 4) as usize);
        for y in crop.y as usize..(crop.y + crop.h) as usize {
            let start = (y * width + crop.x as usize) * 4;
            pixels.extend_from_slice(&frame[start..start + crop.w as usize * 4]);
        }
        if let ScanTarget::Equipment(lines) = &mut target {
            if equipment_tab && card_index == 0 && size == (2560, 1440)
                && card.attempts == 0 && card.sample.white == 4
            {
                if let Some(cell) = self.bag_hover.cell {
                    if let Some(previous) = self.bag_hover.repeats.lookup(cell, crop, &pixels) {
                        // A cache reply would beat preview validation. Recheck the
                        // entire image on the next confirmed frame before sending.
                        if preview {
                            self.crop_buffer = pixels;
                            return changed;
                        }
                        *lines = Some(previous);
                    }
                }
            }
        }
        match self.request.try_send(ScanRequest::Read(ScanJob {
            card: card_index,
            generation,
            crop,
            height,
            pixels,
            core: if matches!(target, ScanTarget::Equipment(_)) { self.core.clone() } else { Vec::new() },
            targets: if matches!(target, ScanTarget::Equipment(_)) { targets.to_vec() } else { Vec::new() },
            vocabulary: self.vocabulary.clone(),
            timing: copy_started.map(|started| ScanDispatch {
                scan: self.scans_started + 1,
                hover_started: trace_hover,
                queued_at: Instant::now(),
                copy_ms: started.elapsed().as_secs_f64() * 1000.0,
            }),
        }, target)) {
            Ok(()) => {
                if comparison_only {
                    self.queued_equipped = Some(generation);
                } else {
                    self.in_flight = Some((card_index, generation));
                }
                self.scans_started += 1;
                if preview && card_index == 0 {
                    self.bag_hover.previewed = true;
                    card.preview = true;
                }
                card.attempts += 1;
                card.submitted = Some(card.sample.clone());
                if let Some(timing) = &mut self.frame_timing {
                    timing.ready = Some(if card.preview {
                        "preview"
                    } else if card.stable {
                        "stable"
                    } else if card.faded {
                        "fade"
                    } else {
                        "deadline"
                    });
                }
            }
            Err(mpsc::TrySendError::Full(ScanRequest::Read(job, _))) => self.crop_buffer = job.pixels,
            Err(mpsc::TrySendError::Full(ScanRequest::Prepare)) => unreachable!(),
            Err(mpsc::TrySendError::Disconnected(_)) => {
                let _ = self.unavailable.set(AffixIssue::OcrUnavailable);
                changed |= self.clear();
            }
        }
        changed
    }

    // A single rail pair normally means a new focus. During the first
    // dual read it can instead be the same comparison card, before either
    // OCR stamp exists. Require fresh text on both sides to keep its role.
    fn pending_comparison(&mut self, frame: &[u8], size: (usize, usize), only: RectI) -> bool {
        let [focus, worn] = &mut self.cards;
        if self.in_flight != Some((0, focus.generation))
            || focus.missed_frames != 0 || worn.missed_frames != 0
        {
            return false;
        }
        let (Some(a), Some(b)) = (&mut focus.opening, &worn.opening) else { return false };
        if !a.stable || a.attempts != 1 || a.submitted.is_none()
            || nearby(a.bounds, only, size.1) || !nearby(b.bounds, only, size.1)
            || !b.text_at(frame, size, only) || !a.text_at(frame, size, a.bounds)
        {
            return false;
        }
        // Still count a rail miss. A second miss cancels the job as usual.
        // The reply must independently prove the title and body, unshifted.
        a.worn_only_frame = true;
        true
    }

    fn observe_frame(
        &mut self,
        frame: &[u8],
        size: (usize, usize),
        equipment_tab: bool,
        cursor_x: i32,
        now: Instant,
        wheel: bool,
    ) -> bool {
        let locate_due = now >= self.next_locate;
        let tracking = self.cards.iter().any(|track| track.cached.is_some());
        // The capture loop already skips duplicate frames. A replacement can
        // arrive right after delivery, before the next scheduled rail search.
        // Compare the cached text on every fresh frame before reusing it.
        let verified = self.cards.each_ref().map(|track| track.cached.as_ref().is_some_and(|card| {
            card.stamp.matches(frame, size, card.offset)
        }));
        if tracking && !locate_due && self.cards.iter().zip(verified).all(|(track, verified)| {
            track.opening.is_none() && (track.cached.is_none() || verified)
        }) {
            for (track, verified) in self.cards.iter_mut().zip(verified) {
                if verified {
                    track.missed_frames = 0;
                }
            }
            return false;
        }
        if !tracking && self.cards.iter().all(|track| track.opening.is_none())
            && !equipment_tab && !locate_due
        {
            return false;
        }

        let locate_start = self.frame_timing.as_ref().map(|_| Instant::now());
        let mut bounds = if let Some(card) = self.focus.magic_card(frame, size) {
            [Some(card), None]
        } else {
            let found = if wheel {
                self.locator.find_talisman(frame, size, cursor_x)
            } else if equipment_tab && self.focus == rune_item::Focus::Equipment
                && self.bag_hover.cell.is_some()
            {
                self.locator.find_inventory(frame, size, cursor_x)
            } else {
                self.locator.find::<false>(frame, size, cursor_x)
            };
            match self.focus {
                rune_item::Focus::Equipment => found.map_or([None, None], |cards| [Some(cards.hovered), cards.equipped]),
                _ => [found.and_then(|cards| self.focus.bounds(cards.hovered, size.1)), None],
            }
        };
        if let [Some(only), None] = bounds {
            let same_worn = verified[1] && self.cards[1].cached.as_ref().is_some_and(|card| {
                card.stamp.inside(only, card.offset)
            });
            // During fade-in the comparison can be the only complete rail.
            // Never start a focus read a whole card away from a bag slot.
            let remote_comparison = equipment_tab && !wheel && self.focus == rune_item::Focus::Equipment
                && self.bag_hover.cell.is_some_and(|cell| {
                    cursor_x - (only.x + only.w) > size.1 as i32 / 4
                        && (self.locator.lone_equipped_banner() || rune_item::highlighted(frame, size, cell))
                });
            if same_worn || (equipment_tab && self.focus == rune_item::Focus::Equipment
                && self.pending_comparison(frame, size, only))
            {
                // A weak hovered border can leave the equipped card as the
                // only detection. Keep that card in its existing track.
                bounds = [None, Some(only)];
            } else if remote_comparison {
                bounds = [None, None];
            }
        }
        if let (Some(timing), Some(started)) = (&mut self.frame_timing, locate_start) {
            timing.locate_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
            [timing.located, timing.equipped] = bounds.map(|rect| rect.map(|r| [r.x, r.y, r.w, r.h]));
        }
        let previous = self.card_bounds();
        let mut changed = false;
        for ((track, bounds), verified) in self.cards.iter_mut().zip(bounds).zip(verified) {
            changed |= track.observe(frame, size, bounds, verified, now);
        }
        // Use the same tracked rectangles for clearance and rail sampling.
        // A flickering border must not move a tooltip with stationary text.
        let tracked = self.card_bounds();
        let mut edges = crate::affix_card::body_edges(frame, size, tracked);
        if previous == tracked && verified[0] {
            if let (Some(old), Some(new)) = (self.body_edges, edges.as_mut()) {
                if old.left == new.left && old.right == new.right
                    && (old.left_top - new.left_top).abs() <= 2
                    && (old.right_top - new.right_top).abs() <= 2
                {
                    *new = old;
                }
            }
        }
        self.body_edges = edges;
        self.next_locate = now + if self.cards.iter().all(|track| {
            track.opening.is_none() && (track.cached.is_none() || track.missed_frames == 0)
        }) && self.cards.iter().any(|track| track.cached.is_some()) {
            LOCATE_WHILE_TRACKING
        } else {
            Duration::from_millis(34)
        };
        changed
    }
}

#[derive(Default)]
struct CardTrack {
    generation: u64,
    missed_frames: u8,
    opening: Option<OpeningCard>,
    cached: Option<CachedCard>,
    issue: Option<AffixIssue>,
    views: Vec<AffixView>,
    selected: usize,
}

// Two edges of a metal rail can alternate as the scene behind it changes.
// Only suppress horizontal jitter while the same text still occupies the
// same pixels. Preserve vertical changes for scrolling and partial cards.
fn steady_rails(old: RectI, mut next: RectI, stationary: bool, height: usize) -> RectI {
    let tolerance = (height as i32 / 40).max(2);
    if stationary && (old.x - next.x).abs() <= tolerance
        && (old.x + old.w - next.x - next.w).abs() <= tolerance
    {
        next.x = old.x;
        next.w = old.w;
    }
    next
}

impl CardTrack {
    fn active(&self) -> Option<&AffixView> { self.views.get(self.selected) }

    fn discard_views(&mut self) -> bool {
        self.selected = 0;
        let changed = !self.views.is_empty();
        self.views.clear();
        changed
    }
    fn clear(&mut self) -> bool {
        self.clear_with_cache().0
    }

    fn clear_with_cache(&mut self) -> (bool, Option<CachedCard>) {
        let cached = self.cached.take();
        if self.opening.take().is_some() || cached.is_some() {
            self.generation = self.generation.wrapping_add(1);
        }
        self.missed_frames = 0;
        let had_issue = self.issue.take().is_some();
        (self.discard_views() || had_issue, cached)
    }

    fn observe(
        &mut self,
        frame: &[u8],
        size: (usize, usize),
        bounds: Option<RectI>,
        text_at_last_position: bool,
        now: Instant,
    ) -> bool {
        let Some(bounds) = bounds else {
            if text_at_last_position {
                self.missed_frames = 0;
                return false;
            }
            if self.opening.is_none() && self.cached.is_none() {
                return false;
            }
            self.missed_frames = self.missed_frames.saturating_add(1);
            // A rail miss alone is harmless (verified above). When neither
            // the card nor its text survived, do not publish even one more tick.
            if self.cached.is_some() || self.missed_frames >= 2 {
                return self.clear();
            }
            return self.issue.take().is_some();
        };
        self.missed_frames = 0;

        if let Some(cached) = &mut self.cached {
            let offset = if text_at_last_position && cached.stamp.inside(bounds, cached.offset) {
                Some(cached.offset)
            } else {
                cached.stamp.align(frame, size, bounds, cached.offset)
            };
            if let Some(offset) = offset {
                self.opening = None;
                if cached.complete || bounds.y + bounds.h <= cached.bounds.y + cached.bounds.h + 40 {
                    cached.bounds = steady_rails(cached.bounds, bounds,
                        offset == cached.offset, size.1);
                } else {
                    return self.clear();
                }
                let moved = (offset.0 - cached.offset.0, offset.1 - cached.offset.1);
                cached.offset = offset;
                if moved != (0, 0) {
                    for view in &mut self.views { view.translate(moved); }
                    return !self.views.is_empty();
                }
                return false;
            }
        }

        if let Some(opening) = self.opening.as_mut() {
            let previous = opening.bounds;
            if opening.observe(frame, size, bounds, now) {
                if opening.preview {
                    if previous != bounds || !opening.stable || opening.sample.white < 4
                        || !opening.submitted.as_ref().is_some_and(|s| opening.sample.similar(s, 3))
                    {
                        self.generation = self.generation.wrapping_add(1);
                        opening.discard_preview();
                    } else {
                        opening.preview = false;
                    }
                }
                return false;
            }
        }
        self.generation = self.generation.wrapping_add(1);
        self.opening = Some(OpeningCard::new(frame, size, bounds, now));
        self.cached = None;
        self.issue.take().is_some() | self.discard_views()
    }

    fn apply_scan(
        &mut self,
        outcome: ScanOutcome,
        frame: &[u8],
        size: (usize, usize),
        now: Instant,
    ) -> bool {
        let Some(opening) = &mut self.opening else {
            return false;
        };
        // A response may beat the next successful capture. Do not publish
        // unconfirmed pixels or charge the regular retry budget.
        if opening.preview {
            opening.discard_preview();
            return false;
        }
        opening.retry_at = now + Duration::from_millis(24);
        if self.missed_frames > 0 && (self.missed_frames != 1 || !opening.worn_only_frame
            || !matches!(outcome, Ok(Some(_))))
        {
            return false;
        }
        // Failure replies carry no row stamp to align. Do not let them
        // describe a different card while its new text is settling.
        if !matches!(outcome, Ok(Some(_))) && opening.submitted.as_ref().is_some_and(|old| {
            opening.sample.values != old.values && !opening.sample.similar(old, 15)
        }) {
            return false;
        }
        let (issue, result) = match outcome {
            Ok(Some(result)) => (result.issue, Some(result)),
            Ok(None) => (Some(AffixIssue::ReadFailed), None),
            Err(issue) => (Some(issue), None),
        };
        if let Some(mut result) = result {
            let offset = if self.missed_frames == 1 {
                if issue.is_some() || !result.stamp.inside(opening.bounds, (0, 0))
                    || !result.views.iter().any(|v| {
                        v.has_affix_body && result.stamp.covers(v.title_rect)
                            && v.rows.iter().any(|&row| {
                                row.y >= v.title_rect.y + v.title_rect.h && result.stamp.covers(row)
                            })
                    })
                    || !result.stamp.matches(frame, size, (0, 0))
                {
                    return false;
                }
                self.missed_frames = 0;
                (0, 0)
            } else {
                let Some(offset) = result.stamp.align(frame, size, opening.bounds, (0, 0)) else {
                    return false;
                };
                offset
            };
            if matches!(issue, Some(AffixIssue::ReadFailed | AffixIssue::Incomplete))
                && opening.attempts < MAX_ATTEMPTS
            {
                return false;
            }
            for view in &mut result.views { view.translate(offset); }
            self.cached = Some(CachedCard {
                stamp: result.stamp,
                bounds: opening.bounds,
                offset,
                complete: issue != Some(AffixIssue::Incomplete),
            });
            self.opening = None;
            self.selected = 0;
            self.views = result.views;
        } else if opening.attempts < MAX_ATTEMPTS {
            return false;
        }
        let changed = !self.views.is_empty() || self.issue != issue;
        self.issue = issue;
        changed
    }
}

#[cfg_attr(test, derive(Clone))]
struct CachedCard {
    stamp: TextStamp,
    bounds: RectI,
    offset: (i32, i32),
    complete: bool,
}

struct OpeningCard {
    preview: bool,
    anchor: RectI,
    bounds: RectI,
    first_seen: Instant,
    sample: OpeningEdges,
    submitted: Option<OpeningEdges>,
    worn_only_frame: bool,
    stable: bool,
    faded: bool,
    attempts: u8,
    retry_at: Instant,
}

impl OpeningCard {
    fn discard_preview(&mut self) {
        self.preview = false;
        self.submitted = None;
        self.attempts = 0;
    }

    fn new(frame: &[u8], size: (usize, usize), bounds: RectI, now: Instant) -> Self {
        Self {
            preview: false,
            anchor: bounds,
            bounds,
            first_seen: now,
            sample: OpeningEdges::sample(frame, size, bounds),
            submitted: None,
            worn_only_frame: false,
            stable: false,
            faded: false,
            attempts: 0,
            retry_at: now,
        }
    }

    fn observe(&mut self, frame: &[u8], size: (usize, usize), bounds: RectI, now: Instant) -> bool {
        self.worn_only_frame = false;
        let previous = self.bounds;
        let near_anchor = nearby(self.anchor, bounds, size.1);
        let band = (size.1 as i32 / 32).max(8);
        let bottom = bounds.y + bounds.h;
        let previous_bottom = previous.y + previous.h;
        if !near_anchor {
            let overlap = bottom.min(previous_bottom) - bounds.y.max(previous.y);
            if (bounds.x - previous.x).abs() > band
                || (bounds.w - previous.w).abs() > band
                || overlap * 4 < bounds.h.min(previous.h) * 3
            {
                return false;
            }
        }

        let sample = OpeningEdges::sample(frame, size, self.anchor);
        let unchanged = sample.similar(&self.sample, 9);
        // A rail fragment can have a different bottom as well as a different
        // top. Keep its generation only when both bounds cover the same
        // sampled body and the text at those screen positions survived.
        if !near_anchor && (bottom - previous_bottom).abs() > band
            && !(unchanged && sample.inside(previous) && sample.inside(bounds)
                && sample.shares_text_with(&self.sample))
        {
            return false;
        }
        self.stable = unchanged && self.confirmed(now);
        self.faded = !unchanged && self.attempts == 0 && self.confirmed(now)
            && now - self.first_seen < MAX_OPENING_WAIT && near_anchor
            && (bounds.x - previous.x).abs() <= 16 && (bounds.w - previous.w).abs() <= 24
            && (bounds.y - previous.y).abs() <= 8 && (bounds.h - previous.h).abs() <= 32
            && sample.inside(bounds) && sample.finished_fade(&self.sample);
        if let Some(old) = &self.submitted {
            // A new item's body can replace a pending scan at identical
            // coordinates. Keep minor fade/rail variations in the same job.
            if sample.values != old.values && !sample.similar(old, 15)
                && (self.stable || !sample.shares_text_with(old))
            {
                return false;
            }
        }
        self.bounds = bounds;
        self.sample = sample;
        true
    }

    fn text_at(&self, frame: &[u8], size: (usize, usize), bounds: RectI) -> bool {
        let before = self.submitted.as_ref().unwrap_or(&self.sample);
        if !before.inside(bounds) { return false; }
        let current = OpeningEdges::sample(frame, size, self.anchor);
        current.shares_text_with(before) && current.similar(before, 9)
    }

    fn confirmed(&self, now: Instant) -> bool {
        now - self.first_seen >= Duration::from_millis(14)
    }

    // Early submission is only for the focused equipment tooltip. Keep the
    // standard path for the comparison, loose socketables and retries.
    fn dispatchable(&self, now: Instant, focus: bool) -> bool {
        self.can_scan(now) || (focus && self.faded && self.attempts == 0 && now >= self.retry_at)
    }

    fn can_scan(&self, now: Instant) -> bool {
        self.attempts < MAX_ATTEMPTS && now >= self.retry_at
            && (self.stable || now - self.first_seen >= MAX_OPENING_WAIT)
    }
}

#[derive(Clone)]
struct OpeningEdges {
    area: RectI,
    values: Vec<u8>,
    white: u8,
}

impl OpeningEdges {
    fn sample(frame: &[u8], (width, height): (usize, usize), card: RectI) -> Self {
        let step = (height as i32 / 288).max(1);
        let radius = (step / 2).max(1);
        let left = (card.x + card.w / 10).max(radius);
        let right = (card.x + 2 * card.w / 3).min(width as i32 - radius);
        let top = (card.y + card.h / 10).max(radius);
        let bottom = (card.y + 4 * card.h / 5).min(height as i32 - radius);
        let mut edges = Vec::new();
        let mut white = 0u8;
        for y in (top..bottom).step_by(step as usize) {
            for x in (left..right).step_by(step as usize) {
                let edge = text_edge(frame, width, x, y, radius).saturating_sub(24);
                edges.push(edge);
                if (width, height) == (2560, 1440) && white < 4 && edge >= 48 {
                    // Native white lettering in the body, not a colored glow.
                    let p = &frame[(y as usize * width + x as usize) * 4..];
                    if p[1] >= 230 && p[2] >= p[1] && p[1] >= p[0] && p[2] - p[0] <= 36 {
                        white += 1;
                    }
                }
            }
        }
        Self {
            area: RectI {
                x: left - radius,
                y: top - radius,
                w: right - left + 2 * radius,
                h: bottom - top + 2 * radius,
            },
            values: edges,
            white,
        }
    }

    // Two frames can show the same glyphs at different opacities. Consider
    // only a newly opaque frame for the first read. Never use this test for
    // keeping a pending scan, accepting a reply or reusing an existing view.
    fn finished_fade(&self, old: &Self) -> bool {
        if self.white < 4 || self.area != old.area || self.values.len() != old.values.len() {
            return false;
        }
        // Restore the noise floor removed by sample() for the bright edges
        // used here. A missing line, motion, or a localized change must not
        // pass as a uniform gain. Only consider rising contrast.
        let edges = self.values.iter().zip(&old.values).enumerate()
            .filter(|(_, (&a, &b))| a.max(b) >= 48)
            .map(|(i, (&a, &b))| (i, i64::from(a) + 24, i64::from(b) + 24));
        let (mut current, mut previous, mut count) = (0i64, 0i64, 0usize);
        let (mut first, mut last) = (self.values.len(), 0);
        for (i, a, b) in edges.clone() {
            current += a;
            previous += b;
            count += 1;
            first = first.min(i);
            last = i;
        }
        if count < 80 || last - first < self.values.len() / 4
            || current * 10 < previous * 11 || current > previous * 2
        {
            return false;
        }
        let mut error = 0;
        for (_, a, b) in edges {
            let residual = (a * previous - b * current).abs();
            if residual > 32 * previous {
                return false;
            }
            error += residual;
        }
        error * 25 <= current * previous
    }

    fn inside(&self, card: RectI) -> bool {
        self.area.x >= card.x && self.area.x + self.area.w <= card.x + card.w
            && self.area.y >= card.y && self.area.y + self.area.h <= card.y + card.h
    }

    fn shares_text_with(&self, previous: &Self) -> bool {
        self.values.iter().zip(&previous.values)
            .filter(|&(&a, &b)| a.min(b) >= 32)
            .take(16)
            .count() == 16
    }

    fn similar(&self, previous: &Self, tolerance: u32) -> bool {
        let (strength, difference) = self.values.iter().zip(&previous.values)
            .fold((0u32, 0u32), |(strength, difference), (&a, &b)| {
                (strength + u32::from(a.max(b)), difference + u32::from(a.abs_diff(b)))
            });
        strength > 0 && difference * 100 <= strength * tolerance
    }
}

#[cfg(test)]
mod fade_replay;

fn nearby(a: RectI, b: RectI, height: usize) -> bool {
    (a.x - b.x).abs() <= (height as i32 / 32).max(8)
        && (a.y - b.y).abs() <= (height as i32 / 15).max(16)
}

fn translated(rect: RectI, (dx, dy): (i32, i32)) -> RectI {
    RectI { x: rect.x + dx, y: rect.y + dy, ..rect }
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct OcrLine {
    pub(crate) text: String,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
}

#[derive(Deserialize)]
pub(crate) struct OcrResponse {
    pub(crate) lines: Vec<OcrLine>,
    pub(crate) timing: Option<serde_json::Value>,
}

fn scan_lines(job: &ScanJob, response: Option<OcrResponse>) -> Result<Vec<Line>, AffixIssue> {
    let OcrResponse { lines, .. } = response.ok_or(AffixIssue::ReadFailed)?;
    let lines: Vec<Line> = lines
        .into_iter()
        .map(|row| Line {
            number_x: row
                .text
                .contains(|c: char| c.is_ascii_digit())
                .then_some(job.crop.x + row.x),
            text: row.text,
            rect: RectI {
                x: job.crop.x + row.x,
                y: job.crop.y + row.y,
                w: row.w,
                h: row.h,
            },
        })
        .collect();
    Ok(lines)
}

fn finish_scan(job: &ScanJob, response: Option<OcrResponse>) -> ScanOutcome {
    let lines = scan_lines(job, response)?;
    let fallback;
    let vocabulary = if job.vocabulary.names.is_empty() {
        fallback = AffixVocabulary::new(
            job.targets.iter().flat_map(|t| &t.labels).chain(&job.core).map(String::as_str),
        );
        &fallback
    } else {
        &job.vocabulary
    };
    let (header, views, issue) = match match_tooltip(&lines, &job.targets, job.height) {
        Ok(Some(first)) => {
            let mut views = Vec::with_capacity(first.choices.len());
            for &index in &first.choices {
                let target = &job.targets[index];
                let mut view = first.clone();
                view.target_index = index;
                view.power_target = target.item_power;
                view.total = target.labels.len() + target.unresolved;
                view.unresolved = target.unresolved;
                if first.choices.len() > 1 {
                    view.slot = format!("{} · {}", target.slot, target.name);
                    view.rows.clear();
                    if let Some(check) = &mut view.weapon_type {
                        check.expected = weapon_type(&target.slot).unwrap().0;
                        if check.matched() { view.rows.push(mark_row(first.header.x, first.kind_rect, job.height)); }
                    }
                }
                views.push(match_core_rows(view, target, vocabulary, &lines, job));
            }
            let issue = views.iter().any(|v| !v.complete && !job.targets[v.target_index].labels.is_empty())
                .then_some(AffixIssue::Incomplete);
            (first.header, views, issue)
        }
        Ok(None) => return Ok(None),
        Err((issue, header)) => (header, Vec::new(), Some(issue)),
    };
    let change_bottom = views.iter().flat_map(|v| &v.changes)
        .map(|c| lines[c.line].rect.y).max().unwrap_or(0);
    let mut stamp = TextStamp::new(job, header, &lines, change_bottom);
    stamp.include_gem_icons(job, &views, &lines);
    Ok(Some(ScanResult { stamp, views, issue }))
}

pub(crate) fn tooltip_crop(width: usize, height: usize, cursor: (i32, i32)) -> Option<RectI> {
    let (x, y) = cursor;
    let w = width as i32;
    if !(0..w).contains(&x) || !(0..height as i32).contains(&y) {
        return None;
    }
    // Trace both possible tooltip columns on the card side of the slot.
    let span = height as i32;
    let (left, right) = if x < w / 2 {
        (x, (x + span).min(w))
    } else {
        ((x - span).max(0), x)
    };
    Some(RectI {
        x: left,
        y: 0,
        w: right - left,
        h: height as i32,
    })
}

#[cfg_attr(test, derive(Clone))]
struct ContentStamp(Vec<[u8; 16]>, Option<Box<[u8]>>);

#[cfg_attr(test, derive(Clone))]
struct TextStamp {
    source: RectI,
    regions: Vec<(RectI, ContentStamp)>,
}

impl TextStamp {
    fn new(job: &ScanJob, header: RectI, lines: &[Line], change_bottom: i32) -> Self {
        let scale = |n: f32| (n * job.height as f32 / 1152.0).round() as i32;
        // A stable header alone cannot validate a previous item's loss list.
        let bottom = tooltip_end(lines, header, job.height).unwrap_or(header.y + scale(430.0))
            .max(change_bottom);
        // Mythic particles move behind both the name and rarity text. Verify
        // these cards from the item power down through the affix rows.
        let mythic = lines.iter().any(|line| {
            line.rect.y == header.y && line.text.contains("神话")
        });
        let anchor = if mythic {
            lines.iter().find(|line| {
                line.rect.y > header.y
                    && line.rect.y + line.rect.h == header.y + header.h
                    && line.rect.x == header.x
            }).map_or(header, |power| power.rect)
        } else {
            header
        };
        // Use the same two-row band as the title reader. A one-character
        // continuation of the slot name also participates in the card stamp.
        let kind = lines.iter().find(|l| l.rect.y == header.y);
        let horadric = kind.is_some_and(|l| l.text.contains("赫拉迪姆") && l.text.contains("传奇"));
        let ending = kind.and_then(|l| l.text.trim().chars().next_back());
        let mut regions = Vec::new();
        for line in lines {
            let rect = line.rect;
            // A wrapped mythic effect can end in a single letter plus
            // punctuation. It is required evidence, unlike a stray bullet.
            let short_tail = (rect.y < header.y && ending.is_some_and(|c| {
                c.is_alphabetic() && line.text.trim().strip_prefix(c) == Some("")
            })) || (mythic && rect.y >= header.y + header.h
                && line.text.trim_end().ends_with('。') && line.text.chars().any(char::is_alphabetic));
            if rect.y < header.y - scale(88.0)
                || rect.y > bottom
                || rect.x < header.x - scale(9.0)
                || rect.x > header.x + scale(80.0)
                || (!short_tail && line.text.chars().filter(|c| c.is_alphanumeric()).take(2).count() < 2)
                || (mythic && rect.y < anchor.y)
            {
                continue;
            }
            let x = (rect.x - scale(3.0)).max(job.crop.x + 4);
            let y = (rect.y - scale(3.0)).max(job.crop.y + 4);
            let right_limit = job.crop.x + job.crop.w - 4;
            let right = (rect.x + rect.w + scale(4.0)).min(right_limit);
            let bottom = (rect.y + rect.h + scale(3.0)).min(job.crop.y + job.crop.h - 4);
            if right > x && bottom > y {
                regions.push(RectI { x, y, w: right - x, h: bottom - y });
            }
        }
        // The type and item-power lines are the best anchors when a card moves.
        regions.sort_by_key(|region| (region.y - header.y).abs());
        let regions: Vec<_> = regions.into_iter().chain(std::iter::once(anchor))
            .map(|region| {
                let local = translated(region, (-job.crop.x, -job.crop.y));
                let size = (job.crop.w as usize, job.crop.h as usize);
                let mut stamp = content_stamp(&job.pixels, size.0, size.1, local, job.height);
                if horadric && region.y + region.h <= header.y {
                    stamp.1 = horadric_title(&job.pixels, size, local);
                }
                (region, stamp)
            })
            .filter(|(_, stamp)| !stamp.0.is_empty())
            .collect();
        Self { source: job.crop, regions }
    }

    fn matches(&self, frame: &[u8], (width, height): (usize, usize), offset: (i32, i32)) -> bool {
        !self.regions.is_empty() && self.regions.iter().all(|&(region, ref stamp)| {
            let region = translated(region, offset);
            if let Some(ink) = &stamp.1 {
                title_pixels(frame, (width, height), region).is_some_and(|pixels| {
                    pixels.zip(ink.iter()).all(|(px, &old)| title_ink(px).abs_diff(old) <= 64)
                })
            } else {
                stamp.matches(text_blocks(frame, width, height, region, height))
            }
        })
    }

    fn covers(&self, row: RectI) -> bool {
        let (x, y) = (row.x + row.w / 2, row.y + row.h / 2);
        self.regions.iter().any(|(r, _)| {
            x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
        })
    }

    fn inside(&self, bounds: RectI, offset: (i32, i32)) -> bool {
        self.regions.first().is_some_and(|(header, _)| {
            let line = translated(*header, offset);
            line.x >= bounds.x - 8 && line.x <= bounds.x + bounds.w / 4
                && line.y >= bounds.y - 16 && line.y + line.h <= bounds.y + bounds.h + 16
        })
    }

    fn align(
        &self,
        frame: &[u8],
        size: (usize, usize),
        bounds: RectI,
        known: (i32, i32),
    ) -> Option<(i32, i32)> {
        if self.inside(bounds, known) && self.matches(frame, size, known) {
            return Some(known);
        }
        let expected = (bounds.x - self.source.x, bounds.y - self.source.y);
        if (expected.0 - known.0).abs().max((expected.1 - known.1).abs()) < 3 {
            for y in known.1 - 2..=known.1 + 2 {
                for x in known.0 - 2..=known.0 + 2 {
                    if (x, y) != known && self.matches(frame, size, (x, y)) {
                        return Some((x, y));
                    }
                }
            }
            return None;
        }
        // Locator coordinates are quantized by the downsampling grid and the
        // detectable part of the border can vary with the scene behind it.
        let x_slack = (size.1 as i32 / 115).max(3);
        let y_slack = (size.1 as i32 / 48).max(4);
        (0..=y_slack).flat_map(|y| [expected.1 + y, expected.1 - y]).find_map(|y| {
            (0..=x_slack).flat_map(|x| [expected.0 + x, expected.0 - x])
                .find_map(|x| self.matches(frame, size, (x, y)).then_some((x, y)))
        })
    }
}

// The moving teal glow behind Horadric names changes luminance even
// along glyph edges. Only for these orange-on-teal titles, compare
// every pixel's red ink after suppressing the teal light. A sparser
// luminance check can miss a single stroke or reject an unchanged name.
// Never apply this to rarity, power, affixes, socket icons or other gear.
fn title_ink(bgra: &[u8]) -> u8 {
    bgra[2].saturating_sub(bgra[0] / 2)
}

fn title_pixels(
    frame: &[u8], (width, height): (usize, usize), rect: RectI,
) -> Option<impl Iterator<Item = &[u8]>> {
    if rect.x < 0 || rect.y < 0 || rect.x + rect.w > width as i32 || rect.y + rect.h > height as i32 {
        return None;
    }
    Some((rect.y..rect.y + rect.h).flat_map(move |y| {
        let i = (y as usize * width + rect.x as usize) * 4;
        frame[i..i + 4 * rect.w as usize].chunks_exact(4)
    }))
}

fn horadric_title(frame: &[u8], size: (usize, usize), rect: RectI) -> Option<Box<[u8]>> {
    let mut orange = 0;
    let mut teal = 0;
    let mut ink = Vec::with_capacity((rect.w * rect.h) as usize);
    for px in title_pixels(frame, size, rect)? {
        let (b, g, r) = (px[0], px[1], px[2]);
        orange += usize::from(r.saturating_sub(b) > 128 && r.saturating_sub(g) > 48);
        teal += usize::from(g.min(b).saturating_sub(r) > 32);
        ink.push(title_ink(px));
    }
    (orange.min(teal) * 16 >= ink.len()).then(|| ink.into_boxed_slice())
}

impl ContentStamp {
    fn matches(&self, mut current: impl Iterator<Item = [u8; 16]>) -> bool {
        self.0.iter().all(|old| {
            current.next().is_some_and(|new| {
                old.iter().zip(new)
                    .map(|(a, b)| u32::from(a.abs_diff(b))).sum::<u32>() <= 16 * 12
            })
        }) && current.next().is_none()
    }
}

fn content_stamp(
    frame: &[u8],
    width: usize,
    height: usize,
    rect: RectI,
    screen_height: usize,
) -> ContentStamp {
    ContentStamp(text_blocks(frame, width, height, rect, screen_height).collect(), None)
}

fn text_blocks(
    frame: &[u8],
    width: usize,
    height: usize,
    rect: RectI,
    screen_height: usize,
) -> impl Iterator<Item = [u8; 16]> + '_ {
    // Compare small groups of text edges. The broad glows behind rare text
    // should not invalidate the result, but a change to one digit should.
    let step = ((screen_height as f32 / 575.0).round() as i32).max(1);
    let left = rect.x.max(step);
    let right = (rect.x + rect.w).min(width as i32 - step);
    let top = rect.y.max(step);
    let bottom = (rect.y + rect.h).min(height as i32 - step);
    (top..bottom - 3 * step).step_by((4 * step) as usize).flat_map(move |y| {
        (left..right - 3 * step).step_by((4 * step) as usize).map(move |x| {
            std::array::from_fn(|i| {
                let x = x + step * (i as i32 % 4);
                let y = y + step * (i as i32 / 4);
                text_edge(frame, width, x, y, step)
            })
        })
    })
}

fn text_edge(frame: &[u8], width: usize, x: i32, y: i32, step: i32) -> u8 {
    let gray = |x: i32, y: i32| {
        let i = (y as usize * width + x as usize) * 4;
        let (b, g, r) = (
            u16::from(frame[i]),
            u16::from(frame[i + 1]),
            u16::from(frame[i + 2]),
        );
        (r * 3 + g * 6 + b) / 10
    };
    let neighbors = gray(x - step, y) + gray(x + step, y) + gray(x, y - step) + gray(x, y + step);
    gray(x, y).saturating_sub(neighbors / 4) as u8
}

fn letters(text: &str) -> String {
    text.chars().filter(|c| c.is_alphabetic()).collect()
}

fn affix_name(text: &str) -> String {
    let text = text.trim_end();
    letters(text.strip_suffix("（回火）").or_else(|| text.strip_suffix("(回火)")).unwrap_or(text))
}

#[derive(Default, Clone)]
struct AffixVocabulary {
    names: HashMap<String, Vec<char>>,
    sockets: Arc<[Option<sockets::Target>]>,
}

impl AffixVocabulary {
    fn new(labels: impl Iterator<Item = impl AsRef<str>>) -> Self {
        let names = labels.map(|label| affix_name(label.as_ref())).filter(|label| !label.is_empty())
            .map(|label| {
                let chars = label.chars().collect();
                (label, chars)
            }).collect();
        Self { names, sockets: Arc::default() }
    }

    fn resolve(&self, text: &str) -> Option<&str> {
        let observed = label(text);
        if let Some((label, _)) = self.names.get_key_value(&observed) {
            return Some(label);
        }
        let multiplier = text.strip_prefix(['x', 'X', '×'])
            .and_then(|rest| rest.split_once(['%', '％']))
            .is_some_and(|(number, _)| {
                let number = number.trim();
                let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
                digits(number) || number.split_once('.').is_some_and(|(a, b)| digits(a) && digits(b))
            });
        let chars: Vec<_> = observed.chars().collect();
        let mut candidates = self.names.iter().filter(|(_, known)| near_affix(&chars, known, multiplier));
        let (label, _) = candidates.next()?;
        candidates.next().is_none().then_some(label.as_str())
    }
}

fn near_affix(observed: &[char], known: &[char], multiplier: bool) -> bool {
    if observed.len() == known.len() {
        if known.len() < 3 {
            return false;
        }
        let limit = if known.len() >= 6 { 2 } else { 1 };
        let multiplier = multiplier && known.ends_with(&['伤', '害', '增', '倍']);
        let mut errors = 0;
        for (&read, &expected) in observed.iter().zip(known) {
            if read != expected {
                errors += 1;
                if errors > limit || !(similar_glyph(read, expected)
                    || (multiplier && multiplier_glyph(read, expected))) {
                    return false;
                }
            }
        }
        return errors != 0;
    }
    if known.len() < 4 || observed.len().abs_diff(known.len()) != 1 {
        return false;
    }
    let (short, long) = if observed.len() < known.len() { (observed, known) } else { (known, observed) };
    let first = short.iter().zip(long).position(|(a, b)| a != b).unwrap_or(short.len());
    // An omission must be internal. An extra glyph must repeat a nearby one.
    short[first..] == long[first + 1..] && if observed.len() < known.len() {
        first > 0 && first < short.len()
    } else {
        long[first.saturating_sub(2)..first].contains(&long[first])
    }
}

// Confusions observed on independently rendered, JPEG-compressed multiplier
// lines. Never apply them to additive damage, short labels or effect prose.
fn multiplier_glyph(read: char, expected: char) -> bool {
    matches!((read, expected),
        ('言' | '吉' | '查' | '套' | '客' | '苦' | '答' | '署' | '喜', '害')
        | ('信' | '借' | '侣', '倍') | ('端' | '堪' | '陶', '增')
        | ('票' | '最' | '攀' | '婴' | '举' | '幂' | '要' | '晕', '暴')
        | ('晗', '暗') | ('需' | '箱' | '霸', '霜') | ('馅', '焰')
        | ('星', '圣') | ('系', '素')
    )
}

fn similar_glyph(read: char, expected: char) -> bool {
    matches!(
        (read, expected),
        ('直', '值') | ('问', '间') | ('童', '量') | ('カ', '力') | ('卒', '率') | ('夏', '复')
            | ('土', '上') | ('咸', '减') | ('甲', '申') | ('申', '甲')
            | ('囗', '口') | ('囙', '回') | ('曰', '日') | ('巳', '已')
    )
}

fn label(text: &str) -> String {
    let text = text
        .split(['[', '［', '【', '(', '（'])
        .next()
        .unwrap_or("");
    letters(text.trim_start_matches(|c: char| {
        c.is_ascii_digit() || !c.is_alphabetic() || matches!(c, 'x' | 'X' | '乙' | '厶')
    }))
}

#[derive(PartialEq, Eq)]
enum WeaponSlot {
    OffHand,
    TwoHandedBlunt,
    TwoHandedBlade,
    TwoHandedStaff,
    Ranged,
    OneHanded,
}

fn weapon_type(kind: &str) -> Option<(&'static str, WeaponSlot)> {
    let Some((rarity, text)) = ["传奇", "暗金", "稀有", "魔法", "普通", "神话", "先祖"]
        .into_iter()
        .find_map(|grade| kind.split_once(grade).map(|(_, text)| (grade, text)))
    else {
        return weapon_name(kind);
    };
    // Low-resolution headings can lose the parentheses around the damage
    // class. Require the complete weapon name, including the hand count.
    let text = text.strip_suffix("劈砍").or_else(|| text.strip_suffix("钝击")).unwrap_or(text);
    if let Some(weapon) = weapon_name(text) {
        return Some(weapon);
    }
    // After an intact ancestral or mythic prefix, one glyph of the next
    // rarity can be damaged. Never fuzzy-match a weapon or strip arbitrary
    // characters: 双手剑 must remain distinct from 剑.
    if !matches!(rarity, "先祖" | "神话") { return None; }
    let mut chars = text.chars();
    let (a, b) = (chars.next()?, chars.next()?);
    if a != '暗' && b != '金' && a != '传' && b != '奇' {
        return None;
    }
    weapon_name(chars.as_str())
}

fn weapon_name(kind: &str) -> Option<(&'static str, WeaponSlot)> {
    use WeaponSlot::*;

    let (name, slot) = match kind.strip_prefix("单手").unwrap_or(kind) {
        "聚能器" | "法器" => ("聚能器", OffHand),
        "盾牌" | "盾" => ("盾牌", OffHand),
        "图腾" => ("图腾", OffHand),
        "双手钉锤" | "双手锤" => ("双手钉锤", TwoHandedBlunt),
        "双手剑" => ("双手剑", TwoHandedBlade),
        "双手斧" => ("双手斧", TwoHandedBlade),
        "双手镰刀" => ("双手镰刀", TwoHandedBlade),
        "长柄武器" => ("长柄武器", TwoHandedBlade),
        "剑刃戟" => ("剑刃戟", TwoHandedBlade),
        "法杖" | "杖" => ("法杖", TwoHandedStaff),
        "长杖" => ("长杖", TwoHandedStaff),
        "弓" => ("弓", Ranged),
        "弩" => ("弩", Ranged),
        "剑" => ("剑", OneHanded),
        "斧" => ("斧", OneHanded),
        "锤" | "钉锤" => ("钉锤", OneHanded),
        "匕首" => ("匕首", OneHanded),
        "镰刀" => ("镰刀", OneHanded),
        "连枷" => ("连枷", OneHanded),
        "魔杖" => ("魔杖", OneHanded),
        _ => return None,
    };
    (!kind.starts_with("单手") || slot == OneHanded).then_some((name, slot))
}

fn weapon_slot(kind: &str) -> Option<WeaponSlot> {
    weapon_type(kind).map(|(_, slot)| slot)
}

fn matches_slot(kind: &str, slot: &str) -> bool {
    if let Some(weapon) = weapon_slot(slot) {
        return weapon_slot(kind) == Some(weapon);
    }
    match slot {
        "戒指一" | "戒指二" => kind.ends_with("戒指"),
        _ => kind.ends_with(slot),
    }
}

fn aspect_prefix(name: &str) -> Option<&str> {
    ["的威能", "之威能", "威能"].iter()
        .find_map(|suffix| name.trim().strip_suffix(suffix))
        .filter(|prefix| !prefix.is_empty())
}

fn target_choices(kind: &str, title: &str, targets: &[GearAffixes]) -> Result<Vec<usize>, AffixIssue> {
    let known_armor = |text: &str| ["头盔", "胸甲", "手套", "裤子", "靴子", "护符", "戒指"]
        .iter().any(|slot| text.ends_with(slot));
    let use_title = weapon_slot(kind).is_none() && !known_armor(kind);
    if use_title && !known_armor(title) {
        return Err(AffixIssue::ReadFailed);
    }
    let candidates = targets.iter().enumerate().filter(|(_, target)| {
        if use_title {
            weapon_slot(&target.slot).is_none() && matches_slot(title, &target.slot)
        } else {
            matches_slot(kind, &target.slot)
        }
    });
    let mut indices: Vec<_> = candidates.map(|(i, _)| i).collect();
    if indices.is_empty() { return Err(AffixIssue::NoTarget); }
    let preferred = indices.iter().position(|&i| title == letters(&targets[i].name)).or_else(|| {
        let mut best = None;
        let mut longest = 0;
        for (position, &i) in indices.iter().enumerate() {
            if let Some(prefix) = aspect_prefix(&targets[i].name) {
                if prefix.len() > longest && title.starts_with(prefix) {
                    longest = prefix.len();
                    best = Some(position);
                }
            }
        }
        best
    });
    if let Some(preferred) = preferred {
        indices.rotate_left(preferred);
    }
    Ok(indices)
}

fn read_item_power(text: &str) -> Option<u32> {
    // Header location tolerates incomplete OCR. Numeric comparison requires
    // a single unambiguous value and the complete label on that same line.
    let digits = text.trim().strip_suffix("物品强度")?.trim_end();
    if !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|&value| value > 0)
}

fn match_tooltip(
    lines: &[Line],
    targets: &[GearAffixes],
    height: usize,
) -> Result<Option<AffixView>, (AffixIssue, RectI)> {
    let scale = height as f32 / 1152.0;
    let scaled = |n: f32| (n * scale).round() as i32;
    let mut powers = lines.iter().filter(|power| {
        let text = letters(&power.text);
        (text.contains("物品强度") || text.contains("物品度")) && power.number_x.is_some()
    });
    let Some(first_power) = powers.clone().next() else {
        return Ok(None);
    };
    let (power, kind) = powers
        .find_map(|power| {
            let kind = lines.iter().rev().find(|line| {
                let delta = power.rect.y - line.rect.y;
                let text = letters(&line.text);
                // OCR can drop the first word of a weapon's rarity, shifting its
                // measured left edge, while the weapon type itself is intact.
                let max_inset = if weapon_slot(&text).is_some() {
                    38.0
                } else {
                    18.0
                };
                delta > 0
                    && delta < scaled(37.0)
                    && (power.rect.x - line.rect.x).abs() < scaled(max_inset)
                    && ["先祖", "传奇", "暗金", "神话", "稀有", "魔法", "普通"]
                        .iter()
                        .any(|rarity| text.contains(rarity))
            })?;
            Some((power, kind))
        })
        .ok_or((AffixIssue::ReadFailed, first_power.rect))?;
    let header = RectI {
        x: power.rect.x,
        y: kind.rect.y,
        w: scaled(130.0),
        h: (power.rect.y + power.rect.h) - kind.rect.y,
    };
    let title = lines
        .iter()
        .rev()
        .find(|line| {
            let delta = kind.rect.y - line.rect.y;
            // Long names and greater-affix icons can take a second title line.
            delta > 0
                && delta < scaled(88.0)
                && (line.rect.x - power.rect.x).abs() < scaled(48.0)
                && line.text.chars().any(char::is_alphabetic)
        })
        .ok_or((AffixIssue::ReadFailed, header))?;
    let kind_text = letters(kind.text.split(['(', '（', '[', '［', '【']).next().unwrap_or_default());
    // Stars can wrap below a long name and be decoded as a single letter.
    // Keep a real one-letter tail only when it completes the printed slot.
    // For uniques, also allow a second line of text in the same title font.
    let mut title_name = title.text.replace(' ', "");
    let mut title_rect = title.rect;
    let square = title.rect.w <= title.rect.h * 5 / 4
        && title_name.chars().filter(|c| c.is_alphabetic()).count() == 1;
    // A single Han character can share a mythic continuation line with
    // the greater-affix star. Exclude a lone star decoded as a letter.
    let marked = title_name.strip_suffix('*').unwrap_or(&title_name);
    let starred = marked.strip_suffix('·').filter(|s| {
        kind_text.contains("神话暗金")
            && (title.rect.h * 3 / 2..=title.rect.h * 9 / 4).contains(&title.rect.w)
            && s.chars().count() == 1 && s.chars().all(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
    });
    let unique_tail = kind_text.contains("暗金") && title.rect.h > kind.rect.h
        && (scaled(26.0)..=scaled(48.0)).contains(&(kind.rect.y - title.rect.y))
        && (starred.is_some()
            || (title_name.chars().all(char::is_alphabetic) && title_name.chars().count() >= 2));
    let mut weapon_tail = None;
    if square || unique_tail {
        let mut previous = lines.iter().rev().filter(|prev| {
            let gap = title.rect.y - prev.rect.y;
            (scaled(21.0)..=scaled(39.0)).contains(&gap)
                && kind.rect.y - prev.rect.y < scaled(88.0)
                && (prev.rect.x - power.rect.x).abs() <= scaled(12.0)
                && prev.rect.w >= 3 * prev.rect.h
                && prev.text.chars().filter(|c| c.is_alphabetic()).count() >= 3
        });
        if let (Some(prev), None) = (previous.next(), previous.next()) {
            let mut first = prev.text.replace(' ', "");
            let same_font = (title.rect.x - prev.rect.x).abs() <= scaled(6.0)
                && (title.rect.h - prev.rect.h).abs() <= scaled(6.0)
                && (title.rect.y - prev.rect.y - prev.rect.h).abs() <= scaled(8.0)
                && first.chars().all(char::is_alphabetic);
            let completes_slot = square && kind_text.strip_suffix(&title_name)
                .and_then(|s| s.chars().next_back()).is_some_and(|c| first.ends_with(c));
            let wrapped = unique_tail && first.chars().count() >= 5 && prev.rect.w >= 5 * prev.rect.h
                && prev.rect.w >= title.rect.w && prev.rect.h > kind.rect.h
                && !["已装备", "物品强度", "暗金", "传奇", "装备时损失"]
                    .iter().any(|term| first.contains(term) || title_name.contains(term));
            if same_font && (completes_slot || wrapped) {
                first.push_str(starred.unwrap_or(&title_name));
                title_name = first;
                title_rect = prev.rect;
            } else if square {
                // A one-character weapon name can occupy the entire
                // second line. Keep slot selection on the first line.
                if same_font && title.rect.h > kind.rect.h && prev.rect.w >= 5 * prev.rect.h
                    && kind_text.strip_prefix("传奇") == Some(title_name.as_str()) {
                    weapon_tail = Some(title_name);
                }
                title_name = first;
                title_rect = prev.rect;
            }
        }
    }
    let title_text = letters(&title_name);
    let choices = target_choices(&kind_text, &title_text, targets).map_err(|issue| (issue, header))?;
    let target_index = choices[0];
    let target = &targets[target_index];

    let left = power.rect.x;
    let weapon_type = weapon_type(&kind_text)
        .zip(weapon_type(&target.slot))
        .map(|((actual, _), (expected, _))| WeaponTypeCheck { actual, expected });
    let mut rows = Vec::new();
    if let Some(check) = weapon_type.as_ref().filter(|check| check.matched()) {
        if weapon_tail.as_deref() == Some(check.actual)
            && aspect_prefix(&target.name).is_some_and(|p| title_name.starts_with(p)) {
            title_name.push_str(check.actual);
        }
        rows.push(mark_row(left, kind.rect, height));
    }
    Ok(Some(AffixView {
        slot: weapon_type
            .as_ref()
            .map_or_else(|| target.slot.clone(), |check| check.expected.into()),
        title: title_name,
        rows,
        prism_rows: Vec::new(),
        stats: Vec::new(),
        rolls: Vec::new(),
        changes: Vec::new(),
        traits: traits::Observed::default(),
        effect_details: Vec::new(), rune_summary: None, talisman_summary: None,
        sockets: sockets::Hints::default(),
        weapon_type,
        power_line: read_item_power(&power.text).map(|value| (value, power.rect)),
        power_target: target.item_power,
        missing: Vec::new(),
        total: target.labels.len() + target.unresolved,
        unresolved: target.unresolved,
        target_index,
        choices,
        kind_rect: kind.rect,
        title_rect,
        legendary: kind_text.contains("传奇"),
        complete: false,
        has_affix_body: false,
        card: RectI {
            x: (left - scaled(710.0)).max(scaled(12.0)),
            y: title_rect.y,
            w: scaled(256.0),
            h: 0,
        },
        header,
    }))
}

fn mark_row(left: i32, text: RectI, height: usize) -> RectI {
    let scaled = |n: f32| (n * height as f32 / 1152.0).round() as i32;
    RectI {
        x: left - scaled(1.0),
        y: text.y - scaled(2.0),
        w: scaled(366.0),
        h: text.h + scaled(4.0),
    }
}

fn tooltip_end(lines: &[Line], header: RectI, height: usize) -> Option<i32> {
    let right = header.x + (height as f32 * 0.34) as i32;
    lines.iter().find_map(|line| {
        let text = letters(&line.text);
        (line.rect.y > header.y + header.h
            && line.rect.x >= header.x - 8
            && line.rect.x <= right
            && (["装备时损失属性", "需要等级", "出售价格", "耐久度", "空插槽", "账号绑定", "帐号绑定"]
                .iter()
                .any(|marker| text.contains(marker))
                || ["回火", "镶孔", "空镶孔", "插槽", "镶嵌", "已镶嵌"]
                    .iter()
                    .any(|marker| text.starts_with(marker))))
        .then_some(line.rect.y)
    })
}

// A rune word starts with a named offering ratio. Its activation text can
// touch the aspect's final line. Keep it in the card's text stamp, but never
// consume those rows as an aspect or a regular stat.
fn rune_heading(text: &str) -> bool {
    let Some((name, rest)) = text.split_once(['(', '（']) else { return false };
    let Some((ratio, suffix)) = rest.split_once([')', '）']) else { return false };
    let Some((cost, gain)) = ratio.split_once(['/', '／']) else { return false };
    let number = |s: &str| s.trim().parse::<u32>().is_ok_and(|v| v > 0);
    if !number(cost) || !number(gain) { return false; }
    let count = name.chars().filter(|c| c.is_alphabetic()).take(3).count();
    // Two single-character runes need a named suffix as well. This only
    // bounds the socket region. The catalog must still prove the pair.
    count == 3 || (count == 2 && suffix.trim_start().strip_prefix(['-', '－', '–', '—'])
        .is_some_and(|words| words.chars().filter(|c| c.is_alphabetic()).take(2).count() == 2))
}

fn has_aspect_star(line: RectI, left: i32, job: &ScanJob) -> bool {
    let scale = |n: f32| (n * job.height as f32 / 1152.0).round() as i32;
    let crop = job.crop;
    let center = line.y + line.h / 2;
    // The orange star sits in the gutter to the left of the indented text.
    // The recognizer can omit it or return it as a separate text box.
    let xs = (left + scale(2.0)).max(crop.x)..(left + scale(18.0)).min(crop.x + crop.w);
    let ys = (center - scale(6.0)).max(crop.y)..(center + scale(6.0) + 1).min(crop.y + crop.h);
    let mut orange = 0;
    for y in ys {
        for x in xs.clone() {
            let i = ((y - crop.y) * crop.w + x - crop.x) as usize * 4;
            let [b, g, r, _] = job.pixels[i..][..4].try_into().unwrap();
            if r >= 125 && u8::saturating_sub(r, g) >= 35 && u8::saturating_sub(g, b) >= 25 {
                orange += 1;
                if orange >= scale(5.0).max(2) {
                    return true;
                }
            }
        }
    }
    false
}

fn match_core_rows(
    mut view: AffixView,
    target: &GearAffixes,
    vocabulary: &AffixVocabulary,
    lines: &[Line],
    job: &ScanJob,
) -> AffixView {
    let aspect_matches = aspect_prefix(&target.name)
        .is_some_and(|prefix| letters(&view.title).starts_with(prefix));
    if aspect_matches {
        view.rows.push(view.title_rect);
    }
    let height = job.height;
    view.traits = traits::read_header(view.header, lines, height);
    let end = tooltip_end(lines, view.header, height);
    let scaled = |n: f32| (n * height as f32 / 1152.0).round() as i32;
    let left = view.header.x;
    let start = view.header.y + view.header.h;
    let sockets = lines.iter().find(|line| {
        line.rect.y >= start && line.rect.y < end.unwrap_or(i32::MAX)
            && (line.rect.x - left).abs() <= scaled(58.0) && rune_heading(&line.text)
    });
    let seen = gems::inspect(job, lines, view.header, end);
    let heading = sockets.map(|line| line.rect.y);
    view.read_sockets(job, lines, &seen, heading, end);
    let content_end = heading.into_iter().chain(seen.start).min().or(end);
    let mut stop = content_end.unwrap_or(start + scaled(360.0));
    if let Some(footer) = content_end.filter(|_| aspect_matches || view.legendary) {
        let details = lines.iter().filter(|line| {
            let inset = line.rect.x - left;
            line.rect.y >= start && line.rect.y < footer
                && (-scaled(8.0)..=scaled(58.0)).contains(&inset)
                && (inset >= scaled(12.0) || line.rect.w >= scaled(24.0))
                && line.text.chars().any(char::is_alphanumeric)
        });
        // Some cards have an additional starred seasonal affix above the
        // legendary effect. The last star introduces the effect at the bottom.
        let first = details.clone().rfind(|line| letters(&line.text).starts_with("已刻印"))
            .or_else(|| details.clone().rfind(|line| has_aspect_star(line.rect, left, job)));
        if let Some(first) = first {
            stop = first.rect.y;
            if aspect_matches && target.effects.is_none() {
                let mut bottom = stop - scaled(2.0);
                for line in details.filter(|line| line.rect.y >= stop) {
                    let mut row = mark_row(left, line.rect, height);
                    let next_bottom = (row.y + row.h).min(footer);
                    row.y = row.y.max(bottom);
                    row.h = next_bottom - row.y;
                    row.w = row.w.min(job.crop.x + job.crop.w - row.x);
                    if row.h > 4 && row.w > 0 {
                        view.rows.push(row);
                        bottom = next_bottom;
                    }
                }
            }
        }
    }
    let mut effect_rows = Vec::new();
    if let Some(plan) = &target.effects {
        let effects = plan.effects();
        let mut body = Vec::new();
        let limit = content_end.unwrap_or(start);
        // Only text from this complete card may supply observed values. A
        // separate bullet can be recognized as a character in the gutter.
        if end.is_some() && view.weapon_type.as_ref().is_none_or(WeaponTypeCheck::matched) {
            for line in lines {
                let inset = line.rect.x - left;
                if (start..limit).contains(&line.rect.y)
                    && (-scaled(8.0)..=scaled(58.0)).contains(&inset)
                    && !(inset < scaled(18.0) && line.rect.w <= scaled(14.0)
                        && line.rect.h <= scaled(14.0))
                {
                    body.push(line);
                }
            }
        }
        let observed: Vec<_> = body.iter().map(|line| line.text.as_str()).collect();
        let title_ok = if effects.requires_mythic_weapon() {
            !view.legendary && letters(&view.title) == letters(&target.name)
                && view.weapon_type.as_ref().is_some_and(WeaponTypeCheck::matched)
                && lines.iter().find(|l| l.rect == view.kind_rect)
                    .is_some_and(|l| l.text.contains("神话暗金"))
        } else {
            aspect_matches || letters(&view.title) == letters(&target.name)
        };
        let two_handed = view.legendary && view.weapon_type.as_ref().is_some_and(|check| {
            check.matched() && matches!(weapon_slot(check.actual),
                Some(WeaponSlot::TwoHandedBlade | WeaponSlot::TwoHandedBlunt | WeaponSlot::TwoHandedStaff))
        });
        let (hits, details) = effects.inspect(&observed, title_ok, two_handed);
        view.effect_details = details;
        let mut bottom = start;
        for (index, kind) in hits {
            let line = body[index];
            if matches!(kind, EffectKind::Primary | EffectKind::Transfigured) {
                stop = stop.min(line.rect.y);
            }
            effect_rows.push(line.rect.y);
            let mut row = mark_row(left, line.rect, height);
            let next_bottom = (row.y + row.h).min(limit);
            row.y = row.y.max(bottom);
            row.h = next_bottom - row.y;
            row.w = row.w.min(job.crop.x + job.crop.w - row.x);
            if row.h > 4 && row.w > 0 {
                view.rows.push(row);
                bottom = next_bottom;
            }
        }
    }
    // A standalone implicit belongs to the current complete item body.
    // Never consume a sentence, footer or a duplicate as an affix roll.
    if end.is_some() && view.weapon_type.is_some() {
        let mut rows = lines.iter().filter(|line| {
            (start..stop).contains(&line.rect.y)
                && (-scaled(8.0)..=scaled(54.0)).contains(&(line.rect.x-left))
                && line.text.trim() == "不可摧毁"
        });
        let first = rows.next();
        if rows.next().is_none() { view.traits.indestructible = first.map(|line| line.rect); }
    }
    let target_labels: Vec<_> = target.labels.iter().map(|name| affix_name(name)).collect();
    let core_labels: Vec<_> = job.core.iter().map(|name| affix_name(name)).collect();
    let mut found = vec![false; target_labels.len()];
    for (i, line) in lines.iter().enumerate() {
        if line.rect.y < start || line.rect.y >= stop || (line.rect.x - left).abs() > scaled(58.0)
            || effect_rows.contains(&line.rect.y) {
            continue;
        }
        let mut raw = line
            .text
            .trim_start_matches(|c: char| !c.is_alphanumeric() && c != '×' && c != '+');
        if !raw.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | 'x' | 'X' | '×')) {
            // The affix icon can be recognized as a letter or a Chinese
            // character directly before the value (for example "I。+6,565").
            if let Some(sign) = raw.char_indices().take(3).find_map(|(index, ch)| {
                let icon = || raw[..index].chars().filter(|c| c.is_alphanumeric()).count() == 1;
                ((ch == '+' || (matches!(ch, 'x' | 'X' | '×') && icon()))
                    && raw[index + ch.len_utf8()..].starts_with(|c: char| c.is_ascii_digit()))
                    .then_some(index)
            }) {
                raw = &raw[sign..];
            }
        }
        let numeric = raw.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | 'x' | 'X' | '×'));
        let explicit = raw.starts_with(['+', 'x', 'X', '×'])
            || raw
                .chars()
                .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ' ' | '%'))
                .any(|c| c == '%');
        if numeric && !explicit
            && line
                .number_x
                .is_none_or(|x| x < left + scaled(15.0) || x > left + scaled(53.0))
        {
            continue;
        }
        // A comparison delta can wrap independently of the affix name.
        if let Some(pool) = prisms::for_roll(raw) {
            view.prism_rows.push((mark_row(left, line.rect, height), pool));
        }
        if !numeric {
            continue;
        }
        let Some(name) = vocabulary.resolve(raw) else {
            continue;
        };
        // A header and footer alone do not prove we read the affix area.
        // Count known numeric non-target affixes too, after excluding base stats and losses.
        view.has_affix_body |= line.number_x.is_some();
        // Ordinary and tempered targets can share a name but occupy separate rows.
        let index = view.traits.pick(job, left, line, name, &target.labels, &target_labels, &found);
        if let Some(index) = index {
            found[index] = true;
        }
        let marked = index.is_some() && line.number_x.is_some();
        let next = lines.get(i + 1).filter(|l| l.rect.y + l.rect.h <= stop);
        view.observe_roll(raw, name, marked, job, line, next);
        // Core is a style on a matched slot target, never an independent match.
        if index.is_some() {
            let is_core = core_labels.iter().any(|core| core == name);
            view.stats.push((view.rows.len(), name.to_owned(), is_core));
            view.rows.push(mark_row(left, line.rect, height));
        }
    }
    view.missing = target
        .labels
        .iter()
        .zip(found)
        .filter_map(|(name, present)| (!present).then(|| name.clone()))
        .collect();
    view.complete = end.is_some();
    if view.complete && job.card == 0 {
        view.collect_changes(job, lines, &target_labels, stop);
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn empty_job(height: usize) -> ScanJob {
        ScanJob {
            card: 0, generation: 0, crop: RectI { x: 0, y: 0, w: 0, h: 0 },
            height, pixels: Vec::new(), targets: Vec::new(), core: Vec::new(),
            vocabulary: Arc::default(), timing: None,
        }
    }

    #[test]
    fn f8_effects_keep_distinct_rolls_and_shared_conditions_on_the_right_side() {
        let guide = ["目标 A 40–60%", "目录代价 闪避冷却", "套装 · 计数≥2 · 激活未知", "附加目标 伤害"]
            .map(str::to_owned);
        let mut a = guide.clone();
        let mut b = guide.clone();
        a[0] = "A 45%  目录 40–60%".into();
        b[3] = "实读 +18%[x] 伤害".into();
        assert_eq!(paired_effects(&a, &b, Some(&guide)), [
            "焦点 · A 45%  目录 40–60%", "目录代价 闪避冷却",
            "套装 · 计数≥2 · 激活未知", "已装 · 实读 +18%[x] 伤害",
        ]);
        b[0] = "A 52%  目录 40–60%".into();
        assert_eq!(paired_effects(&a, &b, Some(&guide))[..2], [
            "焦点 · A 45%  目录 40–60%", "已装 · A 52%  目录 40–60%",
        ]);
        assert_eq!(paired_effects(&a, &a, Some(&guide))[0], "焦点与已装 · A 45%  目录 40–60%");
        // Different target or missing component. Do not infer common evidence.
        assert_eq!(paired_effects(&a[..1], &a[..1], None), [
            "焦点 · A 45%  目录 40–60%", "已装 · A 45%  目录 40–60%",
        ]);
        assert_eq!(paired_effects(&[], &b[..1], Some(&guide)), ["已装 · A 52%  目录 40–60%"]);
    }

    pub(super) fn match_rows(view: AffixView, target: &GearAffixes, lines: &[Line], height: usize) -> AffixView {
        let vocabulary = AffixVocabulary::new(target.labels.iter().map(String::as_str));
        match_core_rows(view, target, &vocabulary, lines, &empty_job(height))
    }

    pub(super) fn target(slot: &str, name: &str, labels: &[&str]) -> GearAffixes {
        GearAffixes {
            slot: slot.into(),
            item_power: None, effects: None,
            name: name.into(),
            labels: labels.iter().map(|label| (*label).into()).collect(),
            unresolved: 0,
        }
    }

    #[test]
    fn cancelled_replies_retire_without_another_equipment_frame() {
        let mut scanner = AffixScanner::new(Path::new(""), false);
        let (reply, responses) = mpsc::channel();
        scanner.response = responses;
        scanner.in_flight = Some((0, 2));
        scanner.queued_equipped = Some(3);
        scanner.clear();
        scanner.retire_cancelled();
        assert_eq!(scanner.in_flight, Some((0, 2)));
        for (card, generation) in [(0,2),(1,3)] {
            reply.send(ScanReply {fresh: None, card, generation, outcome: Err(AffixIssue::NoTarget),
                pixels: vec![], timing: None}).unwrap();
            scanner.retire_cancelled();
            assert_eq!(scanner.in_flight, if card == 0 { Some((1,3)) } else { None });
            assert!(scanner.cards.iter().all(|track| track.issue.is_none()));
        }
        assert!(scanner.queued_equipped.is_none());
        assert_eq!(scanner.scans_started(), 0);
    }

    #[test]
    fn one_confirmed_comparison_can_wait_for_focus_and_both_expire_together_on_clear() {
        let mut scanner = AffixScanner::new(Path::new(""), false);
        let (tx, rx) = mpsc::sync_channel(2);
        let (reply, responses) = mpsc::channel();
        scanner.request = tx;
        scanner.response = responses;
        let targets = [target("胸甲", "测试", &["生命上限"])];
        let mut image = image::open("../../test/fixtures/blacksmith-compare.jpg").unwrap().into_rgba8();
        for pixel in image.pixels_mut() { pixel.0.swap(0, 2); }
        let tick = |scanner: &mut AffixScanner, fresh| {
            scanner.update(image.as_raw(), (1024, 576), &targets, true, 925, fresh, None)
        };
        assert!(!tick(&mut scanner, true));
        assert!(matches!(rx.try_recv(), Ok(ScanRequest::Prepare)));
        for track in &mut scanner.cards {
            track.opening.as_mut().unwrap().first_seen -= Duration::from_millis(30);
        }
        assert!(!tick(&mut scanner, true));
        let ScanRequest::Read(first, _) = rx.try_recv().unwrap() else { panic!() };
        assert_eq!(first.card, 0);
        assert!(!tick(&mut scanner, false));
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
        assert!(!tick(&mut scanner, true));
        let ScanRequest::Read(second, _) = rx.try_recv().unwrap() else { panic!() };
        assert_eq!(second.card, 1);
        assert_eq!(scanner.queued_equipped, Some(second.generation));
        assert_eq!(scanner.generations[0].load(Ordering::Relaxed), first.generation);
        assert_eq!(scanner.generations[1].load(Ordering::Relaxed), second.generation);
        assert!(!tick(&mut scanner, true));
        assert_eq!(scanner.scans_started(), 2);
        scanner.clear();
        assert_eq!(scanner.card_status(), [CardStatus::Absent; 2]);
        assert_ne!(scanner.generations[0].load(Ordering::Relaxed), first.generation);
        assert_ne!(scanner.generations[1].load(Ordering::Relaxed), second.generation);
        // Reopen the same two cards before either old reply is delivered.
        // Even identical pixels must not let an old failure through.
        assert!(!tick(&mut scanner, true));
        for job in [first, second] {
            reply.send(ScanReply {
                fresh: None,
                card: job.card, generation: job.generation, outcome: Err(AffixIssue::NoTarget),
                pixels: job.pixels, timing: None,
            }).unwrap();
        }
        for track in &mut scanner.cards {
            track.opening.as_mut().unwrap().first_seen -= Duration::from_millis(30);
        }
        for i in 0..2 {
            assert!(!tick(&mut scanner, true));
            assert_eq!(scanner.card_status(), [CardStatus::Reading; 2]);
            assert!(scanner.cards.iter().all(|track| track.issue.is_none()));
            let ScanRequest::Read(job, _) = rx.try_recv().unwrap() else { panic!() };
            assert_eq!(job.card, i);
            assert_eq!(job.generation, scanner.cards[i].generation);
        }
        assert_eq!(scanner.scans_started(), 4);
    }

    #[test]
    fn prepare_only_once_on_a_fresh_equipment_page_with_targets() {
        let mut scanner = AffixScanner::new(Path::new(""), false);
        let (tx, rx) = mpsc::sync_channel(2);
        scanner.request = tx; // No model, no assets required for this lifecycle test.
        let targets = [target("胸甲", "测试", &["生命上限"])];
        let frame = vec![0u8; 1024 * 576 * 4];
        let tick = |scanner: &mut AffixScanner, targets: &[GearAffixes], equipment, fresh| {
            scanner.update(&frame, (1024, 576), targets, equipment, 925, fresh, None)
        };
        assert!(!tick(&mut scanner, &[], true, true));
        assert!(!tick(&mut scanner, &targets, false, true));
        assert!(!tick(&mut scanner, &targets, true, false));
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
        assert!(!tick(&mut scanner, &targets, true, true));
        assert!(matches!(rx.try_recv(), Ok(ScanRequest::Prepare)));
        assert!(!tick(&mut scanner, &targets, true, true));
        scanner.clear();
        assert!(!tick(&mut scanner, &targets, true, true));
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
        assert_eq!(scanner.scans_started(), 0);
        assert_eq!(scanner.card_status(), [CardStatus::Absent; 2]);
    }

    #[test]
    #[ignore = "requires packaged onnxruntime.dll beside the test executable"]
    fn prepare_and_reenter_without_scanning_blank_frames() {
        let mut scanner = AffixScanner::new(Path::new("../../data"), true);
        let targets = [target("头盔", "路西昂之冠", &["点智力", "生命上限", "资源消耗减免"])];
        let mut image = image::open("../../test/fixtures/25cq-helm.png").unwrap().into_rgba8();
        for pixel in image.pixels_mut() { pixel.0.swap(0, 2); }
        let blank = vec![0u8; image.as_raw().len()];
        let size = (2560, 1600);
        for round in 1..=2 {
            scanner.update(&blank, size, &targets, true, 1930, true, None);
            assert_eq!(scanner.scans_started(), round - 1);
            assert_eq!(scanner.card_status(), [CardStatus::Absent; 2]);
            thread::sleep(Duration::from_millis(300));
            let start = Instant::now();
            let mut next = start;
            loop {
                let now = Instant::now();
                let fresh = now >= next;
                if fresh { next = now + Duration::from_millis(30); }
                scanner.update(image.as_raw(), size, &targets, true, 1930, fresh, Some(start));
                if let Some(trace) = scanner.take_scan_trace() {
                    let view = scanner.views()[0].unwrap();
                    assert_eq!(view.rows.len(), 3);
                    assert_eq!(view.slot, "头盔");
                    assert_eq!(trace["prewarm_ms"].is_number(), round == 1);
                    assert_eq!(trace["current_generation"], true);
                    assert_eq!(scanner.scans_started(), round);
                    println!("PREPARE round={round} ready_ms={:.3} prewarm={} init={} queue={} ocr={}",
                        start.elapsed().as_secs_f64() * 1000.0, trace["prewarm_ms"], trace["startup_ms"],
                        trace["queue_ms"], trace["ocr_ms"]);
                    break;
                }
                assert!(start.elapsed() < Duration::from_millis(1200), "{:?}", scanner.issue());
                thread::sleep(Duration::from_millis(2));
            }
            assert!(scanner.clear());
            assert!(scanner.views().iter().all(Option::is_none));
        }
    }

    #[test]
    fn affix_vocabulary_resolves_exact_and_single_character_ocr_errors() {
        let known = AffixVocabulary::new(["生命上限", "冷却时间缩减", "护甲值"].into_iter());
        assert_eq!(known.resolve("生命上限"), Some("生命上限"));
        assert_eq!(known.resolve("生命土限"), Some("生命上限"));
        assert_eq!(known.resolve("生命限"), Some("生命上限"));
        assert_eq!(known.resolve("冷却时间时缩减"), Some("冷却时间缩减"));
        assert_eq!(known.resolve("护甲直"), Some("护甲值"));
        assert_eq!(known.resolve("+5.1% 冷却 时、问 缩咸"), Some("冷却时间缩减"));
        assert_eq!(known.resolve("+1,215 生 命 · 上 限"), Some("生命上限"));
    }

    #[test]
    fn compressed_multipliers_require_a_number_and_unique_label() {
        let known = AffixVocabulary::new([
            "暴击伤害增倍", "易伤伤害增倍", "全伤害增倍", "物理伤害增倍", "暴击伤害",
        ].into_iter());
        for (text, expected) in [
            ("x23% 票击伤害增信 [13 - 25]%", "暴击伤害增倍"),
            ("×8.5% 攀击伤吉增倍", "暴击伤害增倍"),
            ("X45% 易伤伤套增倍", "易伤伤害增倍"),
            ("×19% 物理伤言增倍", "物理伤害增倍"),
            ("x12% 全伤害增借", "全伤害增倍"),
            ("+9% 暴击伤害", "暴击伤害"),
        ] {
            assert_eq!(known.resolve(text), Some(expected), "{text}");
        }
        for text in ["×19% 反击伤害增倍", "+19% 最击伤害增倍", "x19 最击伤害增倍",
                     "×% 最击伤害增倍", "19% 最击伤害增倍", "x19% 最击伤害", "x1..9% 最击伤害增倍",
                     "x19% 票击伤套增信", "x19% 物理伤害增幅", "x19% 暗影伤害增倍"] {
            assert_eq!(known.resolve(text), None, "{text}");
        }
        let overlap = AffixVocabulary::new(["暴击伤害增倍", "票击伤害增倍"].into_iter());
        assert_eq!(overlap.resolve("x23% 票击伤害增倍"), Some("票击伤害增倍"));
        assert_eq!(overlap.resolve("x23% 票击伤害增信"), None);
    }

    #[test]
    fn multiplier_icons_do_not_extend_matching_into_losses() {
        let targets = [target("手套", "冷月", &["暴击伤害增倍", "物理伤害增倍", "全伤害增倍"])];
        let lines = [("冷月的回声", 20), ("先祖传奇手套", 39), ("820 物品强度", 53),
                     ("I。×8.5% 攀击伤吉增倍", 87), ("小x23% 物理伤言增倍", 103),
                     ("获得×19% 全伤害增信", 119), ("装备时损失属性", 135), ("×19% 全伤害增信", 151)]
            .map(|(text, y)| Line {
                text: text.into(), rect: RectI { x: 15, y, w: 120, h: 11 },
                number_x: (y >= 53).then_some(15),
            });
        let view = match_tooltip(&lines, &targets, 576).unwrap().unwrap();
        let view = match_rows(view, &targets[0], &lines, 576);
        assert_eq!(view.stats, [(0, "暴击伤害增倍".into(), false), (1, "物理伤害增倍".into(), false)]);
        assert_eq!(view.missing, ["全伤害增倍"]);
    }

    #[test]
    fn affix_vocabulary_prefers_exact_competitors_and_rejects_ambiguity() {
        let known = AffixVocabulary::new(
            ["火焰伤害", "冰焰伤害", "火焰抗性", "护甲值", "力量", "近距离伤害"].into_iter(),
        );
        assert_eq!(known.resolve("冰焰伤害"), Some("冰焰伤害"));
        assert_eq!(known.resolve("火焰抗性"), Some("火焰抗性"));
        assert_eq!(known.resolve("光焰伤害"), None);
        assert_eq!(known.resolve("护甲力"), None);
        assert_eq!(known.resolve("增加药水容量"), None);
        assert_eq!(known.resolve("需要等级"), None);
        assert_eq!(known.resolve("远距离伤害"), None);
        assert_eq!(known.resolve("火焰总伤害"), None);
        assert_eq!(known.resolve("冰焰抗性"), None);

        let competing = AffixVocabulary::new(["冷却时间缩减", "冷却期间缩减"].into_iter());
        assert_eq!(competing.resolve("冷却间缩减"), None);
        assert_eq!(competing.resolve("冷却期间缩减"), Some("冷却期间缩减"));
        assert_eq!(competing.resolve("冷却时问增咸"), None);
    }

    #[test]
    fn wrapped_unique_requires_two_aligned_title_rows() {
        let make = |text: &str, x, y, w, h| Line {
            text: text.into(), rect: RectI { x, y, w, h },
            number_x: text.contains("强度").then_some(x),
        };
        let title = |top: &str, x, y, width, height, tail: &str, tail_width, kind: &str, slot: &str| {
            let lines = [
                make(top, x, y, width, height), make(tail, 1443, 171, tail_width, 36),
                make(kind, 1446, 218, 156, 28), make("900物品强度", 1446, 253, 151, 28),
            ];
            match_tooltip(&lines, &[target(slot, "任意", &[])], 1440).unwrap().unwrap().title
        };
        let name = "勇武的乔里茨的獠";
        let kind = "先祖暗金头盔";
        assert_eq!(title(name, 1444, 131, 287, 36, "牙盔", 154, kind, "头盔"), "勇武的乔里茨的獠牙盔");
        for (first, x, y, width, height) in [
            ("已装备", 1444, 131, 287, 36), ("先祖暗金头盔", 1444, 131, 287, 36),
            ("装备时损失属性", 1444, 131, 287, 36), ("+120点力量", 1444, 131, 287, 36),
            (name, 1544, 131, 287, 36), (name, 1444, 79, 287, 36),
            (name, 1444, 131, 287, 20), (name, 1444, 131, 112, 36),
        ] {
            assert_eq!(title(first, x, y, width, height, "牙盔", 154, kind, "头盔"), "牙盔");
        }
        assert_eq!(title(name, 1444, 131, 287, 36, "牙盔", 154, "稀有头盔", "头盔"), "牙盔");
        assert_eq!(title("飘忽威胁之厄运胸", 1444, 131, 288, 36, "甲", 36, "传奇胸甲", "胸甲"),
            "飘忽威胁之厄运胸甲");
        assert_eq!(title("引导之长者钉锤", 1444, 131, 293, 38, "荟", 31, "先祖传奇双手锤(钝击)", "双手锤"),
            "引导之长者钉锤");

        let mythic = "先祖 神话暗金护符";
        let amulet = |tail, width, kind| title("摩洛克的跳动之", 1444, 131, 250, 36, tail, width, kind, "护符");
        assert_eq!(amulet("焰·*", 72, mythic), "摩洛克的跳动之焰");
        assert_eq!(amulet("焰·", 72, mythic), "摩洛克的跳动之焰");
        for (tail, width, kind) in [("焰·*", 72, "传奇护符"), ("焰·*", 72, "暗金护符"),
            ("焰·*", 120, mythic), ("X·*", 72, mythic), ("焰", 72, mythic), ("焰*", 72, mythic)] {
            assert_eq!(amulet(tail, width, kind), tail);
        }

        let sword = |tail: &str, kind: &str, x, aspect: &str| {
            let lines = [
                make("元素命运之皇家骨", 1644, 215, 289, 40), make(tail, x, 256, 40, 39),
                make(kind, 1647, 304, 150, 31), make("850物品强度", 1648, 339, 154, 28),
            ];
            match_tooltip(&lines, &[target("剑", aspect, &[])], 1440).unwrap().unwrap().title
        };
        let aspect = "元素命运之威能";
        let kind = "传奇剑(劈砍)";
        assert_eq!(sword("剑", kind, 1644, aspect), "元素命运之皇家骨剑");
        for (tail, kind, x, aspect) in [("荟", kind, 1644, aspect), ("斧", kind, 1644, aspect),
            ("剑", "稀有剑", 1644, aspect), ("剑", kind, 1654, aspect), ("剑", kind, 1644, "重击威能")] {
            assert_eq!(sword(tail, kind, x, aspect), "元素命运之皇家骨");
        }
    }

    #[test]
    #[ignore = "requires packaged ORT and D4_IMPORT_EXPORT 25xA-5"]
    fn wrapped_unique_star_recovers_the_name_but_not_a_different_guide_effect() {
        let root = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let s: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(root.join("25xA-5.json")).unwrap()).unwrap();
        let build = s.build.with_item_power();
        let variant = &build.variants[s.variant];
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        scanner.set_build(&build, vec![]);
        for (file, title, power, guide, ys) in [
            ("we-amulet", "摩洛克的跳动之焰", 900, "赫马特之石", &[432, 575][..]),
            ("we-ring", "八重神像", 850, "丰饶符印", &[467]),
        ] {
            let path = format!("../../test/fixtures/gems/{file}.png");
            let mut image = image::open(path).unwrap().into_rgba8();
            for px in image.pixels_mut() { px.0.swap(0, 2); }
            scanner.clear();
            let start = Instant::now();
            loop {
                scanner.update(image.as_raw(), (2560, 1440), &variant.gear_affixes, true, 1992, true, None);
                if let [Some(v), None] = scanner.views() {
                    assert_eq!(v.title, title);
                    assert_eq!(v.item_power().unwrap().0, power);
                    assert_eq!(variant.gear_affixes[v.target_index].name, guide);
                    assert_eq!((v.stats.len(), v.rows.len()), (ys.len(), ys.len()));
                    for &y in ys {
                        assert_eq!(v.rows.iter().filter(|r| (r.y..r.y + r.h).contains(&y)).count(), 1);
                    }
                    assert!(v.effect_details[0].starts_with(&format!("目标 {guide} ")));
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(10), "{file} {:?}", scanner.card_status());
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    }

    #[test]
    #[ignore = "requires packaged ORT and a 25BM-5 desktop session containing variant 3"]
    fn wrapped_unique_real_card_matches_only_its_own_effect() {
        let root = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let s: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(root.join("25BM-5.json")).unwrap()).unwrap();
        let b = s.build.with_item_power();
        let mut image = image::open("../../test/fixtures/equipment/eternal-helm.png").unwrap().into_rgba8();
        for px in image.pixels_mut() { px.0.swap(0, 2); }
        let size = (2560, 1440);
        let crop = CardLocator::default().find::<false>(image.as_raw(), size, 1992).unwrap().hovered;
        let mut job = empty_job(size.1);
        job.crop = crop;
        for y in crop.y..crop.y + crop.h {
            let i = (y as usize * size.0 + crop.x as usize) * 4;
            job.pixels.extend_from_slice(&image.as_raw()[i..i + 4 * crop.w as usize]);
        }
        let mut ocr = OcrWorker::start(Path::new("../../data/assets/ocr")).unwrap();
        for variant in [s.variant, 2] {
            job.targets = b.variants[variant].gear_affixes.clone();
            let input = ocr.read_crop(crop, size.1, &job.pixels, true).unwrap();
            let out = finish_scan(&job, input).unwrap().unwrap();
            let v = &out.views[0];
            assert_eq!(v.title, "勇武的乔里茨的獠牙盔");
            assert_eq!(v.item_power().unwrap().0, 900);
            assert!(out.stamp.matches(image.as_raw(), size, (0, 0)));
            let mut hidden = image.as_raw().to_vec();
            for y in 131..167 {
                hidden[(y * size.0 + 1444) * 4..(y * size.0 + 1731) * 4].fill(0);
            }
            assert!(!out.stamp.matches(&hidden, size, (0, 0)));
            if variant == 2 {
                assert_eq!(v.effect_details[0], "勇武的乔里茨的獠牙盔 47%  目录 40–50%");
                assert_eq!((v.stats.len(), v.rows.len()), (2, 7));
                for (row, y) in v.rows.iter().zip([610, 640, 673, 704, 733]) {
                    assert!(row.y <= y && y < row.y + row.h);
                    assert!(row.y + row.h <= 754);
                }
            } else {
                assert_eq!((v.stats.len(), v.rows.len()), (4, 4));
                assert!(v.rows.iter().all(|r| r.y + r.h <= 595));
            }
        }
    }

    #[test]
    #[ignore = "requires packaged ORT and the six variants of D4_IMPORT_EXPORT 25BM"]
    fn mythic_sword_range_needs_the_equipped_title_grade_and_cost() {
        let root = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let s: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(root.join("25BM-2.json")).unwrap()).unwrap();
        let build = s.build.with_item_power();
        let mut image = image::open("../../test/fixtures/equipment/eternal-flail.png").unwrap().into_rgba8();
        for px in image.pixels_mut() { px.0.swap(0, 2); }
        let size = (2560, 1440);
        let crop = CardLocator::default().find::<false>(image.as_raw(), size, 1783).unwrap().equipped.unwrap();
        let mut job = empty_job(size.1);
        job.card = 1;
        job.crop = crop;
        for y in crop.y..crop.y + crop.h {
            let i = (y as usize * size.0 + crop.x as usize) * 4;
            job.pixels.extend_from_slice(&image.as_raw()[i..i + 4 * crop.w as usize]);
        }
        let mut ocr = OcrWorker::start(Path::new("../../data/assets/ocr")).unwrap();
        let raw = ocr.read_crop(crop, size.1, &job.pixels, true).unwrap().unwrap();
        let rows = serde_json::to_value(&raw.lines).unwrap();
        assert_eq!(build.variants.len(), 6);
        for (i, variant) in build.variants.iter().enumerate() {
            job.targets = variant.gear_affixes.clone();
            let lines = serde_json::from_value(rows.clone()).unwrap();
            let out = finish_scan(&job, Some(OcrResponse { lines, timing: None })).unwrap().unwrap();
            assert!(out.stamp.matches(image.as_raw(), size, (0, 0)));
            if i == 0 {
                let mut hidden = image.as_raw().to_vec();
                for y in 753..781 {
                    hidden[(y * size.0 + 753) * 4..(y * size.0 + 792) * 4].fill(0);
                }
                assert!(!out.stamp.matches(&hidden, size, (0, 0)));
                for (visible, wrong) in [("神话暗金", "暗金"), ("拉玛兰迪", "另一把剑"), ("损失7%", "损失6%")] {
                    let mut lines: Vec<OcrLine> = serde_json::from_value(rows.clone()).unwrap();
                    let line = lines.iter_mut().find(|l| l.text.contains(visible)).unwrap();
                    line.text = line.text.replace(visible, wrong);
                    let bad = finish_scan(&job, Some(OcrResponse { lines, timing: None })).unwrap().unwrap();
                    assert!(!bad.views.is_empty());
                    assert!(bad.views.iter().flat_map(|v| &v.rows).all(|r| r.y < 660 || r.y >= 784));
                }
            }
            let mut matches = 0;
            for v in &out.views {
                let (slot, item) = variant.gear_source(v.target_index).unwrap();
                let hit = slot == "13" && i < 4;
                if hit {
                    assert_eq!(item["mythic"], true);
                    assert_eq!(item["key"], "1HSword_Unique_Barb_101");
                    assert_eq!(v.effect_details[0], "拉玛兰迪的杰作 0.65%  卡面 [0.46-0.65]%  目录 0.35–0.50%");
                    matches += 1;
                }
                for y in [677, 707, 737, 767] {
                    let painted = v.rows.iter().filter(|r| (r.y..r.y + r.h).contains(&y)).count();
                    assert_eq!(painted, usize::from(hit), "{i} {slot} {y}");
                }
            }
            assert_eq!(matches, usize::from(i < 4));
            println!("25BM/{} equipped sword effects={matches}", i + 1);
        }
    }

    #[test]
    fn compressed_weapon_headings_keep_the_slot_and_matching_body() {
        // Generated low-resolution headers. Both the rarity prefix and the
        // separator can vary independently of the equipment type.
        let targets = [
            target("剑", "夜色", &["点力量"]),
            target("双手剑", "长夜", &["点力量"]),
            target("双手锤", "晨风", &["点力量"]),
        ];
        for (heading, expected) in [
            ("先祖 神话暗全剑(劈砍)", 0),
            ("先祖晗金剑（劈砍）", 0),
            ("神话单金剑【劈砍】", 0),
            ("先祖传奇单手剑劈砍", 0),
            ("先祖传寄双手剑劈砍", 1),
            ("先祖传奇双手钉锤钝击", 2),
        ] {
            let lines = [("冷月的回声", 20), (heading, 39), ("820 物品强度", 53),
                         ("+146 点力量 [100 - 150]", 106), ("需要等级 55", 152)]
                .map(|(text, y)| Line {
                    text: text.into(),
                    rect: RectI { x: 15, y, w: 120, h: 11 },
                    number_x: (y >= 53).then_some(15),
                });
            let view = match_tooltip(&lines, &targets, 576).unwrap().unwrap();
            assert_eq!(view.target_index, expected, "{heading}");
            let view = match_rows(view, &targets[expected], &lines, 576);
            assert!(view.weapon_type.as_ref().unwrap().matched());
            assert_eq!(view.rows.len(), 2);
            assert_eq!(view.stats, [(1, "点力量".to_owned(), false)]);
        }
    }

    #[test]
    fn ambiguous_type_is_unknown_and_a_known_wrong_slot_wins_over_the_title() {
        let sword = [target("剑", "冷月", &[])];
        for heading in ["先祖神话暗金刮", "先祖传奇双手钉", "先祖未知剑", "先祖暗金单手双手剑"] {
            assert_eq!(target_choices(heading, "冷月", &sword), Err(AffixIssue::ReadFailed));
        }
        for heading in ["先祖暗全双手剑", "先祖传奇剑刃戟", "传奇双手钉锤钝击"] {
            assert_eq!(target_choices(heading, "冷月", &sword), Err(AffixIssue::NoTarget));
        }
        let gloves = [target("手套", "冰霜手套", &[])];
        assert_eq!(target_choices("稀有胸甲", "冰霜手套", &gloves), Err(AffixIssue::NoTarget));
    }

    #[test]
    fn matches_single_hand_and_focus_targets_by_equipment_slot() {
        let targets = [
            target("锤", "威势威能", &["点意力"]),
            target("法器", "无底暗渊之威能", &["全伤害增倍"]),
        ];
        assert_eq!(target_choices("暗金剑", "挽歌", &targets), Ok(vec![0]));
        assert_eq!(
            target_choices("先祖神话暗金聚能器", "炼狱邪胎", &targets),
            Ok(vec![1])
        );
        assert_eq!(
            target_choices("礻且申话暗金聚能器", "炼狱邪胎", &targets),
            Ok(vec![1])
        );
        assert_eq!(target_choices("先祖神话聚能器", "炼狱邪胎", &targets), Ok(vec![1]));
        assert_eq!(target_choices("先祖传奇魔杖", "某魔杖", &targets), Ok(vec![0]));
        assert_eq!(
            target_choices("先祖传奇双手钉锤", "某双手锤", &targets),
            Err(AffixIssue::NoTarget)
        );
    }

    #[test]
    fn aspect_names_prefer_matching_game_title_prefixes() {
        let targets = [
            target("剑", "路西昂之冠", &[]),
            target("剑", "主宰的威能", &[]),
            target("剑", "诅咒之触之威能", &[]),
            target("剑", "重击威能", &[]),
        ];
        for (title, index) in [("主宰长剑", 1), ("诅咒之触的长剑", 2), ("重击战刃", 3),
            ("古老的主宰长剑", 0), ("路西昂之冠", 0)] {
            assert_eq!(target_choices("传奇剑", title, &targets).unwrap()[0], index);
        }
        assert_eq!(aspect_prefix("路西昂之冠"), None);
        assert_eq!(aspect_prefix("的威能"), None);
    }

    #[test]
    fn keeps_equivalent_weapon_slots_separate() {
        let mut targets = [
            target("剑", "左剑", &["生命上限"]),
            target("剑", "右剑", &["点意力"]),
        ];
        assert_eq!(
            target_choices("暗金剑", "未装备剑", &targets),
            Ok(vec![0, 1])
        );
        assert_eq!(target_choices("暗金剑", "右剑", &targets), Ok(vec![1, 0]));
        targets[1].name = targets[0].name.clone();
        assert_eq!(
            target_choices("暗金剑", "左剑", &targets),
            Ok(vec![0, 1])
        );
    }

    #[test]
    fn cycles_cached_ring_rows_on_both_cards_without_a_new_scan() {
        let job = ScanJob {
            card: 0, generation: 0, crop: RectI { x: 0, y: 0, w: 350, h: 210 },
            height: 1152, pixels: vec![32; 350 * 210 * 4], timing: None,
            core: Vec::new(),
            vocabulary: Arc::default(),
            targets: vec![
                GearAffixes { item_power: Some(850), ..target("戒指一", "左戒", &["力量"]) },
                GearAffixes { item_power: Some(900), ..target("戒指二", "右戒", &["生命上限", "护甲值"]) },
            ],
        };
        let lines = [("测试戒指", 10), ("先祖传奇戒指", 42), ("900 物品强度", 70),
            ("+20力量", 100), ("+30生命上限", 125), ("需要等级", 155)]
            .map(|(text, y)| OcrLine { text: text.into(), x: 24, y, w: 112, h: 18 }).into_iter().collect();
        let result = finish_scan(&job, Some(OcrResponse { lines, timing: None })).unwrap().unwrap();
        let mut scanner = AffixScanner::new(Path::new("."), false);
        scanner.cards[1].views = result.views.clone();
        scanner.cards[1].views.reverse();
        scanner.cards[0].views = result.views;
        for expected in [0, 1, 0] {
            assert_eq!(scanner.card_status(), [
                CardStatus::Matched { hits: 1, total: expected + 1, uncertain: false }; 2
            ]);
            for view in scanner.views().into_iter().flatten() {
                assert_eq!(view.target_index, expected);
                assert_eq!(view.rows[0].y, [98, 123][expected]);
                assert_eq!(view.item_power(), Some((900, [850, 900][expected])));
                assert_eq!(view.power_matches(), expected == 1);
            }
            assert!(scanner.cycle_comparison());
        }
        scanner.clear();
        assert!(!scanner.cycle_comparison());
        assert_eq!(scanner.scans_started(), 0);
    }

    fn chest_scan(crop: RectI, gear: GearAffixes, core: &[&str], body: &[&str]) -> ScanResult {
        let job = ScanJob {
            crop, pixels: vec![32; (crop.w * crop.h * 4) as usize],
            core: core.iter().map(|s| s.to_string()).collect(),
            targets: vec![gear],
            vocabulary: Arc::new(AffixVocabulary::new(["力量", "护甲值", "生命上限"].into_iter())),
            ..empty_job(1440)
        };
        let lines = ["测试胸甲", "先祖传奇胸甲", "900 物品强度"].into_iter()
            .chain(body.iter().copied()).enumerate().map(|(i, text)| OcrLine {
                text: text.into(), x: 32, y: 20 + i as i32 * 32, w: 180, h: 24,
            }).collect();
        finish_scan(&job, Some(OcrResponse { lines, timing: None })).unwrap().unwrap()
    }

    fn fury_scan(targets: Vec<GearAffixes>, slot: &str, card: usize) -> Vec<AffixView> {
        let crop = RectI { x: 0, y: 0, w: 470, h: 320 };
        let job = ScanJob {
            card, crop, pixels: vec![32; (crop.w * crop.h * 4) as usize],
            core: vec!["怒气回复".into()], targets,
            ..empty_job(1440)
        };
        let lines = [format!("测试{slot}"), format!("先祖传奇{slot}"), "900 物品强度".into(),
            "+3 怒气回复".into(), "+123 生命上限".into(), "需要等级 60".into()]
            .into_iter().enumerate().map(|(i, text)| OcrLine {
                text, x: 32, y: 20 + i as i32 * 32, w: 180, h: 24,
            }).collect();
        finish_scan(&job, Some(OcrResponse { lines, timing: None })).unwrap().unwrap().views
    }

    #[test]
    fn core_requires_current_slot_target_on_both_cards() {
        let gear = vec![
            target("裤子", "任意", &["怒气回复"]),
            target("靴子", "任意", &["怒气回复"]),
            target("胸甲", "任意", &["生命上限"]),
            target("头盔", "任意", &[]),
            target("戒指一", "任意", &["生命上限"]),
            target("戒指二", "任意", &["怒气回复"]),
        ];
        for card in 0..=1 {
            for slot in ["裤子", "靴子", "胸甲", "头盔", "戒指"] {
                let views = fury_scan(gear.clone(), slot, card);
                assert_eq!(views.len(), if slot == "戒指" { 2 } else { 1 });
                for view in views {
                    let expected = match gear[view.target_index].slot.as_str() {
                        "裤子" | "靴子" | "戒指二" => vec![(0, "怒气回复".into(), true)],
                        "胸甲" | "戒指一" => vec![(0, "生命上限".into(), false)],
                        "头盔" => vec![],
                        _ => unreachable!(),
                    };
                    assert_eq!(view.stats, expected, "{slot} card {card}");
                    assert_eq!(view.rows.len(), expected.len());
                }
            }
        }
    }

    #[test]
    #[ignore = "requires the six variants in D4_IMPORT_EXPORT/25BM-5.json"]
    fn fury_core_follows_exported_variant() {
        let root = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let selection: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(root.join("25BM-5.json")).unwrap()).unwrap();
        assert_eq!(selection.build.variants.len(), 6);
        for (i, variant) in selection.build.variants.iter().enumerate() {
            for slot in ["头盔", "胸甲", "手套", "裤子", "靴子", "护符"] {
                let expected = match slot {
                    "裤子" => true,
                    "靴子" => i != 3,
                    "胸甲" => matches!(i, 1 | 2 | 4),
                    _ => false,
                };
                for card in 0..=1 {
                    let views = fury_scan(variant.gear_affixes.clone(), slot, card);
                    assert_eq!(views.len(), 1, "{i} {slot}");
                    let stats = &views[0].stats;
                    assert_eq!(stats.iter().any(|(_, n, _)| n == "怒气回复"), expected, "{i} {slot}");
                    assert_eq!(stats.iter().filter(|(_, _, c)| *c).count(), usize::from(expected));
                }
            }
        }
    }

    #[test]
    #[ignore = "requires packaged ORT and D4_IMPORT_EXPORT/25BM-5.json"]
    fn fury_core_on_real_chest_pair_changes_with_variant() {
        let root = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let selection: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(root.join("25BM-5.json")).unwrap()).unwrap();
        let mut image = image::open("../../test/fixtures/equipment/chest-leg.png").unwrap().into_rgba8();
        for pixel in image.pixels_mut() { pixel.0.swap(0, 2); }
        let (w, h) = (image.width() as usize, image.height() as usize);
        let cards = CardLocator::default().find::<false>(&image, (w, h), 1945).unwrap();
        let mut ocr = OcrWorker::start(Path::new("../../data/assets/ocr")).unwrap();
        for (card, crop) in [cards.hovered, cards.equipped.unwrap()].into_iter().enumerate() {
            let mut job = ScanJob { card, crop, core: vec!["怒气回复".into()], ..empty_job(h) };
            for y in crop.y..crop.y + crop.h {
                let start = (y as usize * w + crop.x as usize) * 4;
                job.pixels.extend_from_slice(&image.as_raw()[start..start + crop.w as usize * 4]);
            }
            let raw = ocr.read_crop(crop, h, &job.pixels, true).unwrap().unwrap();
            for (i, variant) in selection.build.variants.iter().enumerate() {
                job.targets = variant.gear_affixes.clone();
                let response = OcrResponse { lines: raw.lines.clone(), timing: None };
                let result = finish_scan(&job, Some(response)).unwrap().unwrap();
                let view = &result.views[0];
                assert_eq!(job.targets[view.target_index].slot, "胸甲");
                let fury = view.stats.iter().find(|(_, name, _)| name == "怒气回复");
                assert_eq!(fury.map(|(_, _, core)| *core), matches!(i, 1 | 2 | 4).then_some(true),
                    "card={card} variant={i} stats={:?}", view.stats);
            }
        }
    }

    #[test]
    fn item_power_needs_its_own_label_and_is_never_an_affix_or_threshold() {
        assert_eq!(read_item_power(" 850 物品强度 "), Some(850));
        for invalid in ["900 物品度", "900 护甲值", "物品强度", "900/850 物品强度",
            "9 00 物品强度", "900物品强度+25", "+900物品强度", "0物品强度"] {
            assert_eq!(read_item_power(invalid), None, "{invalid}");
        }
        let scan = |power| {
            let crop = RectI { x: 0, y: 0, w: 470, h: 320 };
            let gear = GearAffixes { item_power: power, ..target("胸甲", "任意", &[]) };
            chest_scan(crop, gear, &[], &["1,000 护甲值", "需要等级 60"]).views.remove(0)
        };
        let legacy = scan(None);
        assert_eq!(legacy.item_power(), None);
        assert_eq!(legacy.power_marker(1.25), None);
        for power in [850, 901] {
            let v = scan(Some(power));
            assert_eq!(v.item_power(), Some((900, power)));
            assert_eq!(v.power_marker(1.25), None);
        }
        let mut view = scan(Some(900));
        assert_eq!(view.status(), CardStatus::MarkedOnly);
        assert!(view.rows.is_empty() && view.stats.is_empty() && view.total == 0);
        let stripe = view.power_marker(1.25).unwrap();
        assert!(stripe.x + stripe.w < 32 && stripe.y >= 84 && stripe.y + stripe.h <= 108);
        view.translate((47, 51));
        assert_eq!(view.power_marker(1.25), Some(translated(stripe, (47, 51))));
    }

    #[test]
    fn one_row_shared_by_core_and_build_gets_one_core_mark_per_occurrence() {
        let scan = |body: &[&str]| {
            let crop = RectI { x: 0, y: 0, w: 470, h: 320 };
            let gear = target("胸甲", "任意", &["护甲值", "护甲值（回火）", "生命上限"]);
            chest_scan(crop, gear, &["护甲值", "护甲值（回火）"], body).views.remove(0)
        };
        let one = scan(&["+1531 护甲值", "+1813 生命上限", "需要等级 60"]);
        assert_eq!(one.rows.len(), 2);
        assert_eq!(one.stats, [(0, "护甲值".into(), true), (1, "生命上限".into(), false)]);
        assert_eq!(one.status(), CardStatus::Matched { hits: 2, total: 3, uncertain: false });
        assert!(one.missing_is_known());
        assert_eq!(one.missing, ["护甲值（回火）"]);

        let two = scan(&["+1531 护甲值", "+1813 生命上限", "+2500 护甲值", "需要等级 60"]);
        assert_eq!(two.rows.len(), 3);
        assert_eq!(two.rows[..2], one.rows);
        assert!(two.rows[2].y > two.rows[1].y);
        assert_eq!(two.stats, [
            (0, "护甲值".into(), true), (1, "生命上限".into(), false), (2, "护甲值".into(), true),
        ]);
        assert_eq!(two.status(), CardStatus::Matched { hits: 3, total: 3, uncertain: false });
        assert!(two.missing_is_known() && two.missing.is_empty());
    }

    #[test]
    fn zero_hits_need_numeric_affix_evidence_footer_and_resolved_targets() {
        let crop = RectI { x: 0, y: 0, w: 470, h: 320 };
        let gear = target("胸甲", "任意", &["生命上限"]);
        let scan = |gear, core: &[&str], body: &[&str]| {
            chest_scan(crop, gear, core, body).views.remove(0)
        };
        for body in [
            &["需要等级 60"][..],
            &["2,805 护甲值", "装备时损失属性", "+123 生命上限"],
            &["已刻印：你的护甲值提高", "耐久度"],
            &["+12 未知属性", "需要等级 60"],
            &["+ 力量", "需要等级 60"],
            &["+15 力量"],
        ] {
            let view = scan(gear.clone(), &[], body);
            assert!(view.rows.is_empty() && view.stats.is_empty(), "{body:?}");
            assert_eq!(view.status(), CardStatus::Unknown, "{body:?}");
            assert!(!view.missing_is_known());
        }
        let body = ["+15 力量", "需要等级 60"];
        let no_match = scan(gear.clone(), &[], &body);
        assert!(no_match.rows.is_empty() && no_match.stats.is_empty());
        assert_eq!(no_match.missing, ["生命上限"]);
        assert!(no_match.missing_is_known());
        assert_eq!(no_match.status(), CardStatus::NoMatch);
        let core = scan(gear.clone(), &["力量"], &body);
        assert_eq!(core.status(), CardStatus::NoMatch);
        assert!(core.rows.is_empty() && core.stats.is_empty());
        assert_eq!(core.missing, ["生命上限"]);
        let empty = scan(target("胸甲", "任意", &[]), &[], &body);
        assert_eq!(empty.status(), CardStatus::NoTarget);
        assert!(!empty.missing_is_known());
        let cut = scan(gear.clone(), &[], &["+100 生命上限"]);
        assert_eq!(cut.status(), CardStatus::Matched { hits: 1, total: 1, uncertain: true });
        let partial = GearAffixes { unresolved: 1, ..gear };
        let unresolved = scan(partial.clone(), &[], &body);
        assert!(unresolved.rows.is_empty() && !unresolved.missing_is_known());
        assert_eq!(unresolved.status(), CardStatus::Unknown);
        let hit = scan(partial, &[], &["+100 生命上限", "需要等级 60"]);
        assert_eq!(hit.status(), CardStatus::Matched { hits: 1, total: 2, uncertain: true });
        assert!(!hit.missing_is_known());
    }

    #[test]
    fn core_edits_retire_both_cards_but_identical_refreshes_keep_them() {
        let build: BuildData = serde_json::from_value(serde_json::json!({
            "bd":"test","title":"test","variants":[
                {"name":"a","totalPoints":0,"nodes":[],"gearAffixes":[{"slot":"裤子","name":"任意","labels":["点力量"],"unresolved":0}]},
                {"name":"b","totalPoints":0,"nodes":[]}
            ]
        })).unwrap();
        let mut scanner = AffixScanner::new(Path::new("."), false);
        assert!(scanner.apply_selection(&build, 0, vec![], true));
        let vocabulary = scanner.vocabulary.clone();
        assert_eq!(vocabulary.sockets.len(), 1);
        let size = (1024, 576);
        let frame = vec![32; size.0 * size.1 * 4];
        let now = Instant::now();
        for (i, track) in scanner.cards.iter_mut().enumerate() {
            let bounds = RectI { x: 30 + i as i32 * 410, y: 20, w: 350, h: 210 };
            track.observe(&frame, size, Some(bounds), false, now);
        }
        let generation = scanner.cards.each_ref().map(|track| track.generation);
        scanner.in_flight = Some((0, generation[0]));
        scanner.queued_equipped = Some(generation[1]);
        scanner.publish_generations();
        assert!(!scanner.apply_selection(&build, 0, vec![], false));
        assert!(Arc::ptr_eq(&vocabulary, &scanner.vocabulary));
        assert_eq!(scanner.card_status(), [CardStatus::Reading; 2]);
        assert_eq!(scanner.cards.each_ref().map(|track| track.generation), generation);
        assert_eq!(scanner.queued_equipped, Some(generation[1]));
        let core = vec!["点力量".to_owned()];
        assert!(scanner.apply_selection(&build, 0, core.clone(), false));
        assert_eq!(scanner.vocabulary.sockets.len(), 1);
        assert!(!scanner.apply_selection(&build, 0, core.clone(), false));
        assert_eq!(scanner.card_status(), [CardStatus::Absent; 2]);
        for (i, old) in generation.into_iter().enumerate() {
            assert_ne!(scanner.generations[i].load(Ordering::Relaxed), old);
        }
        assert_eq!(scanner.scans_started(), 0);
        assert!(scanner.apply_selection(&build, 1, core.clone(), true));
        assert!(scanner.vocabulary.sockets.is_empty());
        assert!(scanner.apply_selection(&build, 0, core, true));
        assert_eq!(scanner.vocabulary.sockets.len(), 1);
    }

    #[test]
    fn comparison_reports_each_card_as_its_scan_finishes_and_withdraws_it_on_loss() {
        // Run 1, step 1 in equipment-live-runs.jsonl. Reuse crop bounds and reply
        // order with synthetic OCR lines, including the focused card's zero hits.
        let focus = RectI { x: 1425, y: 300, w: 543, h: 1117 };
        let worn = RectI { x: 877, y: 210, w: 551, h: 855 };
        let size = (2048, 1440);
        let frame = vec![32; size.0 * size.1 * 4];
        let gear = target("胸甲", "任意", &["生命上限", "护甲值"]);
        let mut scanner = AffixScanner::new(Path::new("."), false);
        let now = Instant::now();
        assert_eq!(scanner.card_status(), [CardStatus::Absent; 2]);
        for (track, bounds) in scanner.cards.iter_mut().zip([focus, worn]) {
            track.observe(&frame, size, Some(bounds), false, now);
        }
        assert_eq!(scanner.card_status(), [CardStatus::Reading; 2]);
        assert_eq!(scanner.card_bounds(), [Some(focus), Some(worn)]);
        let first = chest_scan(focus, gear.clone(), &[], &["+15 力量", "需要等级 60"]);
        assert!(scanner.cards[0].apply_scan(Ok(Some(first)), &frame, size, now));
        assert_eq!(scanner.card_status(), [CardStatus::NoMatch, CardStatus::Reading]);
        let next = chest_scan(worn, gear, &[], &["+100 生命上限", "+215 护甲值", "耐久度"]);
        assert!(scanner.cards[1].apply_scan(Ok(Some(next)), &frame, size, now));
        let matched = CardStatus::Matched { hits: 2, total: 2, uncertain: false };
        assert_eq!(scanner.card_status(), [CardStatus::NoMatch, matched]);
        assert_eq!(scanner.card_bounds(), [Some(focus), Some(worn)]);
        scanner.cards[0].observe(&frame, size, None, false, now);
        assert_eq!(scanner.card_status(), [CardStatus::Absent, matched]);
        assert_eq!(scanner.card_bounds(), [None, Some(worn)]);
        scanner.cards[0].observe(&frame, size, Some(focus), false, now);
        let wrong = chest_scan(focus, target("头盔", "任意", &["力量"]), &[], &[]);
        assert!(scanner.cards[0].apply_scan(Ok(Some(wrong)), &frame, size, now));
        assert_eq!(scanner.card_status(), [CardStatus::NoTarget, matched]);
        assert_eq!(scanner.issue(), Some(AffixIssue::NoTarget));
        scanner.clear();
        assert_eq!(scanner.card_status(), [CardStatus::Absent; 2]);
        assert_eq!(scanner.card_bounds(), [None; 2]);
    }

    #[test]
    fn one_tick_applies_both_ready_cards_and_preserves_trace_order() {
        let size = (2048, 1440);
        let frame = vec![32; size.0 * size.1 * 4];
        let gear = target("胸甲", "任意", &["生命上限"]);
        let mut scanner = AffixScanner::new(Path::new("."), true);
        let (reply, response) = mpsc::channel();
        scanner.response = response;
        let now = Instant::now();
        for (card, x) in [1425, 877].into_iter().enumerate() {
            let bounds = RectI { x, y: 300, w: 543, h: 1117 };
            let track = &mut scanner.cards[card];
            track.observe(&frame, size, Some(bounds), false, now);
            let scan = chest_scan(bounds, gear.clone(), &[], &["+100 生命上限", "耐久度"]);
            reply.send(ScanReply {
                fresh: None,
                card, generation: track.generation, pixels: Vec::new(), outcome: Ok(Some(scan)),
                timing: Some((now, serde_json::json!({"card":card}))),
            }).unwrap();
        }
        scanner.in_flight = Some((0, scanner.cards[0].generation));
        scanner.queued_equipped = Some(scanner.cards[1].generation);
        assert!(scanner.update(&frame, size, &[gear], true, 1990, false, None));
        assert!(scanner.in_flight.is_none() && scanner.queued_equipped.is_none());
        assert!(scanner.views().iter().all(Option::is_some));
        for card in 0..2 {
            let trace = scanner.take_scan_trace().unwrap();
            assert_eq!(trace["card"], card);
            assert_eq!(trace["changed"], true);
        }
        assert!(scanner.take_scan_trace().is_none());
    }

    #[test]
    fn exhausted_retries_stop_reading_even_after_a_stamp_rejection() {
        let size = (600, 360);
        let frame = vec![32; size.0 * size.1 * 4];
        let bounds = RectI { x: 0, y: 0, w: 470, h: 320 };
        let now = Instant::now();
        let mut scanner = AffixScanner::new(Path::new("."), false);
        for track in &mut scanner.cards {
            track.observe(&frame, size, Some(bounds), false, now);
            track.opening.as_mut().unwrap().attempts = 1;
            assert!(!track.apply_scan(Err(AffixIssue::ReadFailed), &frame, size, now));
        }
        assert_eq!(scanner.card_status(), [CardStatus::Reading; 2]);
        for track in &mut scanner.cards {
            track.opening.as_mut().unwrap().attempts = MAX_ATTEMPTS;
        }
        assert!(scanner.cards[0].apply_scan(Err(AffixIssue::ReadFailed), &frame, size, now));
        scanner.in_flight = Some((1, scanner.cards[1].generation));
        assert_eq!(scanner.card_status(), [CardStatus::Unknown, CardStatus::Reading]);
        let rejected = ScanResult {
            stamp: TextStamp { source: bounds, regions: Vec::new() },
            views: Vec::new(), issue: Some(AffixIssue::NoTarget),
        };
        scanner.in_flight = None;
        assert!(!scanner.cards[1].apply_scan(Ok(Some(rejected)), &frame, size, now));
        assert!(scanner.cards[1].issue.is_none());
        assert_eq!(scanner.card_status(), [CardStatus::Unknown; 2]);
        scanner.cards[1].observe(&frame, size, None, false, now);
        assert_eq!(scanner.card_status(), [CardStatus::Unknown, CardStatus::Absent]);
        assert_eq!(scanner.card_bounds(), [Some(bounds), None]);
    }

    #[test]
    fn reports_an_issue_only_when_there_is_equipment_tooltip_evidence() {
        let lines =
            [("试炼戒指", 10), ("先祖传奇戒指", 42), ("850 物品强度", 70)].map(|(text, y)| Line {
                text: text.into(),
                rect: RectI {
                    x: 100,
                    y,
                    w: 140,
                    h: 20,
                },
                number_x: (y == 70).then_some(100),
            });
        let targets = [
            target("戒指一", "左戒指", &[]),
            target("戒指二", "右戒指", &[]),
        ];
        assert!(matches!(
            match_tooltip(&lines[..1], &targets, 1152),
            Ok(None)
        ));
        assert!(matches!(
            match_tooltip(&lines[2..], &targets, 1152),
            Err((AffixIssue::ReadFailed, _))
        ));
        assert_eq!(match_tooltip(&lines, &targets, 1152).unwrap().unwrap().choices, vec![0, 1]);
        assert!(matches!(
            match_tooltip(&lines, &[], 1152),
            Err((AffixIssue::NoTarget, _))
        ));
    }

    #[test]
    fn marks_matching_weapon_type_even_without_ordinary_affixes() {
        let samples = [
            ("食尸鬼军团", 10),
            ("★", 42),
            ("稀有双手钉锤", 80),
            ("850 物品强度", 108),
        ];
        let lines = samples.map(|(text, y)| Line {
            text: text.into(),
            rect: RectI {
                x: 100,
                y,
                w: 140,
                h: 20,
            },
            number_x: (y == 108).then_some(100),
        });
        let targets = [target("双手锤", "威势威能", &[])];
        let view = match_tooltip(&lines, &targets, 1152).unwrap().unwrap();
        let view = match_rows(view, &targets[0], &lines, 1152);
        assert_eq!(view.title, "食尸鬼军团");
        assert_eq!(view.slot, "双手钉锤");
        assert_eq!(view.status(), CardStatus::MarkedOnly);
        assert!(view.weapon_type.unwrap().matched());
        assert_eq!(view.total, 0);
        assert_eq!(view.rows, [mark_row(100, lines[2].rect, 1152)]);
    }

    #[test]
    fn different_weapon_type_still_matches_ordinary_affixes_in_the_same_slot() {
        let samples = [
            ("挽歌", 10, 100, None),
            ("暗金剑", 42, 100, None),
            ("850 物品强度", 70, 100, Some(100)),
            ("+177 点意力", 105, 125, Some(125)),
        ];
        let lines = samples.map(|(text, y, x, number_x)| Line {
            text: text.into(),
            rect: RectI {
                x,
                y,
                w: 140,
                h: 20,
            },
            number_x,
        });
        let targets = [target("锤", "威势威能", &["点意力"])];
        let view = match_tooltip(&lines, &targets, 1152).unwrap().unwrap();
        let view = match_rows(view, &targets[0], &lines, 1152);
        let check = view.weapon_type.unwrap();
        assert_eq!((check.expected, check.actual), ("钉锤", "剑"));
        assert!(!check.matched());
        assert_eq!(view.rows, [mark_row(100, lines[3].rect, 1152)]);
    }

    #[test]
    fn inventory_jump_cancels_old_card_without_delaying_small_moves() {
        let start = Instant::now();
        let mut hover = BagHover::default();
        let cell = |x, y| rune_item::bag_cells((2560, 1440), x, Some(y)).next();
        assert!(!hover.moved(cell(2387, 1230), start));
        assert!(!hover.moved(cell(2391, 1235), start));
        assert!(hover.resume.is_none());
        assert!(hover.moved(cell(2462, 1016), start));
        assert!(!hover.moved(cell(2461, 1018), start + Duration::from_millis(35)));
        assert_eq!(hover.resume, Some(start + Duration::from_millis(70)));
        assert!(hover.moved(cell(2387, 1016), start + Duration::from_millis(80)));
    }

    #[test]
    fn frozen_bag_tooltip_cannot_reopen_on_the_next_cell_after_the_rail_delay() {
        let size = (2560, 1440);
        let mut frame = vec![32; size.0 * size.1 * 4];
        paint_rail_replay_text(&mut frame, size.0, 1700);
        let bounds = RectI { x: 1650, y: 191, w: 532, h: 1181 };
        let row = RectI { x: 1695, y: 296, w: 140, h: 24 };
        let mut scanner = AffixScanner::new(Path::new("."), false);
        scanner.set_inventory_y(1013);
        let start = Instant::now();
        let origin = rune_item::bag_cells(size, 2243, Some(1013)).next();
        let next = rune_item::bag_cells(size, 2462, Some(1013)).next();
        assert!(!scanner.bag_hover.moved(origin, start));
        assert!(scanner.bag_hover.accepts_frame(&frame, size, start));
        let track = &mut scanner.cards[0];
        track.observe(&frame, size, Some(bounds), false, start);
        let reply = rail_replay_result(&frame, size, bounds, row, "胸甲");
        assert!(track.apply_scan(reply, &frame, size, start));
        let targets = [target("胸甲", "测试", &["生命上限"])];
        assert!(!scanner.update(&frame, size, &targets, true, 2243, false, None));
        assert!(scanner.update(&frame, size, &targets, true, 2462, false, None));
        assert!(scanner.views()[0].is_none());
        let hover = &mut scanner.bag_hover;
        let resume = hover.resume.unwrap();
        let previous = hover.previous.clone();
        for ms in [30, 55, 82, 155] {
            assert!(!hover.accepts_frame(&frame, size, resume + Duration::from_millis(ms)));
        }
        let (x, y) = origin.unwrap();
        let paint_rim = |frame: &mut [u8], value| {
            for dx in -36_i32..=36 {
                for dy in -53_i32..=53 {
                    if dx.abs() == 36 || dy.abs() == 53 {
                        let i = ((y + dy) as usize * size.0 + (x + dx) as usize) * 4;
                        frame[i..i + 4].fill(value);
                    }
                }
            }
        };
        paint_rim(&mut frame, 235);
        assert!(!hover.accepts_frame(&frame, size, resume + Duration::from_secs(3)));
        paint_rim(&mut frame, 32);
        assert!(hover.accepts_frame(&frame, size, resume + Duration::from_secs(4)));
        hover.previous = previous.clone();
        // Even a brief disappearance inside the rail delay releases a duplicate.
        assert!(!hover.accepts_frame(&vec![32; frame.len()], size, resume - Duration::from_millis(10)));
        assert!(hover.accepts_frame(&frame, size, resume));
        hover.previous = previous;
        assert!(hover.moved(origin, resume));
        assert!(hover.accepts_frame(&frame, size, hover.resume.unwrap()));
        assert_ne!(origin, next);
    }

    #[test]
    fn opening_uses_fresh_stable_text_and_caps_attempts() {
        let bounds = RectI { x: 0, y: 0, w: 80, h: 100 };
        let size = (80, 100);
        let since = Instant::now();
        let mut frame = vec![30; size.0 * size.1 * 4];
        let mut card = OpeningCard::new(&frame, size, bounds, since);
        assert!(!card.can_scan(since));
        for y in [22, 38, 54] {
            for x in (10..44).step_by(3) {
                frame[(y * size.0 + x) * 4..][..3].fill(235);
            }
        }
        let seen = since + Duration::from_millis(16);
        card.observe(&frame, size, bounds, seen);
        assert!(!card.can_scan(seen));
        let stable = since + Duration::from_millis(32);
        card.observe(&frame, size, bounds, stable);
        assert!(card.can_scan(stable));
        card.attempts = 2;
        assert!(!card.can_scan(stable + Duration::from_secs(1)));
    }

    #[test]
    fn stationary_rails_ignore_stash_jitter_but_follow_a_new_slot() {
        let old = RectI { x: 735, y: 91, w: 536, h: 900 };
        let jitter = RectI { x: 720, w: 579, h: 920, ..old };
        assert_eq!(steady_rails(old, jitter, true, 1440), RectI { h: 920, ..old });
        assert_eq!(steady_rails(old, jitter, false, 1440), jitter);
        let other = RectI { x: 809, ..old };
        assert_eq!(steady_rails(old, other, true, 1440), other);
    }

    #[test]
    fn opening_keeps_a_verified_card_when_the_upper_rail_fragments() {
        let bounds = RectI { x: 1395, y: 285, w: 540, h: 896 };
        let size = (2048, 1440);
        let frame = vec![32; size.0 * size.1 * 4];
        let now = Instant::now();
        let mut opening = OpeningCard::new(&frame, size, bounds, now);
        assert!(opening.observe(&frame, size, RectI { y: 386, h: 795, ..bounds }, now));
        assert!(!opening.observe(&frame, size, translated(bounds, (0, 240)), now));
        assert!(!opening.observe(&frame, size, translated(bounds, (68, 101)), now));
    }

    fn paint_rail_replay_text(frame: &mut [u8], width: usize, left: usize) {
        for y in [301, 361, 411, 471, 531, 591] {
            for x in (left..left + 220).step_by(11) {
                for dy in 0..12 {
                    let i = ((y + dy) * width + x) * 4;
                    frame[i..i + 8].fill(235);
                }
            }
        }
    }

    fn rail_replay_result(
        frame: &[u8], size: (usize, usize), bounds: RectI, row: RectI, title: &str,
    ) -> ScanOutcome {
        let stamp = content_stamp(frame, size.0, size.1, row, size.1);
        let view = AffixView {
            slot: "手套".into(), title: title.into(), rows: vec![row],
            prism_rows: Vec::new(),
            stats: Vec::new(), weapon_type: None, missing: Vec::new(), unresolved: 0,
            rolls: Vec::new(),
            changes: Vec::new(),
            traits: traits::Observed::default(),
            effect_details: Vec::new(), rune_summary: None, talisman_summary: None,
            sockets: sockets::Hints::default(),
            power_line: None, power_target: None,
            total: 1, card: bounds, target_index: 0, choices: vec![0], kind_rect: row,
            title_rect: row, legendary: true, complete: true, has_affix_body: true, header: row,
        };
        Ok(Some(ScanResult {
            stamp: TextStamp { source: bounds, regions: vec![(row, stamp)] },
            views: vec![view], issue: None,
        }))
    }

    #[test]
    fn bag_preview_needs_a_fresh_matching_frame_before_delivery() {
        let size = (2560, 1440);
        let mut frame = vec![32; size.0 * size.1 * 4];
        paint_rail_replay_text(&mut frame, size.0, 1450);
        let bounds = RectI { x: 1402, y: 78, w: 533, h: 1065 };
        let row = RectI { x: 1444, y: 296, w: 140, h: 24 };
        let now = Instant::now();
        let later = now + Duration::from_millis(20);
        let start = || {
            let mut track = CardTrack::default();
            track.observe(&frame, size, Some(bounds), false, now);
            let card = track.opening.as_mut().unwrap();
            assert_eq!(card.sample.white, 4);
            card.preview = true;
            card.submitted = Some(card.sample.clone());
            card.attempts = 1;
            track
        };
        let reply = || rail_replay_result(&frame, size, bounds, row, "手套");
        let mut early = start();
        assert!(!early.apply_scan(reply(), &frame, size, later));
        assert!(early.views.is_empty());
        assert_eq!(early.opening.unwrap().attempts, 0);

        let mut resized = start();
        let generation = resized.generation;
        resized.observe(&frame, size, Some(RectI { h: bounds.h + 4, ..bounds }), false, later);
        assert_ne!(generation, resized.generation);
        assert_eq!(resized.opening.as_ref().unwrap().attempts, 0);
        let mut scanner = AffixScanner::new(Path::new("."), false);
        scanner.cards[0] = resized;
        let opening = scanner.cards[0].opening.as_mut().unwrap();
        opening.stable = true;
        opening.retry_at = now;
        scanner.in_flight = Some((0, generation));
        assert_eq!(scanner.hovered_card_ocr_ready(now), Some(false));
        scanner.in_flight = None;
        assert_eq!(scanner.hovered_card_ocr_ready(now), Some(true));

        let mut changed = start();
        let blank = vec![32; frame.len()];
        changed.observe(&blank, size, Some(bounds), false, later);
        assert_ne!(generation, changed.generation);

        let mut matched = start();
        matched.observe(&frame, size, Some(bounds), false, later);
        assert_eq!(generation, matched.generation);
        assert!(matched.apply_scan(reply(), &frame, size, later));
        assert_eq!(matched.views.len(), 1);
    }

    #[test]
    fn first_new_frame_can_revoke_just_delivered_text_before_next_rail_search() {
        let size = (2560, 1440);
        let mut frame = vec![32; size.0 * size.1 * 4];
        paint_rail_replay_text(&mut frame, size.0, 1450);
        let mut scanner = AffixScanner::new(Path::new("."), false);
        let bounds = RectI { x: 1402, y: 78, w: 533, h: 1065 };
        let row = RectI { x: 1444, y: 296, w: 140, h: 24 };
        let now = Instant::now();
        let track = &mut scanner.cards[0];
        track.observe(&frame, size, Some(bounds), false, now);
        let reply = rail_replay_result(&frame, size, bounds, row, "手套");
        assert!(track.apply_scan(reply, &frame, size, now));
        scanner.next_locate = now + LOCATE_WHILE_TRACKING;
        assert!(!scanner.observe_frame(&frame, size, true, 1900, now, false));
        assert!(scanner.views()[0].is_some());
        frame.fill(32);
        assert!(scanner.observe_frame(&frame, size, true, 1900, now + Duration::from_millis(1), false));
        assert!(scanner.views()[0].is_none());
    }

    #[test]
    fn only_a_fully_discarded_equipment_candidate_can_restore_the_hover_wait() {
        let mut scanner = AffixScanner::new(Path::new("."), false);
        let size = (2560, 1440);
        let frame = vec![32; size.0 * size.1 * 4];
        let bounds = RectI { x: 1278, y: 0, w: 540, h: 1000 };
        let start = Instant::now();
        for side in [0, 1] {
            scanner.cards[side].observe(&frame, size, Some(bounds), false, start);
            assert!(!scanner.equipment_hover_empty());
            scanner.cards[side].observe(&frame, size, None, false, start + Duration::from_millis(32));
            assert!(!scanner.equipment_hover_empty());
            scanner.cards[side].observe(&frame, size, None, false, start + Duration::from_millis(64));
            assert!(scanner.equipment_hover_empty());
        }
        scanner.in_flight = Some((0, 1));
        assert!(!scanner.equipment_hover_empty());
        scanner.in_flight = None;
        scanner.focus = rune_item::Focus::Empty;
        assert!(!scanner.equipment_hover_empty());
    }

    #[test]
    fn single_rail_recovery_needs_both_bodies_and_a_live_focus_job() {
        let size = (2560, 1440);
        let mut frame = vec![32; size.0 * size.1 * 4];
        let mut scanner = AffixScanner::new(Path::new("."), false);
        let focus = RectI { x: 1353, y: 131, w: 544, h: 1249 };
        let worn = RectI { x: 806, y: 22, w: 562, h: 799 };
        let now = Instant::now();
        for (track, bounds) in scanner.cards.iter_mut().zip([focus, worn]) {
            paint_rail_replay_text(&mut frame, size.0, (bounds.x + 70) as usize);
            track.observe(&frame, size, Some(bounds), false, now);
            track.observe(&frame, size, Some(bounds), false, now + Duration::from_millis(32));
        }
        let opening = scanner.cards[0].opening.as_mut().unwrap();
        opening.attempts = 1;
        opening.submitted = Some(opening.sample.clone());
        assert!(!scanner.pending_comparison(&frame, size, worn));
        scanner.in_flight = Some((0, scanner.cards[0].generation));
        for bounds in [worn, focus] {
            let mut changed = frame.clone();
            for y in 290..620 {
                let i = (y * size.0 + bounds.x as usize) * 4;
                changed[i..i + bounds.w as usize * 4].fill(32);
            }
            assert!(!scanner.pending_comparison(&changed, size, worn));
        }
        assert!(scanner.pending_comparison(&frame, size, worn));
        let track = &mut scanner.cards[0];
        track.observe(&frame, size, None, false, now + Duration::from_millis(100));
        let title = RectI { x: 1420, y: 296, w: 140, h: 24 };
        // A title alone (or a failed read) cannot restore the missing focus.
        let partial = rail_replay_result(&frame, size, focus, title, "胸甲");
        assert!(!track.apply_scan(partial, &frame, size, now + Duration::from_millis(110)));
        assert!(!track.apply_scan(Err(AffixIssue::ReadFailed), &frame, size, now + Duration::from_millis(111)));
        track.observe(&frame, size, None, false, now + Duration::from_millis(170));
        assert!(track.opening.is_none() && track.active().is_none());
    }

    #[test]
    fn glove_rail_replay_keeps_the_scan_in_flight() {
        // Bounds and times from the first hover of the 02-gloves capture.
        // Only the rail detector's bounds change; the pixels stand in for
        // the text that was still visible at the same position.
        let short = RectI { x: 1402, y: 146, w: 533, h: 881 };
        let long = RectI { x: 1402, y: 78, w: 533, h: 1065 };
        let first = RectI { x: 1395, y: 180, w: 540, h: 952 };
        let size = (2560, 1440);
        let mut frame = vec![32; size.0 * size.1 * 4];
        paint_rail_replay_text(&mut frame, size.0, 1450);
        let mut track = CardTrack::default();
        let start = Instant::now();
        for (ms, bounds) in [(218, first), (249, long), (281, long)] {
            track.observe(&frame, size, Some(bounds), false, start + Duration::from_millis(ms));
        }
        let generation = track.generation;
        let opening = track.opening.as_mut().unwrap();
        assert!(opening.can_scan(start + Duration::from_millis(281)));
        opening.attempts = 1;
        opening.submitted = Some(opening.sample.clone());
        let row = RectI { x: 1444, y: 296, w: 140, h: 24 };
        let first_reply = rail_replay_result(&frame, size, long, row, "测试手套");

        for (ms, bounds) in [(313, long), (349, short), (376, short), (410, long), (443, long), (478, long)] {
            track.observe(&frame, size, Some(bounds), false, start + Duration::from_millis(ms));
            assert_eq!(track.generation, generation, "frame at {ms} ms");
        }
        let opening = track.opening.as_ref().unwrap();
        assert_eq!(opening.first_seen, start + Duration::from_millis(218));
        assert_eq!(opening.attempts, 1);
        assert_eq!(opening.bounds, long);
        assert!(track.apply_scan(first_reply, &frame, size, start + Duration::from_millis(496)));
        assert_eq!(track.active().unwrap().rows, [row]);
        assert!(track.opening.is_none());
    }

    #[test]
    fn a_replaced_tooltip_drops_its_reply_and_keeps_the_other_cards_identity() {
        let size = (2560, 1440);
        let mut frame = vec![32; size.0 * size.1 * 4];
        let mut scanner = AffixScanner::new(Path::new("."), false);
        let first = RectI { x: 1395, y: 180, w: 540, h: 952 };
        let short = RectI { x: 1402, y: 146, w: 533, h: 881 };
        let long = RectI { x: 1402, y: 78, w: 533, h: 1065 };
        let offsets = [(0, 0), (-600, 0)];
        let start = Instant::now();
        for (card, offset) in scanner.cards.iter_mut().zip(offsets) {
            paint_rail_replay_text(&mut frame, size.0, (1450 + offset.0) as usize);
            card.observe(&frame, size, Some(translated(first, offset)), false, start);
            card.observe(
                &frame, size, Some(translated(short, offset)), false, start + Duration::from_millis(32),
            );
        }
        let generations = scanner.cards.each_ref().map(|card| card.generation);
        // Replace the text under the same hovered rail, while the comparison
        // card still contains the item that its earlier OCR job read.
        for y in 301..610 {
            let row = y * size.0 * 4;
            frame[row + 1450 * 4..row + 1672 * 4].fill(32);
        }
        paint_rail_replay_text(&mut frame, size.0, 1454);
        for (card, offset) in scanner.cards.iter_mut().zip(offsets) {
            card.observe(
                &frame, size, Some(translated(long, offset)), false, start + Duration::from_millis(64),
            );
        }
        assert_ne!(scanner.cards[0].generation, generations[0]);
        assert_eq!(scanner.cards[1].generation, generations[1]);

        let targets = [target("手套", "测试手套", &["力量"])];
        let (reply, response) = mpsc::channel();
        scanner.response = response;
        for (index, offset) in offsets.into_iter().enumerate() {
            let bounds = translated(long, offset);
            let row = translated(RectI { x: 1444, y: 296, w: 140, h: 24 }, offset);
            reply.send(ScanReply {
                fresh: None,
                card: index, generation: generations[index], pixels: Vec::new(), timing: None,
                outcome: rail_replay_result(&frame, size, bounds, row, &format!("卡片 {index}")),
            }).unwrap();
            scanner.in_flight = Some((index, generations[index]));
            assert_eq!(scanner.update(&frame, size, &targets, true, 1990, false, None), index == 1);
        }
        assert!(scanner.views()[0].is_none());
        let comparison = scanner.views()[1].unwrap();
        assert_eq!(comparison.title, "卡片 1");
        assert_eq!(comparison.rows, [RectI { x: 844, y: 296, w: 140, h: 24 }]);
    }

    #[test]
    fn identical_rect_new_text_rejects_success_and_failure_on_either_side() {
        let size = (840, 720);
        let bounds = RectI { x: 75, y: 175, w: 500, h: 535 };
        let row = RectI { x: 125, y: 296, w: 220, h: 24 };
        let mut old = vec![32; size.0 * size.1 * 4];
        let mut new = old.clone();
        paint_rail_replay_text(&mut old, size.0, 130);
        paint_rail_replay_text(&mut new, size.0, 134);
        let mut scanner = AffixScanner::new(Path::new("."), false);
        let (tx, rx) = mpsc::channel();
        scanner.response = rx;
        let targets = [target("手套", "测试手套", &["力量"])];
        let now = Instant::now();
        for side in 0..2 {
            let track = &mut scanner.cards[side];
            track.observe(&old, size, Some(bounds), false, now);
            let opening = track.opening.as_mut().unwrap();
            opening.submitted = Some(opening.sample.clone());
            opening.attempts = 2;
            track.issue = Some(AffixIssue::Incomplete);
            let generation = track.generation;
            let t = now + Duration::from_millis(32);
            let revoked = track.observe(&new, size, Some(bounds), false, t)
                | track.observe(&new, size, Some(bounds), false, t + Duration::from_millis(32));
            assert!(revoked);
            assert_ne!(track.generation, generation);
            assert_eq!(track.opening.as_ref().unwrap().attempts, 0);
            for outcome in [Err(AffixIssue::ReadFailed), rail_replay_result(&old, size, bounds, row, "旧物品")] {
                tx.send(ScanReply { fresh: None, card: side, generation, outcome, pixels: vec![], timing: None }).unwrap();
                scanner.in_flight = Some((side, generation));
                assert!(!scanner.update(&new, size, &targets, true, 500, false, None));
                assert!(scanner.cards[side].issue.is_none());
                assert!(scanner.views()[side].is_none());
            }
        }
    }

    #[test]
    fn first_unverified_frame_hides_the_old_mark_but_a_rail_miss_alone_does_not() {
        let size = (840, 720);
        let bounds = RectI { x: 75, y: 175, w: 500, h: 535 };
        let row = RectI { x: 125, y: 296, w: 220, h: 24 };
        let mut frame = vec![32; size.0 * size.1 * 4];
        paint_rail_replay_text(&mut frame, size.0, 130);
        let mut track = CardTrack::default();
        let now = Instant::now();
        track.observe(&frame, size, Some(bounds), false, now);
        let result = rail_replay_result(&frame, size, bounds, row, "旧物品");
        assert!(track.apply_scan(result, &frame, size, now));
        assert!(!track.observe(&frame, size, None, true, now));
        assert!(track.active().is_some());
        frame.fill(32);
        assert!(track.observe(&frame, size, Some(bounds), false, now));
        assert!(track.active().is_none());
    }

    #[test]
    fn card_text_tracks_translation_and_ignores_changes_outside_the_rows() {
        let size = (280, 140);
        let region = RectI { x: 28, y: 30, w: 76, h: 34 };
        let bounds = RectI { x: 16, y: 16, w: 130, h: 82 };
        let paint = |frame: &mut [u8], (dx, dy): (i32, i32)| {
            for y in 40..58 {
                for x in [36, 37, 40, 41, 44, 45, 72, 73] {
                    frame[((y + dy) as usize * size.0 + (x + dx) as usize) * 4..][..3].fill(255);
                }
            }
        };
        let mut original = vec![40; size.0 * size.1 * 4];
        paint(&mut original, (0, 0));
        let stamp = TextStamp {
            source: bounds,
            regions: vec![(region, content_stamp(&original, size.0, size.1, region, size.1))],
        };
        original[(85 * size.0 + 12) * 4..].fill(210);
        assert_eq!(stamp.align(&original, size, bounds, (0, 0)), Some((0, 0)));

        let mut moved = vec![40; size.0 * size.1 * 4];
        paint(&mut moved, (96, 18));
        let approximate = translated(bounds, (97, 20));
        assert_eq!(stamp.align(&moved, size, approximate, (0, 0)), Some((96, 18)));
        for y in 58..76 {
            moved[(y * size.0 + 132) * 4..][..8].fill(40);
        }
        assert_eq!(stamp.align(&moved, size, approximate, (0, 0)), None);
    }

    #[test]
    fn content_stamp_keeps_stable_tooltips_and_invalidates_a_changed_number() {
        let rect = RectI {
            x: 4,
            y: 4,
            w: 60,
            h: 36,
        };
        let original = vec![60; 70 * 44 * 4];
        let mut lit = vec![75; original.len()];
        let stamp = content_stamp(&original, 70, 44, rect, 1152);
        assert!(stamp.matches(text_blocks(&lit, 70, 44, rect, 1152)));
        for y in 16..24 {
            for x in [16, 17, 20, 21] {
                let i = (y * 70 + x) * 4;
                lit[i..i + 3].fill(255);
            }
        }
        assert!(!stamp.matches(text_blocks(&lit, 70, 44, rect, 1152)));
    }

    #[test]
    fn horadric_glove_keeps_its_rows_through_a_glow_change_but_revokes_on_replacement() {
        // Native 1440p WGC pixels (1420,264)..(1680,420). Two phases of
        // one equipped glove, using the OCR boxes and rail changes from
        // the stationary hover. The frame at 1473 ms used to force scan 5.
        let size = (2560, 1440);
        let crop = RectI { x: 1402, y: 146, w: 533, h: 870 };
        let mut frame = vec![0; size.0 * size.1 * 4];
        let paint = |frame: &mut [u8], phase| {
            let name = format!("../../test/fixtures/equipment/horadric-{phase}.png");
            let mut img = image::open(name).unwrap().into_rgba8();
            assert_eq!(img.dimensions(), (260, 156));
            for px in img.pixels_mut() { px.0.swap(0, 2); }
            for (y, row) in img.as_raw().chunks_exact(4 * 260).enumerate() {
                let i = ((y + 264) * size.0 + 1420) * 4;
                frame[i..i + row.len()].copy_from_slice(row);
            }
        };
        paint(&mut frame, 'a');
        let mut job = empty_job(size.1);
        job.crop = crop;
        for y in crop.y..crop.y + crop.h {
            let i = (y as usize * size.0 + crop.x as usize) * 4;
            job.pixels.extend_from_slice(&frame[i..i + 4 * crop.w as usize]);
        }
        let lines = [
            ("重击优异手套", 1443, 277, 216, 38),
            ("赫拉迪姆传奇手套", 1444, 327, 211, 29),
            ("836物品强度", 1444, 359, 154, 31),
        ].map(|(text, x, y, w, h)| Line {
            text: text.into(), rect: RectI { x, y, w, h }, number_x: (y == 359).then_some(x),
        });
        let header = RectI { x: 1444, y: 327, w: 163, h: 63 };
        let stamp = TextStamp::new(&job, header, &lines, 0);
        let now = Instant::now();
        let mut track = CardTrack::default();
        track.observe(&frame, size, Some(crop), false, now);
        let mut result = rail_replay_result(&frame, size, crop, header, "重击优异手套").unwrap().unwrap();
        result.stamp = stamp;
        assert!(track.apply_scan(Ok(Some(result)), &frame, size, now));
        let generation = track.generation;
        let long = RectI { x: 1383, y: 131, w: 552, h: 1016 };
        let shifted = RectI { x: 1402, y: 112, w: 540, h: 889 };
        for (ms, bounds) in [(1112, long), (1266, shifted), (1403, crop), (1473, crop), (1545, long)] {
            if ms == 1473 {
                paint(&mut frame, 'b');
                // Prove that these captures actually disagree on the old edge check.
                let stamp = &track.cached.as_ref().unwrap().stamp;
                let (r, title) = stamp.regions.iter().find(|(r, _)| r.y == 273).unwrap();
                assert!(!title.matches(text_blocks(&frame, size.0, size.1, *r, size.1)));
            }
            let same = track.cached.as_ref().unwrap().stamp.matches(&frame, size, (0, 0));
            assert!(same);
            assert!(!track.observe(&frame, size, Some(bounds), same, now + Duration::from_millis(ms)));
            assert_eq!(track.generation, generation);
            assert_eq!(track.active().unwrap().title, "重击优异手套");
        }
        // Reject a partially covered glyph, one power digit, or an entire character.
        for (x, y, w, h) in [(1483, 287, 9, 18), (1447, 364, 12, 21), (1445, 281, 31, 31)] {
            paint(&mut frame, 'b');
            for yy in y..y + h {
                let i = (yy * size.0 + x) * 4;
                frame[i..i + 4 * w].fill(0);
            }
            let stamp = &track.cached.as_ref().unwrap().stamp;
            assert!(!stamp.matches(&frame, size, (0, 0)));
            assert_eq!(stamp.align(&frame, size, crop, (0, 0)), None);
        }
        assert!(track.observe(&frame, size, Some(crop), false, now + Duration::from_millis(1610)));
        assert!(track.active().is_none());
    }

    #[test]
    fn mythic_heading_particles_do_not_clear_verified_affixes() {
        let size = (230, 1152);
        let crop = RectI { x: 0, y: 0, w: 230, h: 130 };
        let header = RectI { x: 22, y: 30, w: 130, h: 42 };
        let lines = [
            Line {
                text: "泰瑞尔之力".into(),
                rect: RectI { x: 22, y: 6, w: 140, h: 20 },
                number_x: None,
            },
            Line {
                text: "先祖神话暗金胸甲".into(),
                rect: RectI { x: 22, y: 30, w: 177, h: 20 },
                number_x: None,
            },
            Line {
                text: "900物品强度".into(),
                rect: RectI { x: 22, y: 54, w: 130, h: 18 },
                number_x: Some(22),
            },
            Line {
                text: "+300生命上限".into(),
                rect: RectI { x: 42, y: 86, w: 128, h: 20 },
                number_x: Some(42),
            },
        ];
        let job = ScanJob {
            card: 0,
            generation: 0,
            crop,
            height: 1152,
            pixels: vec![60; crop.w as usize * crop.h as usize * 4],
            core: Vec::new(),
            targets: vec![],
            vocabulary: Arc::default(),
            timing: None,
        };
        let stamp = TextStamp::new(&job, header, &lines, 0);
        let mut frame = job.pixels;
        frame.resize(size.0 * size.1 * 4, 60);
        let paint = |frame: &mut [u8], x, y| {
            for row in y..y + 8 {
                let i = (row * size.0 + x) * 4;
                frame[i..i + 8].fill(255);
            }
        };
        paint(&mut frame, 132, 14);
        paint(&mut frame, 132, 36);
        assert!(stamp.matches(&frame, size, (0, 0)));
        paint(&mut frame, 48, 92);
        assert!(!stamp.matches(&frame, size, (0, 0)));
    }

    #[test]
    fn highlights_five_25bm_helm_rows_with_separate_armor_marks() {
        let targets = [target("头盔", "主宰的威能",
            &["点力量", "护甲值", "生命上限", "点全元素抗性", "护甲值（回火）"])];
        let texts = ["主宰重盔", "先祖传奇头盔", "900 物品强度", "25 品质",
            "+151 点力量 +[125 - 151]", "+1531 护甲值 [1226 - 1531]",
            "+1813 生命上限 [1533 - 1813]", "+700 点全元素抗性 [568 - 700]",
            "+2500 护甲值 [1562 - 2500]", "需要等级 60"];
        let mut lines: Vec<_> = texts.iter().enumerate().map(|(i, text)| Line {
            text: text.to_string(),
            rect: RectI { x: 100, y: i as i32 * 25, w: 220, h: 20 },
            number_x: (i >= 2).then_some(100),
        }).collect();
        let scan = |lines: &[Line]| {
            let view = match_tooltip(lines, &targets, 1152).unwrap().unwrap();
            match_rows(view, &targets[0], lines, 1152)
        };
        let view = scan(&lines);
        assert_eq!(view.total, 5);
        assert_eq!(view.status(), CardStatus::Matched { hits: 5, total: 5, uncertain: false });
        assert!(view.missing.is_empty());
        assert_eq!(view.rows.iter().map(|r| r.y).collect::<Vec<_>>(), [0, 98, 123, 148, 173, 198]);
        lines.remove(8);
        let partial = scan(&lines);
        assert_eq!(partial.rows.len(), 5);
        assert_eq!(partial.status(), CardStatus::Matched { hits: 4, total: 5, uncertain: false });
        assert_eq!(partial.missing, ["护甲值（回火）"]);
    }

    #[test]
    fn highlights_imprinted_helm_details_only_on_the_matching_comparison_card() {
        // OCR layout of the 25BM helm screenshot, including its split percentage
        // and right-aligned footer. The two comparison cards have separate crops.
        let scan = |title, card, x| {
            let job = ScanJob {
                card,
                crop: RectI { x, y: 14, w: 436, h: 630 },
                pixels: vec![32; 436 * 630 * 4],
                targets: vec![target("头盔", "主宰的威能", &["点力量"])],
                ..empty_job(1125)
            };
            let lines = [
                (title, 47, 128, 197, 32),
                ("传奇头盔", 47, 167, 85, 24),
                ("789物品强度", 47, 194, 120, 23),
                ("1,184护甲值", 46, 243, 133, 28),
                ("。+62点力量+[57-68]", 46, 272, 215, 23),
                ("+2至蛮力投掷[2-3]", 73, 354, 190, 25),
                ("已刻印:你获得100%[+][100-", 73, 383, 265, 24),
                ("150]%总护甲值,但闪避的冷却时", 73, 406, 304, 24),
                ("间增加100%。", 72, 430, 126, 25),
                ("需要等级:65", 298, 468, 105, 23),
                ("账号绑定", 324, 490, 78, 24),
                ("出售价格:30,539", 231, 530, 171, 25),
                ("耐久度:90/100", 268, 557, 135, 25),
                ("回火:3/3", 303, 582, 100, 24),
            ].map(|(text, x, y, w, h)| OcrLine { text: String::from(text), x, y, w, h }).into();
            finish_scan(&job, Some(OcrResponse { lines, timing: None })).unwrap().unwrap().views
        };
        let mut scanner = AffixScanner::new(Path::new("."), false);
        scanner.cards[0].views = scan("其他奇观兜帽", 0, 1081);
        scanner.cards[1].views = scan("主宰的奇观兜帽", 1, 641);
        let [Some(hovered), Some(equipped)] = scanner.views() else { panic!("expected both cards") };
        assert_eq!(hovered.rows.len(), 1);
        assert_eq!(equipped.rows.len(), 5);
        for y in [158, 298, 409, 432, 456] {
            assert!(equipped.rows.iter().any(|row| row.y <= y && y < row.y + row.h), "y={y}");
        }
        assert!(equipped.rows.iter().all(|row| row.x >= 641 && row.x + row.w <= 1077
            && row.y + row.h <= 482));
        assert_eq!(equipped.stats.len(), 1);
        assert_eq!(equipped.rows[equipped.stats[0].0].y, 284);
    }

    #[test]
    fn offering_counts_are_not_percentages_or_equipment_durability() {
        for line in [
            "策尔加尔(300/25)-倦怠 精准", "策尔 加尔 （300 ／ 25）",
            "珀夸(5/50)-贪食 疾行如风", "跋 奎（50／500） — 柔若无骨 壁垒", "珀扎(5/350)-贪食 神秘",
        ] {
            assert!(rune_heading(line));
        }
        for text in [
            "耐久度:70/100", "3/3", "护甲值(100%)", "稀有胸甲（0/2）", "连击伤害(2/3秒)",
            "插槽(1/2)", "护甲(2/3)-100", "珀(5/50)-贪食 疾行如风",
        ] {
            assert!(!rune_heading(text));
        }
    }

    #[test]
    fn clips_a_native_single_line_aspect_to_the_first_footer() {
        let mut job = ScanJob {
            crop: RectI { x: 0, y: 0, w: 430, h: 250 },
            pixels: vec![32; 430 * 250 * 4],
            targets: vec![target("头盔", "主宰的威能", &[])],
            ..empty_job(1152)
        };
        for y in 156..160 {
            for x in 27..31 {
                let index = (y * 430 + x) * 4;
                job.pixels[index..index + 4].copy_from_slice(&[12, 102, 205, 255]);
            }
        }
        for footer in ["需要等级:65", "账号绑定", "出售价格:30,539", "耐久度:90/100",
            "回火:3/3", "镶孔", "空插槽", "已镶嵌"] {
            let lines = [
                ("主宰的奇观兜帽", 20, 10),
                ("传奇头盔", 20, 42),
                ("789物品强度", 20, 70),
                ("你获得100%总护甲值。", 47, 148),
                (footer, 47, 169),
                ("下方的其他文字", 47, 197),
            ].map(|(text, x, y)| OcrLine { text: text.into(), x, y, w: 160, h: 21 }).into();
            let result = finish_scan(&job, Some(OcrResponse { lines, timing: None })).unwrap().unwrap();
            assert_eq!(result.views[0].status(), CardStatus::MarkedOnly);
            let rows = &result.views[0].rows;
            assert_eq!(rows.len(), 2, "{footer}");
            assert_eq!(rows[1].y + rows[1].h, 169, "{footer}");
        }
    }

    #[test]
    fn ignores_base_stats_and_comparison_losses() {
        let rows = [
            ("护甲", 0, None),
            ("先祖传奇胸甲", 25, None),
            ("900 物品强度", 53, Some(100)),
            ("2,805 护甲值 (+10.4% 坚韧)", 100, Some(100)),
            ("I。+101 点意カ [100-121]", 130, Some(126)),
            ("小+4 愤怒回夏 [3-4]", 155, Some(126)),
            ("装备时损失属性:", 180, None),
            ("+1,500 生命上限", 205, Some(126)),
        ];
        let lines = rows.map(|(text, y, number_x)| Line {
            text: text.into(),
            rect: RectI {
                x: number_x.unwrap_or(100),
                y,
                w: 150,
                h: 20,
            },
            number_x,
        });
        let target = GearAffixes {
            slot: "胸甲".into(),
            name: "任意".into(),
            item_power: None, effects: None,
            labels: ["点意力", "愤怒回复", "生命上限", "护甲值"]
                .map(String::from)
                .into(),
            unresolved: 0,
        };
        let targets = [target];
        let view = match_tooltip(&lines, &targets, 1152).unwrap().unwrap();
        let mut other_slot = targets[0].clone();
        other_slot.labels.retain(|key| key != "愤怒回复");
        let core_names = ["愤怒回复".into(), "生命上限".into()];
        let vocabulary = AffixVocabulary::new(other_slot.labels.iter().chain(&core_names).map(String::as_str));
        let job = ScanJob { core: core_names.into(), ..empty_job(1152) };
        let core = match_core_rows(view.clone(), &other_slot, &vocabulary, &lines, &job);
        assert_eq!(core.stats, [(0, "点意力".into(), false)]);
        assert_eq!(core.rows.len(), 1);
        let same_slot = match_core_rows(view.clone(), &targets[0], &vocabulary, &lines, &job);
        assert_eq!(same_slot.stats, [(0, "点意力".into(), false), (1, "愤怒回复".into(), true)]);
        assert_eq!(core.missing, ["生命上限", "护甲值"]);
        let result = match_rows(view, &targets[0], &lines, 1152);
        assert_eq!(result.rows.len(), 2);
        assert_eq!(result.missing, ["生命上限", "护甲值"]);
        assert!(result.missing_is_known());
    }
}
