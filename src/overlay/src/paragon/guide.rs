use super::{
    draw_selected, gate_cell, locate_grid, match_board, models_for, Atlas, Alignment, BuildData,
    BuildVariant, Field, Frame, Gate, Grid, GridFit, Match, ParagonTracking, ParagonView, Portal,
    RectI, Rotated, SIDE, SIDES,
};
use crate::background::{Background, SearchBackoff};
use crate::native_ocr::OcrWorker;
use crate::build_data::{ParagonBoard, ParagonConnection};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

mod preview_tracking;
use preview_tracking::{PreviewMask, PreviewTrack};

struct NameJob {
    generation: u64,
    crop: RectI,
    height: i32,
    pixels: Vec<u8>,
}

struct NameReader {
    input: SyncSender<NameJob>,
    output: Receiver<(u64, Option<String>)>,
    generation: u64,
    stamp: Option<u64>,
    running: bool,
    changed: bool,
    last: Option<(Option<String>, Instant)>,
}

impl NameReader {
    fn new(assets: PathBuf) -> Self {
        let (input, jobs) = mpsc::sync_channel::<NameJob>(1);
        let (results, output) = mpsc::sync_channel(1);
        thread::spawn(move || {
            crate::background::lower_priority();
            let mut worker = None;
            while let Ok(job) = jobs.recv() {
                if worker.is_none() {
                    worker = OcrWorker::start_paragon(&assets).ok();
                }
                let result = worker.as_mut().and_then(|ocr| {
                    ocr.read_crop(job.crop, job.height as usize, &job.pixels, false)
                        .ok()
                });
                if result.is_none() {
                    worker = None;
                }
                let text = result.flatten().map(|result| {
                    result
                        .lines
                        .into_iter()
                        .map(|line| line.text)
                        .collect::<String>()
                });
                if results.send((job.generation, text)).is_err() {
                    break;
                }
            }
        });
        Self::with_channels(input, output)
    }

    fn with_channels(input: SyncSender<NameJob>, output: Receiver<(u64, Option<String>)>) -> Self {
        Self { input, output, generation: 0, stamp: None, running: false, changed: false, last: None }
    }

    fn invalidate(&mut self) {
        if self.stamp.take().is_some() {
            self.generation = self.generation.wrapping_add(1);
        }
        self.last = None;
        self.changed = false;
        // Keep the single flight occupied until its reply has actually drained.
    }

    fn poll(&mut self) {
        if !self.running { return; }
        match self.output.try_recv() {
            Ok((generation, text)) => {
                self.running = false;
                if generation == self.generation {
                    self.last = Some((text, Instant::now()));
                }
                // If the title changed during OCR, wake once to submit the current
                // title even when WGC has stopped supplying new frames.
                self.changed = self.stamp.is_some();
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.running = false;
                self.invalidate();
            }
        }
    }

    fn retry_due(&self) -> bool {
        self.last.as_ref().is_some_and(|(text, time)| {
            text.is_none() && time.elapsed() >= Duration::from_secs(1)
        })
    }

    fn needs_update(&self) -> bool {
        self.changed || self.retry_due()
    }

    fn title(&mut self, frame: &Frame<'_>, crop: RectI, board: &str, controller: bool) -> Option<&str> {
        let mut stamp = DefaultHasher::new();
        (frame.width, frame.height, crop.x, crop.y, crop.w, crop.h, board, controller).hash(&mut stamp);
        for y in crop.y..crop.y + crop.h {
            for x in crop.x..crop.x + crop.w {
                let (r, g, b) = frame.rgb(x as usize, y as usize);
                (r.min(g).min(b) > 121.0).hash(&mut stamp);
            }
        }
        let stamp = stamp.finish();
        if self.stamp != Some(stamp) {
            self.invalidate();
            self.stamp = Some(stamp);
        }
        self.changed = false;
        if !self.running && (self.last.is_none() || self.retry_due()) {
            self.last = None;
            let mut pixels = Vec::with_capacity((crop.w * crop.h * 4) as usize);
            for y in crop.y..crop.y + crop.h {
                let start = (y as usize * frame.width + crop.x as usize) * 4;
                pixels.extend_from_slice(&frame.pixels[start..start + crop.w as usize * 4]);
            }
            self.running = self
                .input
                .try_send(NameJob {
                    generation: self.generation,
                    crop,
                    height: frame.height as i32,
                    pixels,
                })
                .is_ok();
        }
        self.last.as_ref()?.0.as_deref()
    }
}

fn title_matches(text: &str, name: &str) -> bool {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let name: String = name.chars().filter(|c| !c.is_whitespace()).collect();
    let Some(suffix) = text.strip_prefix(&name) else {
        return false;
    };
    suffix.is_empty()
        || suffix.split_once('/').is_some_and(|(index, total)| {
            !index.is_empty()
                && !total.is_empty()
                && index
                    .bytes()
                    .chain(total.bytes())
                    .all(|c| c.is_ascii_digit())
        })
}

mod compact;

// Node tooltips use two long metal rails and a flat, dark text area. Look for
// both rails at the same height before masking any of the underlying grid.
fn hover_card(frame: &Frame<'_>, cursor: (f32, f32)) -> Option<RectI> {
    let h = frame.height as i32;
    let w = frame.width as i32;
    let (cx, cy) = (cursor.0 as i32, cursor.1 as i32);
    let step = (h / 160).max(2);
    let offset = (h / 280).max(2);
    let rail = |x: i32, y: i32, side: i32| {
        let (r, g, b) = frame.rgb(x as usize, y as usize);
        let (a, c, d) = frame.rgb((x + side * offset) as usize, y as usize);
        g > 44.0 && g >= r - 2.0 && (g - b).abs() < 23.0 && g - a.max(c).max(d) > 18.0
    };
    let left = (cx - h * 7 / 10).max(offset);
    let right = (cx + h * 7 / 10).min(w - offset - 1);
    let top = (cy - h * 6 / 10).max(4 * step);
    let bottom = (cy + h * 6 / 10).min(h - 4 * step);
    for y in (top..bottom).step_by((4 * step) as usize) {
        let strong = |x, side| rail(x, y, side) && (-3..=3).filter(|i| rail(x, y + i * step, side)).count() >= 6;
        let lefts: Vec<_> = (left..right).step_by(2).filter(|&x| strong(x, -1)).collect();
        if lefts.is_empty() { continue; }
        for r in (left..right).step_by(2).filter(|&x| strong(x, 1)) {
            for &l in &lefts {
                let width = r - l;
                if !(h * 35 / 100..=h * 52 / 100).contains(&width) { continue; }
                let flat_rows = (-2..=2).filter(|i| {
                    let level = |j| {
                        let (rr, gg, bb) = frame.rgb((l + width * j / 14) as usize, (y + i * step) as usize);
                        rr.max(gg).max(bb) as i32
                    };
                    let base = level(2);
                    (19..=65).contains(&base) && (3..=12).filter(|&j| (level(j) - base).abs() <= 6).count() >= 8
                }).count();
                if flat_rows < 3 { continue; }
                let end = |dir: i32| {
                    let mut pos = y;
                    let mut last = pos;
                    while pos > step && pos < h - step && (pos - last).abs() <= 3 * step {
                        if (-1..=1).any(|dx| rail((l + dx).clamp(offset, w-offset-1), pos, -1))
                            && (-1..=1).any(|dx| rail((r + dx).clamp(offset, w-offset-1), pos, 1)) { last = pos; }
                        pos += dir * step;
                    }
                    last
                };
                let (t, b) = (end(-1), end(1));
                if b - t >= h / 14 {
                    // The action footer has a separate frame below the description.
                    // Follow its neutral horizontal metal edge across the card.
                    let limit = (b + h / 10).min(h - offset - 1);
                    let footer = (b + 2 * step..=limit).rev().find(|&y| {
                        let edge = |j: i32, y: i32| {
                            let x = l + width * j / 21;
                            if !(0..w).contains(&x) || !(0..h - offset).contains(&y) { return false; }
                            let x = x as usize;
                            let (r, g, blue) = frame.rgb(x, y as usize);
                            let (_, below, _) = frame.rgb(x, (y + offset) as usize);
                            g >= 32.0 && r <= g + 10.0 && (g - blue).abs() < 24.0 && g - below > 10.0
                        };
                        if (1..=20).filter(|&j| edge(j, y)).count() < 16 { return false; }
                        // A board seam may extend past just one side of the
                        // card. Its brightest row can vary by a pixel.
                        let continues = |a, b| {
                            (-1..=1).any(|dy| edge(a, y + dy) && edge(b, y + dy))
                        };
                        !continues(-2, -1) && !continues(22, 23)
                    }).unwrap_or(b);
                    return Some(RectI { x: l-offset, y: t-step, w: width+2*offset, h: footer-t+2*step });
                }
            }
        }
    }
    compact::compact_card(frame, cx, cy)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Modal {
    Picker {
        name: RectI,
        preview: RectI,
        controller: bool,
    },
    Preview {
        rotate: RectI,
        attach: Option<RectI>,
    },
}

struct GridSolution {
    alignment: Alignment,
    matches: Vec<(i32, i32, String, u8, f32)>,
    origin: Option<(i32, i32)>,
}

struct PreviewSolution {
    board: String,
    rotation: u8,
    x: f32,
    y: f32,
    pitch: f32,
}

enum Solution {
    Grid(Option<GridSolution>),
    Controller(Option<Portal>),
    Preview(Option<PreviewSolution>),
}

impl Solution {
    fn found(&self) -> bool {
        match self {
            Self::Grid(result) => result.is_some(),
            Self::Controller(result) => result.is_some(),
            Self::Preview(result) => result.is_some(),
        }
    }
}

pub(super) struct ParagonSearch {
    worker: Background<Solution>,
    backoff: SearchBackoff,
    build: Arc<BuildData>,
    variant: usize,
    scene: Option<(Field, Option<Modal>)>,
    stamp: Option<[u8; 512]>,
    result: Option<Solution>,
}

impl ParagonSearch {
    fn invalidate(&mut self) {
        self.worker.invalidate();
        self.backoff.reset();
        self.scene = None;
        self.stamp = None;
        self.result = None;
    }

    fn observe(&mut self, frame: &Frame<'_>, field: Field, modal: Option<Modal>) {
        let stamp = frame.board_stamp(field);
        if self.scene != Some((field, modal)) || self.stamp.is_some_and(|prior| {
            prior.iter().zip(stamp).filter(|(a, b)| a.abs_diff(*b) > 14).count() >= 25
        }) {
            self.invalidate();
        }
        self.scene = Some((field, modal));
    }

    fn poll(&mut self) {
        if let Some(result) = self.worker.poll() {
            if result.found() {
                self.backoff.reset();
            } else {
                self.backoff.failed(Instant::now());
            }
            self.result = Some(result);
        }
    }

    fn submit(
        &mut self,
        frame: &Frame<'_>,
        stamp_field: Field,
        stage: &'static str,
        solve: impl FnOnce(&Frame<'_>, &BuildData, &BuildVariant) -> Solution + Send + 'static,
    ) {
        if !self.worker.ready() || !self.backoff.ready(Instant::now()) {
            return;
        }
        self.stamp = Some(frame.board_stamp(stamp_field));
        let start = crate::telemetry::start();
        let (width, height, pixels) = (frame.width, frame.height, frame.pixels.to_vec());
        crate::telemetry::elapsed("paragon_dispatch_copy", start);
        let build = self.build.clone();
        let variant = self.variant;
        self.worker.submit(move |_| {
            let _solve = crate::telemetry::span(stage);
            solve(&Frame { pixels: &pixels, width, height }, &build, &build.variants[variant])
        });
    }

    pub(super) fn submit_grid(&mut self, frame: &Frame<'_>, field: Field, atlas: Option<Arc<Atlas>>) {
        self.submit(frame, field, "paragon_grid_solve", move |frame, build, _| {
            let solution = frame.grid(field).and_then(|grid| {
                let models = models_for(build);
                let (alignment, matches, origin) = locate_grid(frame, field, &models, &grid, atlas.as_deref())?;
                let matches = matches.into_iter().map(|m| {
                    (m.x, m.y, m.board.id.to_owned(), m.board.rotation, m.score)
                }).collect();
                Some(GridSolution { alignment, matches, origin })
            });
            Solution::Grid(solution)
        });
    }

    pub(super) fn take_grid<'a>(&mut self, models: &'a [Rotated<'a>]) -> Option<GridFit<'a>> {
        let Some(Solution::Grid(Some(solution))) = self.result.take() else { return None; };
        let matches = solution.matches.into_iter().filter_map(|(x, y, id, rotation, score)| {
            let board = models.iter().find(|model| model.id == id && model.rotation == rotation)?;
            Some(Match { x, y, board, score })
        }).collect();
        Some((solution.alignment, matches, solution.origin))
    }

    fn controller(&mut self, frame: &Frame<'_>, field: Field, due: bool) -> Option<Portal> {
        if let Some(Solution::Controller(portal)) = self.result.take() {
            return portal;
        }
        if due {
            self.submit(frame, field, "paragon_controller_solve", move |frame, build, variant| {
                Solution::Controller(controller_portal(frame, field, build, variant))
            });
        }
        None
    }

    fn preview<'a>(
        &mut self,
        frame: &Frame<'_>,
        field: Field,
        cursor: (f32, f32),
        models: &'a [Rotated<'a>],
    ) -> Option<(&'a Rotated<'a>, f32, f32, f32)> {
        if let Some(Solution::Preview(pose)) = self.result.take() {
            let pose = pose?;
            let model = models.iter().find(|m| m.id == pose.board && m.rotation == pose.rotation)?;
            return Some((model, pose.x, pose.y, pose.pitch));
        }
        self.submit(frame, field, "paragon_preview_solve", move |frame, build, _| {
            let mask = PreviewMask::new(frame, cursor);
            let models = models_for(build);
            Solution::Preview(preview_model(frame, &models, &mask).map(|(model, x, y, pitch)| {
                PreviewSolution { board: model.id.to_owned(), rotation: model.rotation, x, y, pitch }
            }))
        });
        None
    }
}

fn area(x: f32, y: f32, w: f32, h: f32) -> RectI {
    RectI {
        x: (x - w * 0.5).round() as i32,
        y: (y - h * 0.5).round() as i32,
        w: w.round() as i32,
        h: h.round() as i32,
    }
}

fn modal(frame: &Frame<'_>, field: Field) -> Option<Modal> {
    let (w, h) = (frame.width as f32, frame.height as f32);
    if w < h * 1.2 {
        return None;
    }
    let button = |x, y| area(x, y, h * 0.118, h * 0.034);
    let red = |x: f32, y: f32| {
        let count = [-0.047, -0.040, 0.040, 0.047]
            .into_iter()
            .flat_map(|dx| [-0.008, 0.0, 0.008].into_iter().map(move |dy| (dx, dy)))
            .filter(|(dx, dy)| {
                let (r, g, b) =
                    frame.rgb((x + dx * h).round() as usize, (y + dy * h).round() as usize);
                r > 60.0 && r - g.max(b) > 33.0
            })
            .count();
        count
    };
    let picker_title = w - h * 0.306;
    let light_header = [-0.22, -0.18, -0.12, 0.12, 0.18, 0.22]
        .into_iter()
        .filter(|dx| {
            let (r, g, b) = frame.rgb(
                (picker_title + dx * h).round() as usize,
                (h * 0.113).round() as usize,
            );
            r.min(g).min(b) > 141.0
        })
        .count()
        >= 5;
    let picker_preview = w - h * 0.376;
    let picker_close = w - h * 0.238;
    if light_header {
        // Controller prompts have small colored Y and B badges instead of button backgrounds.
        let badge = |offset: f32, yellow: bool| {
            [-0.004, 0.0, 0.004].into_iter().flat_map(|dx| {
                [-0.004, 0.0, 0.004].into_iter().map(move |dy| (dx, dy))
            }).filter(|(dx, dy)| {
                let (r, g, b) = frame.rgb((w - h * (offset + dx)) as usize, (h * (0.875 + dy)) as usize);
                if yellow { r > 135.0 && g > 95.0 && g - b > 50.0 }
                else { r > 130.0 && r - g.max(b) > 70.0 }
            }).count() >= 5
        };
        let controller = badge(0.377, true) && badge(0.281, false);
        if controller || (red(picker_preview, h * 0.872) >= 7 && red(picker_close, h * 0.872) >= 7) {
            return Some(Modal::Picker {
                name: area(picker_title, h * 0.368, h * 0.35, h * 0.057),
                preview: if controller { area(w - h * 0.356, h * 0.875, h * 0.074, h * 0.031) }
                         else { button(picker_preview, h * 0.872) },
                controller,
            });
        }
    }
    if !field.full {
        return None;
    }
    let x = w * 0.5;
    let y = h * 0.972;
    let preview_title = (-45..=45)
        .step_by(3)
        .flat_map(|dx| (-7..=7).step_by(2).map(move |dy| (dx, dy)))
        .filter(|(dx, dy)| {
            let (r, g, b) = frame.rgb(
                (x + *dx as f32 * h / 1000.0).round() as usize,
                (h * 0.120 + *dy as f32 * h / 1000.0).round() as usize,
            );
            r.min(g).min(b) >= 135.0
        })
        .count()
        >= 25;
    if !preview_title {
        return None;
    }
    if red(x - h * 0.137, y) >= 8 && red(x, y) >= 8 && red(x + h * 0.137, y) >= 8 {
        Some(Modal::Preview {
            rotate: button(x, y),
            attach: Some(button(x - h * 0.137, y)),
        })
    } else if red(x - h * 0.069, y) >= 8 && red(x + h * 0.069, y) >= 8 {
        Some(Modal::Preview {
            rotate: button(x - h * 0.069, y),
            attach: None,
        })
    } else {
        None
    }
}

// The controller centers the selected gate on screen. Identify the board behind
// that gate with the picker panel excluded from the lattice samples.
fn controller_portal(frame: &Frame<'_>, mut field: Field, build: &BuildData, variant: &BuildVariant) -> Option<Portal> {
    let (cx, cy) = (frame.width as f32 * 0.5, frame.height as f32 * 0.5);
    field.clip.w = (frame.width as f32 - frame.height as f32 * 0.60) as i32 - field.clip.x;
    if field.clip.w <= 0 || !field.covers(cx, cy, frame) { return None; }
    let mut grid = frame.grid(field)?;
    let col = ((cx - grid.x) / grid.pitch).round() as i32;
    let row = ((cy - grid.y) / grid.pitch).round() as i32;
    let (x, y) = grid.point(col, row);
    if (x - cx).hypot(y - cy) > grid.pitch * 0.4 { return None; }
    // The menu dims the node interiors; their circular rims remain visible.
    for i in 0..grid.cells.len() {
        let (x, y) = grid.point((i % grid.cols) as i32, (i / grid.cols) as i32);
        if let Some(cell) = &mut grid.cells[i] {
            if frame.shows_rim(x, y, grid.pitch, false, field) {
                cell.presence = 1.0;
            }
        }
    }
    let models = models_for(build);
    let mut candidates = variant.paragon.iter()
        .flat_map(|child| child.incoming().map(move |link| (child, link)))
        .filter_map(|(child, link)| {
        let side = SIDES.iter().position(|direction| *direction == link.direction)?;
        let (gx, gy) = gate_cell(side);
        let parent = variant.paragon.iter().find(|b| b.id == link.parent)?;
        let found = match_board(&grid, &models, col - gx, row - gy)?;
        (found.board.id == parent.id && found.board.rotation == parent.rotation).then(|| Portal {
            target: child.id.clone(), side, x, y, pitch: grid.pitch,
        })
    });
    let portal = candidates.next()?;
    candidates.next().is_none().then_some(portal)
}

fn border(
    frame: &Frame<'_>,
    mask: &PreviewMask,
    position: f32,
    along: f32,
    pitch: f32,
    vertical: bool,
) -> bool {
    let mut visible = 0;
    let mut pale = 0;
    for slot in (1..20).filter(|&i| i != 10) {
        let axis = along + slot as f32 * pitch;
        let sample = |p| if vertical { (p, axis) } else { (axis, p) };
        let (x, y) = sample(position);
        if !mask.visible(frame, x, y, 0.0) {
            continue;
        }
        visible += 1;
        let reach = (pitch * 0.12).ceil() as i32;
        if (-reach..=reach).any(|shift| {
            let (x, y) = sample(position + shift as f32);
            if !mask.visible(frame, x, y, 0.0) {
                return false;
            }
            let (r, g, b) = frame.rgb(x.round() as usize, y.round() as usize);
            r.min(g).min(b) > 68.0 && r.max(g).max(b) - r.min(g).min(b) < 23.0
        }) {
            pale += 1;
        }
    }
    visible >= 7 && pale * 3 >= visible * 2
}

fn preview_field(frame: &Frame<'_>) -> Field {
    let h = frame.height as f32;
    Field {
        full: false,
        clip: RectI {
            x: (h * 0.01) as i32,
            y: (h * 0.07) as i32,
            w: frame.width as i32 - (h * 0.02) as i32,
            h: (h * 0.946).round() as i32 - (h * 0.07) as i32,
        },
    }
}

fn preview_title_covers(frame: &Frame<'_>, x: f32, y: f32) -> bool {
    let h = frame.height as f32;
    (x - frame.width as f32 * 0.5).abs() < h * 0.225 && (h * 0.098..=h * 0.168).contains(&y)
}

fn square_preview(alignment: &Alignment, col: i32, row: i32) -> (f32, f32, f32) {
    // The rim fit estimates separate axis steps. The preview track needs a
    // square lattice. Preserve the fitted centre when averaging the steps,
    // otherwise the full scale discrepancy accumulates at the far gate.
    let mid = (SIDE / 2) as i32;
    let (cx, cy) = alignment.point(col + mid, row + mid);
    let pitch = alignment.pitch();
    let radius = mid as f32 * pitch;
    (cx - radius, cy - radius, pitch)
}

fn preview_model<'a>(
    frame: &Frame<'_>,
    models: &'a [Rotated<'a>],
    mask: &PreviewMask,
) -> Option<(&'a Rotated<'a>, f32, f32, f32)> {
    let h = frame.height as f32;
    let field = mask.field;
    let pitch = h * 0.03132;
    let centered = (
        frame.width as f32 * 0.5 - pitch * 10.0,
        h * 0.499 - pitch * 10.0,
    );
    let white_frame = |x, y, pitch| {
        [-0.5, 20.5]
            .into_iter()
            .any(|edge| border(frame, mask, x + edge * pitch, y, pitch, true))
            && [-0.5, 20.5]
                .into_iter()
                .any(|edge| border(frame, mask, y + edge * pitch, x, pitch, false))
    };
    let compare = |grid: &Grid, origins: &[(i32, i32)]| {
        let mut best: Option<(f32, &Rotated<'_>, i32, i32)> = None;
        let mut second = f32::NEG_INFINITY;
        for &(col, row) in origins {
            for model in models {
                if let Some(score) = grid.score_board(col, row, model, true) {
                    if best.is_none_or(|(high, ..)| score > high) {
                        if let Some((high, ..)) = best {
                            second = high;
                        }
                        best = Some((score, model, col, row));
                    } else {
                        second = second.max(score);
                    }
                }
            }
        }
        let (_, model, col, row) = best.filter(|(score, ..)| score - second > 0.11)?;
        let matched = Match { x: col, y: row, board: model, score: 0.0 };
        let alignment = super::refine_grid_visible(frame, field, grid, &[matched], |x,y,m| mask.visible(frame,x,y,m));
        let (x, y, pitch) = square_preview(&alignment, col, row);
        Some((model, x, y, pitch))
    };
    let sample_board = |x, y, pitch| {
        let grid = Grid {
            x,
            y,
            pitch,
            cols: SIDE,
            rows: SIDE,
            cells: (0..SIDE * SIDE)
                .map(|i| {
                    let cx = x + (i % SIDE) as f32 * pitch;
                    let cy = y + (i / SIDE) as f32 * pitch;
                    if !mask.visible(frame, cx, cy, pitch * 0.44) { None } else { frame.cell(cx, cy, pitch, field) }
                })
                .collect(),
        };
        compare(&grid, &[(0, 0)])
    };
    let (x, y) = centered;
    // The preview can be panned by a few cells while keeping its original
    // zoom. Fit the pale frame itself before relying on the node periodicity.
    let find_edge = |vertical: bool, expected: f32, along: f32| {
        let step = (h * 0.0035).round().max(2.0) as i32;
        let reach = (h * 0.17) as i32;
        let score = |position: i32| {
            (-12..=12)
                .filter(|i| {
                    let axis = (along + *i as f32 * h * 0.015).round() as i32;
                    let point = |offset| {
                        if vertical {
                            (position + offset, axis)
                        } else {
                            (axis, position + offset)
                        }
                    };
                    let read = |offset| {
                        let (x, y) = point(offset);
                        mask.visible(frame, x as f32, y as f32, 0.0)
                            .then(|| frame.rgb(x as usize, y as usize))
                    };
                    let (Some((r, g, b)), Some(before), Some(after)) =
                        (read(0), read(-step), read(step))
                    else {
                        return false;
                    };
                    let gray = r.min(g).min(b);
                    let low = |(r, g, b): (f32, f32, f32)| r.min(g).min(b);
                    gray > 62.0
                        && r.max(g).max(b) - gray < 22.0
                        && gray - low(before).min(low(after)) >= 9.0
                })
                .count()
        };
        let expected = expected.round() as i32;
        (expected - reach..=expected + reach)
            .map(|pos| (score(pos), pos))
            .filter(|&(strength, _)| strength >= 16)
            .max_by_key(|&(strength, pos)| (strength, -(pos - expected).abs()))
            .map(|(_, pos)| pos as f32)
    };
    let cx = frame.width as f32 * 0.5;
    let cy = h * 0.499;
    let half = pitch * SIDE as f32 * 0.5;
    let left = find_edge(true, cx - half, cy);
    let right = find_edge(true, cx + half, cy);
    let top = find_edge(false, cy - half, cx);
    let bottom = find_edge(false, cy + half, cx);
    // When one edge scrolls behind the tab bar or footer, the opposite pair
    // still measures the side length of this square board.
    let span = match (left.zip(right), top.zip(bottom)) {
        (Some((l, r)), Some((t, b))) if ((r - l) - (b - t)).abs() < h * 0.018 => Some((r - l + b - t) * 0.5),
        (Some((l, r)), None) => Some(r - l),
        (None, Some((t, b))) => Some(b - t),
        _ => None,
    };
    if let Some(span) = span {
        let pitch = span / SIDE as f32;
        if let (Some(left), Some(top)) = (left.or_else(|| right.map(|r| r - span)),
                                          top.or_else(|| bottom.map(|b| b - span))) {
            if (h * 0.028..=h * 0.045).contains(&pitch) {
                if let Some(board) = sample_board(left + pitch * 0.5, top + pitch * 0.5, pitch) {
                    return Some(board);
                }
            }
        }
    }
    if white_frame(x, y, pitch) {
        if let Some(board) = sample_board(x, y, pitch) {
            return Some(board);
        }
    }
    let grid = frame.grid_visible(field, None, |x,y,m| mask.visible(frame,x,y,m))?;
    let range = |count: usize| 3 - SIDE as i32..=count as i32 - 3;
    let mut origins = Vec::new();
    for row in range(grid.rows) {
        for col in range(grid.cols) {
            let (x, y) = grid.point(col, row);
            if white_frame(x, y, grid.pitch) {
                origins.push((col, row));
            }
        }
    }
    compare(&grid, &origins)
}

// Verify the existing board at the neighboring grid position. A cropped
// parent can also be identified by the gate used to open the picker.
fn preview_parent<'a>(
    frame: &Frame<'_>, mask: &PreviewMask, models: &'a [Rotated<'a>], variant: &'a BuildVariant,
    link: &ParagonConnection, alignment: &Alignment, from_source: bool,
) -> Option<(&'a ParagonBoard, Match<'a>)> {
    let field = mask.field;
    let parent = variant.paragon.iter().find(|board| board.id == link.parent)?;
    let [dx, dy] = link.direction;
    let (col, row) = (-dx * SIDE as i32, -dy * SIDE as i32);
    let (x, y) = alignment.point(col, row);
    let pitch = alignment.pitch();
    let grid = Grid {
        x, y, pitch, cols: SIDE, rows: SIDE,
        cells: (0..SIDE * SIDE).map(|i| {
            let (cx, cy) = alignment.point(col + (i % SIDE) as i32, row + (i / SIDE) as i32);
            if !mask.visible(frame, cx, cy, pitch * 0.44) { None } else { frame.cell(cx, cy, pitch, field) }
        }).collect(),
    };
    let model = match match_board(&grid, models, 0, 0) {
        Some(found) if found.board.id == parent.id && found.board.rotation == parent.rotation => found.board,
        None if from_source => models.iter().find(|m| m.id == parent.id && m.rotation == parent.rotation)?,
        _ => return None,
    };
    Some((parent, Match { x: col, y: row, board: model, score: 0.0 }))
}

pub struct ParagonGuide {
    tracking: ParagonTracking,
    search: Option<ParagonSearch>,
    left_pressed: bool,
    refund_pressed: bool,
    reader: NameReader,
    last_portals: Vec<Portal>,
    last_cursor: (f32, f32),
    source: Option<Portal>,
    modal_open: bool,
    picker_controller: Option<bool>,
    missing_since: Option<Instant>,
    portals_seen: Option<Instant>,
    next_controller_scan: Option<Instant>,
    preview_control: Option<RectI>,
    preview_track: Option<PreviewTrack>,
}

impl ParagonGuide {
    pub fn new(data: &Path) -> Self {
        Self::with_reader(NameReader::new(data.join("assets/ocr")))
    }

    fn with_reader(reader: NameReader) -> Self {
        Self {
            tracking: ParagonTracking::default(),
            search: None,
            left_pressed: false,
            refund_pressed: false,
            reader,
            last_portals: Vec::new(),
            last_cursor: (0.0, 0.0),
            source: None,
            modal_open: false,
            picker_controller: None,
            missing_since: None,
            portals_seen: None,
            next_controller_scan: None,
            preview_control: None,
            preview_track: None,
        }
    }

    pub fn enable_background(&mut self, build: Arc<BuildData>, variant: usize) -> std::io::Result<()> {
        self.search = Some(ParagonSearch {
            worker: Background::new("paragon-search")?,
            backoff: SearchBackoff::default(),
            build,
            variant,
            scene: None,
            stamp: None,
            result: None,
        });
        Ok(())
    }

    pub fn set_context(&mut self, build: &Arc<BuildData>, variant: usize) {
        if let Some(search) = &mut self.search {
            if !Arc::ptr_eq(&search.build, build) || search.variant != variant {
                search.invalidate();
                search.build = build.clone();
                search.variant = variant;
                self.clear_modal();
            }
        }
    }

    pub fn poll_background(&mut self) {
        self.reader.poll();
        if let Some(search) = &mut self.search {
            search.poll();
        }
    }

    pub fn invalidate_background(&mut self) {
        self.reader.invalidate();
        if let Some(search) = self.search.as_mut().filter(|search| search.scene.is_some()) {
            search.invalidate();
        }
    }

    pub fn clear(&mut self) {
        self.invalidate_background();
        self.tracking.clear();
        self.left_pressed = false;
        self.refund_pressed = false;
        self.clear_modal();
    }

    fn clear_modal(&mut self) {
        self.reader.invalidate();
        self.last_portals.clear();
        self.source = None;
        self.modal_open = false;
        self.picker_controller = None;
        self.missing_since = None;
        self.portals_seen = None;
        self.next_controller_scan = None;
        self.preview_control = None;
        self.preview_track = None;
    }

    pub fn needs_update(&self) -> bool {
        self.reader.needs_update()
            || self.search.as_ref().is_some_and(|search| search.result.is_some())
            || self.tracking.settle_at.is_some_and(|time| Instant::now() >= time)
    }

    pub fn fading(&mut self, cursor: (f32, f32)) -> bool {
        self.preview_control.is_some_and(|rect| {
            let (x, y) = cursor;
            x >= rect.x as f32
                && x < (rect.x + rect.w) as f32
                && y >= rect.y as f32
                && y < (rect.y + rect.h) as f32
        }) && self
            .missing_since
            .get_or_insert_with(Instant::now)
            .elapsed()
            < Duration::from_secs(2)
    }

    pub fn modal_field(frame: &Frame<'_>) -> Option<Field> {
        if frame.width < 300
            || frame.height < 220
            || frame.pixels.len() != frame.width * frame.height * 4
        {
            return None;
        }
        let field = Field {
            full: true,
            clip: RectI {
                x: (frame.height as f32 * 0.364).round() as i32,
                y: (frame.height as f32 * 0.070).round() as i32,
                w: (frame.width as f32 * 0.992 - frame.height as f32 * 0.364).round() as i32,
                h: (frame.height as f32 * 0.871).round() as i32,
            },
        };
        modal(frame, field).map(|_| field)
    }

    pub fn set_composited(&mut self, composited: bool) {
        self.tracking.composited = composited;
    }

    pub fn refresh_display(&mut self, view: &mut ParagonView, cursor: (f32, f32), down: bool) -> bool {
        self.tracking.refresh_display(view, cursor, down, Instant::now())
    }

    pub fn update(
        &mut self,
        frame: &Frame<'_>,
        field: Field,
        build: &BuildData,
        variant: &BuildVariant,
        confirmed: bool,
        cursor: (f32, f32),
        left_pressed: bool,
    ) -> ParagonView {
        if !confirmed || !build.paragon_catalog_complete || !(variant.paragon_topology_complete || variant.paragon_partial) {
            self.clear();
            return ParagonView {
                clip: field.clip,
                needs_class_confirmation: !confirmed && !variant.paragon.is_empty(),
                ..ParagonView::default()
            };
        }
        if left_pressed && !self.left_pressed {
            let (w, h) = (frame.width as f32, frame.height as f32);
            let x = if field.full { w * 0.5 } else { w - h * 0.319 };
            self.refund_pressed = (cursor.0 - x).abs() <= h * 0.092
                && (cursor.1 - h * 0.972).abs() <= h * 0.027;
        }
        self.left_pressed = left_pressed;
        let mode = modal(frame, field);
        if !matches!(mode, Some(Modal::Picker { .. })) {
            self.reader.invalidate();
        }
        if let Some(search) = &mut self.search {
            search.observe(frame, field, mode);
        }
        // A disconnected layout cannot anchor an atlas or suggest the next gate.
        // Use only directly recognized boards, with a live rim check on each node.
        if variant.paragon_partial {
            let mut result = ParagonView { clip: field.clip, full_board: field.full, ..Default::default() };
            if mode.is_some() || left_pressed || self.refund_pressed {
                self.refund_pressed = false;
                self.invalidate_background();
                return result;
            }
            let Some(search) = &mut self.search else { return result };
            let Some(Solution::Grid(Some(grid))) = &search.result else {
                search.submit_grid(frame, field, None);
                return result;
            };
            let models = models_for(build);
            let pitch = grid.alignment.pitch();
            for &(x, y, ref id, rotation, score) in &grid.matches {
                if grid.matches.iter().filter(|m| m.2 == *id).count() != 1 { continue; }
                let Some(board) = variant.paragon.iter().find(|b| b.id == *id && b.rotation == rotation) else { continue };
                let Some(model) = models.iter().find(|m| m.id == id && m.rotation == rotation) else { continue };
                let matched = Match { x, y, board: model, score };
                let before = result.marks.len();
                draw_selected(frame, field, board, &matched, &grid.alignment, &mut result.marks,
                    |x, y, kind| kind != super::MarkKind::Gate && frame.shows_rim(x, y, pitch, false, field),
                    |_, _, _, _| None);
                if result.marks.len() > before {
                    result.boards.push(build.paragon_boards[id].name.clone());
                }
            }
            return result;
        }
        let Some(mode) = mode else {
            if self.fading(cursor) {
                return ParagonView {
                    clip: field.clip,
                    ..ParagonView::default()
                };
            }
            if self.refund_pressed {
                self.invalidate_background();
                self.tracking.clear();
                self.clear_modal();
                self.refund_pressed = left_pressed;
                if left_pressed {
                    return ParagonView { clip: field.clip, ..ParagonView::default() };
                }
            }
            let mut result = self.tracking.view_with_background(
                frame, field, build, variant, confirmed, (cursor, left_pressed), self.search.as_mut(),
            );
            result.hover_rect = (!result.marks.is_empty()).then(|| hover_card(frame, cursor)).flatten();
            let portal_expired = self
                .portals_seen
                .is_none_or(|time| time.elapsed() >= Duration::from_secs(2));
            if self.modal_open || portal_expired || !result.portals.is_empty() {
                self.clear_modal();
                self.last_portals.clone_from(&result.portals);
                if !self.last_portals.is_empty() {
                    self.portals_seen = Some(Instant::now());
                }
            }
            self.last_cursor = cursor;
            return result;
        };
        self.missing_since = None;
        let mut result = ParagonView {
            clip: field.clip,
            ..ParagonView::default()
        };
        if let Modal::Picker { controller, .. } = mode {
            // A mouse gate is under the pointer. A controller gate is at
            // screen centre. A matching board name cannot transfer that proof.
            if self.picker_controller.is_some_and(|old| old != controller) {
                self.clear_modal();
            }
            self.picker_controller = Some(controller);
        }
        if !self.modal_open {
            self.tracking.clear();
            self.modal_open = true;
            if let Modal::Picker { controller: false, .. } = mode {
                let source = |(x, y): (f32, f32)| {
                    self.last_portals
                        .iter()
                        .find(|gate| (gate.x - x).hypot(gate.y - y) < gate.pitch * 0.54)
                };
                self.source = source(cursor).or_else(|| source(self.last_cursor)).cloned();
            }
        }
        if matches!(mode, Modal::Picker { controller: true, .. }) && self.source.is_none() {
            let now = Instant::now();
            let due = self.next_controller_scan.is_none_or(|time| now >= time);
            self.source = if let Some(search) = &mut self.search {
                search.controller(frame, field, due)
            } else if due {
                controller_portal(frame, field, build, variant)
            } else {
                None
            };
            if due {
                self.next_controller_scan = Some(now + Duration::from_millis(250));
            }
        }
        self.preview_control = match mode {
            Modal::Picker { preview, .. } => Some(preview),
            Modal::Preview { .. } => None,
        };
        let target = self.source.as_ref().and_then(|source| {
            variant
                .paragon
                .iter()
                .find(|board| board.id == source.target)
        });
        match mode {
            Modal::Picker {
                name: title,
                preview,
                controller,
            } => {
                self.preview_track = None;
                let Some(target) = target else {
                    self.reader.invalidate();
                    result.instruction = Some("从配装高亮的关口打开选盘".into());
                    return result;
                };
                let name = &build.paragon_boards[&target.id].name;
                let matches = self
                    .reader
                    .title(frame, title, &target.id, controller)
                    .is_some_and(|text| title_matches(text, name));
                if matches {
                    result.controls.extend([title, preview]);
                    result.instruction = Some(if controller { format!("已选中「{name}」，按 Y 预览") }
                        else { format!("已选中「{name}」，点击预览") });
                } else {
                    result.instruction = Some(format!("切换面板，选择「{name}」"));
                }
            }
            Modal::Preview { rotate, attach } => {
                let models = models_for(build);
                let mask = PreviewMask::new(frame, cursor);
                result.clip = mask.field.clip;
                result.hover_rect = mask.card;
                let tracked = self.preview_track.as_mut().and_then(|track| {
                    let model = models.iter().find(|m| m.id == track.board && m.rotation == track.rotation)?;
                    let (x, y, pitch) = track.follow(frame, &mask, left_pressed, model)?;
                    Some((model, x, y, pitch))
                });
                let pose = tracked.or_else(|| {
                    let (model, x, y, pitch) = if let Some(search) = &mut self.search {
                        search.preview(frame, field, cursor, &models)?
                    } else {
                        let _solve = crate::telemetry::span("paragon_preview_solve");
                        preview_model(frame, &models, &mask)?
                    };
                    self.preview_track = Some(PreviewTrack::seed(frame, &mask, model, x, y, pitch));
                    Some((model, x, y, pitch))
                });
                let Some((model, x, y, pitch)) = pose else {
                    result.instruction = Some("等待识别预览盘面，请露出盘边并移开节点提示".into());
                    return result;
                };
                if let Some(target) = target.filter(|target| model.id != target.id) {
                    result.instruction = Some(format!(
                        "当前是「{}」，请选择「{name}」",
                        build.paragon_boards[model.id].name,
                        name = build.paragon_boards[&target.id].name,
                    ));
                    return result;
                }
                let Some(target) =
                    target.or_else(|| variant.paragon.iter().find(|board| board.id == model.id))
                else {
                    result.instruction = Some(format!(
                        "「{}」不在当前配装中",
                        build.paragon_boards[model.id].name
                    ));
                    return result;
                };
                let name = &build.paragon_boards[&target.id].name;
                let turns = (target.rotation + 4 - model.rotation) % 4;
                let preview_field = mask.field;
                let alignment = Alignment { x, y, step_x: pitch, step_y: pitch };
                // Once the layout is matched, the guide supplies every cell.
                // Fog may hide individual rims in either half of the preview.
                let mut highlight = |board, matched: &Match<'_>| {
                    result.label_boards.push(super::labels::LabelBoard::new(matched, &alignment));
                    draw_selected(frame, preview_field, board, matched, &alignment, &mut result.marks,
                        |x, y, _| !preview_title_covers(frame, x, y), |_, _, _, _| None);
                };
                if turns == 0 {
                    highlight(target, &Match { x: 0, y: 0, board: model, score: 0.0 });
                }
                // For a board with multiple entrances use only the observed
                // source portal. Selecting the first link can suggest a wrong gate.
                let link = target.connection.as_ref().or_else(|| {
                    let source = self.source.as_ref()?;
                    target.connections.iter().find(|link| source.target == target.id &&
                        SIDES.get(source.side) == Some(&link.direction))
                });
                let Some(link) = link else {
                    return result;
                };
                let Some(side) = SIDES.iter().position(|&side| side == link.direction) else {
                    return result;
                };
                let from_source = self.source.as_ref().is_some_and(|source| source.side == side && source.target == target.id);
                let track = self.preview_track.as_mut().unwrap();
                let existing = preview_parent(frame, &mask, &models, variant, link, &alignment,
                    from_source || variant.paragon.iter().any(|b| b.id == link.parent && track.has_parent(b)));
                track.set_parent(frame, &mask, existing.as_ref().map(|(_, matched)| matched), &alignment);
                if let Some((board, matched)) = &existing {
                    highlight(board, matched);
                }
                if turns > 0 {
                    result.controls.push(rotate);
                    result.instruction = Some(format!("「{name}」还需旋转面板 {turns} 次"));
                    return result;
                }
                let [dx, dy] = SIDES[side];
                let (gx, gy) = gate_cell((side + 2) % SIDES.len());
                let gate = (x + (gx - dx) as f32 * pitch, y + (gy - dy) as f32 * pitch);
                let parent = if mask.visible(frame, gate.0, gate.1, pitch * 0.45) {
                    frame.gate(gate, pitch, field)
                } else { Gate::Unknown };
                if !matches!(parent, Gate::Active | Gate::Inactive) {
                    result.instruction = Some(format!("「{name}」已识别，等待确认预览接门"));
                    return result;
                }
                if let Some(attach) = attach.filter(|_| parent == Gate::Active) {
                    if existing.is_some() {
                        result.controls.push(attach);
                        result.instruction =
                            Some(format!("「{name}」方向和接门一致，可选择「附接面板」"));
                    } else {
                        result.instruction =
                            Some(format!("「{name}」方向正确，移动视图露出相邻盘以确认接入"));
                    }
                } else {
                    result.instruction = Some(format!("「{name}」方向正确，先解锁连接关口"));
                }
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_preview_preserves_the_measured_centre_after_cropping() {
        for (col, row) in [(0, 0), (-5, 3), (11, -8)] {
            let fit = Alignment { x: 70.0, y: 95.0, step_x: 39.8, step_y: 40.2 };
            let (x, y, pitch) = square_preview(&fit, col, row);
            let (cx, cy) = fit.point(col + 10, row + 10);
            assert_eq!(pitch, 40.0);
            assert!((x + pitch * 10.0 - cx).abs() < 0.001);
            assert!((y + pitch * 10.0 - cy).abs() < 0.001);
            for (gx, gy) in [(0, 10), (10, 0), (20, 10), (10, 20)] {
                let (tx, ty) = fit.point(col + gx, row + gy);
                assert!((x + pitch * gx as f32 - tx).hypot(y + pitch * gy as f32 - ty) < 2.01);
            }
        }
    }

    #[test]
    fn hover_footer_stops_at_the_card_even_when_one_end_of_a_seam_is_hidden() {
        for (start, end, footer) in [(410, 632, true), (365, 632, false), (410, 680, false)] {
            let mut pixels = vec![20; 1024 * 576 * 4];
            for y in 150..290 {
                for x in 410..632 {
                    let at = (y * 1024 + x) * 4;
                    pixels[at..at + 3].fill(if !(412..630).contains(&x) { 95 } else { 36 });
                }
            }
            for x in start..end {
                // Slight vertical variation outside the card mimics the
                // changing contrast of the board behind a translucent cloud.
                let y = if (410..632).contains(&x) { 330 } else { 331 };
                let at = (y * 1024 + x) * 4;
                pixels[at..at + 3].fill(95);
            }
            let frame = Frame { pixels: &pixels, width: 1024, height: 576 };
            let card = hover_card(&frame, (500.0, 250.0)).unwrap();
            assert_eq!(card.y + card.h >= 330, footer);
            assert!(card.y + card.h >= 290);
        }
    }

    const TITLE: RectI = RectI { x: 1, y: 1, w: 6, h: 4 };

    fn delayed_picker() -> (ParagonGuide, Receiver<NameJob>, SyncSender<(u64, Option<String>)>) {
        let (input, jobs) = mpsc::sync_channel(1);
        let (results, output) = mpsc::sync_channel(1);
        (ParagonGuide::with_reader(NameReader::with_channels(input, output)), jobs, results)
    }

    #[test]
    fn closed_picker_drains_late_title_without_waking_the_board() {
        let (mut guide, jobs, results) = delayed_picker();
        let frame = Frame { pixels: &[0; 16 * 8 * 4], width: 16, height: 8 };
        assert_eq!(guide.reader.title(&frame, TITLE, "board", false), None);
        let old = jobs.try_recv().unwrap();
        guide.poll_background();
        assert!(!guide.needs_update(), "in-flight OCR must not busy-spin the board");
        guide.clear_modal();
        results.send((old.generation, Some("旧盘".into()))).unwrap();
        guide.poll_background();
        assert!(!guide.reader.running && !guide.needs_update());
        assert_eq!(guide.reader.title(&frame, TITLE, "board", false), None);
        let new = jobs.try_recv().unwrap();
        assert_ne!(old.generation, new.generation);
        results.send((new.generation, Some("新盘".into()))).unwrap();
        guide.poll_background();
        assert!(guide.needs_update());
        assert_eq!(guide.reader.title(&frame, TITLE, "board", false), Some("新盘"));
        assert!(!guide.needs_update());
        assert!(jobs.try_recv().is_err());
        guide.clear();
        assert_eq!(guide.reader.title(&frame, TITLE, "board", false), None);
    }

    #[test]
    fn same_pixels_after_reopening_reject_old_reply_and_schedule_only_latest_title() {
        let (mut guide, jobs, results) = delayed_picker();
        let frame = Frame { pixels: &[0; 16 * 8 * 4], width: 16, height: 8 };
        guide.reader.title(&frame, TITLE, "one", false);
        let old = jobs.try_recv().unwrap();
        guide.clear_modal();
        guide.reader.title(&frame, TITLE, "two", true);
        guide.reader.title(&frame, TITLE, "one", false);
        assert!(jobs.try_recv().is_err());
        results.send((old.generation, Some("旧盘".into()))).unwrap();
        guide.poll_background();
        assert!(guide.needs_update(), "a still picker needs one refresh after cancellation");
        assert_eq!(guide.reader.title(&frame, TITLE, "one", false), None);
        let new = jobs.try_recv().unwrap();
        assert_ne!(old.generation, new.generation);
        assert!(!guide.needs_update());
        results.send((new.generation, Some("当前盘".into()))).unwrap();
        guide.poll_background();
        assert_eq!(guide.reader.title(&frame, TITLE, "one", false), Some("当前盘"));
        assert_eq!(guide.reader.title(&frame, TITLE, "one", true), None);
        assert!(jobs.try_recv().is_ok());
    }

    #[test]
    fn refund_press_and_release_discard_the_old_pose_and_in_flight_grid() {
        let mut cells = vec![1; SIDE * SIDE];
        cells[0] = super::super::START;
        let build: Arc<BuildData> = Arc::new(serde_json::from_value(serde_json::json!({
            "bd":"test", "title":"test", "paragonCatalogComplete":true,
            "paragonBoards":{"root":{"name":"起始盘","cells":cells}},
            "variants":[{"name":"test","totalPoints":0,"nodes":[],"paragonTopologyComplete":true,
                "paragon":[{"id":"root","rotation":0,"selected":[[10,10]],"glyphs":[]}]}]
        })).unwrap());
        let size = (SIDE + 1) * 32;
        let center = size / 2;
        let mut pixels = vec![0; size * size * 4];
        for y in center - 14..=center + 14 {
            for x in center - 14..=center + 14 {
                let radius = (x.abs_diff(center) as f32).hypot(y.abs_diff(center) as f32);
                if (radius - 12.0).abs() < 1.1 {
                    let i = (y * size + x) * 4;
                    pixels[i..i + 3].fill(255);
                }
            }
        }
        // Keep exactly the same visible rim throughout, including after refund.
        // Pixel matching alone would accept a reply captured before the press.
        let frame = Frame { pixels: &pixels, width: size, height: size };
        let field = Field { clip: RectI { x: 0, y: 0, w: size as i32, h: size as i32 }, full: true };
        let solved = || Solution::Grid(Some(GridSolution {
            alignment: Alignment { x: 32., y: 32., step_x: 32., step_y: 32. },
            matches: vec![(0, 0, "root".into(), 0, 1.)],
            origin: Some((0, 0)),
        }));
        let update = |guide: &mut ParagonGuide, pressed| {
            let cursor = (center as f32, size as f32 * 0.972);
            guide.update(&frame, field, &build, &build.variants[0], true, cursor, pressed)
        };
        // A partial build may mark its own visible nodes, never a guessed
        // attachment. Changing the requested rotation invalidates the match.
        let mut partial = build.variants[0].clone();
        partial.paragon_topology_complete = false;
        partial.paragon_partial = true;
        let (mut single, _, _) = delayed_picker();
        single.enable_background(build.clone(), 0).unwrap();
        let search = single.search.as_mut().unwrap();
        search.observe(&frame, field, None);
        search.result = Some(solved());
        let view = single.update(&frame, field, &build, &partial, true, (0., 0.), false);
        assert_eq!(view.marks.len(), 1);
        assert!(view.portals.is_empty());
        partial.paragon[0].rotation = 1;
        assert!(single.update(&frame, field, &build, &partial, true, (0., 0.), false).marks.is_empty());
        let (mut guide, _, _) = delayed_picker();
        guide.enable_background(build.clone(), 0).unwrap();
        let search = guide.search.as_mut().unwrap();
        search.observe(&frame, field, None);
        search.result = Some(solved());
        assert_eq!(update(&mut guide, false).marks.len(), 1);

        let (started, entered) = mpsc::channel();
        let (finish, wait) = mpsc::channel();
        guide.search.as_mut().unwrap().worker.submit(move |_| {
            started.send(()).unwrap();
            wait.recv().unwrap();
            solved()
        });
        entered.recv_timeout(Duration::from_secs(2)).unwrap();
        for pressed in [true, false] {
            assert!(update(&mut guide, pressed).marks.is_empty());
            assert!(guide.tracking.pose.is_none() && guide.tracking.connections.is_empty());
        }
        finish.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while !guide.search.as_ref().unwrap().worker.ready() {
            guide.poll_background();
            assert!(Instant::now() < deadline);
            thread::yield_now();
        }
        assert!(!guide.needs_update());
        assert!(update(&mut guide, false).marks.is_empty());
        guide.search.as_mut().unwrap().result = Some(solved());
        assert_eq!(update(&mut guide, false).marks.len(), 1, "fresh evidence must recover");
    }

    #[test]
    fn failed_title_retries_after_backoff_and_a_stopped_worker_cannot_keep_waking() {
        let (mut guide, jobs, results) = delayed_picker();
        let frame = Frame { pixels: &[0; 16 * 8 * 4], width: 16, height: 8 };
        guide.reader.title(&frame, TITLE, "one", false);
        results.send((jobs.try_recv().unwrap().generation, None)).unwrap();
        guide.poll_background();
        guide.reader.title(&frame, TITLE, "one", false);
        assert!(!guide.needs_update() && jobs.try_recv().is_err());
        guide.reader.last.as_mut().unwrap().1 -= Duration::from_secs(2);
        assert!(guide.needs_update());
        guide.reader.title(&frame, TITLE, "one", false);
        assert!(jobs.try_recv().is_ok() && !guide.needs_update());
        drop(results);
        guide.poll_background();
        assert!(!guide.reader.running && !guide.needs_update());
    }

    #[test]
    fn controller_picker_cannot_reuse_a_mouse_gate_without_a_visible_board() {
        let selection: crate::desktop_session::Selection = serde_json::from_str(
            include_str!("../../../../test/fixtures/paragon/25bm-v5.json")).unwrap();
        let build = &selection.build;
        let variant = &build.variants[selection.variant];
        let (mut guide, jobs, results) = delayed_picker();
        let mut image = image::open("../../test/fixtures/paragon/eternal-paragon-center.png").unwrap().into_rgba8();
        for p in image.pixels_mut() { p.0.swap(0, 2); }
        let (w, h) = (2560usize, 1440usize);
        let cursor = (2094., 663.);
        let update = |guide: &mut ParagonGuide, pixels: &[u8]| {
            let frame = Frame { pixels, width: w, height: h };
            let class = crate::ClassFrame::new(pixels, w, h).unwrap();
            let crate::scene::Scene::Paragon(field) = crate::scene::classify(&frame, class)
                else { panic!("expected a board or picker"); };
            guide.update(&frame, field, build, variant, true, cursor, false)
        };
        let board = update(&mut guide, image.as_raw());
        assert_eq!(board.portals.len(), 1);
        // Same screen, same pointer. Neither picker shows a centred board.
        let picker = |controller| {
            let mut pixels = vec![0; w*h*4];
            let mut paint = |cx: usize, cy: usize, dx, dy, bgr: [u8;3]| {
                for y in cy-dy..=cy+dy {
                    for x in cx-dx..=cx+dx {
                        let i = (y*w+x)*4;
                        pixels[i..i+3].copy_from_slice(&bgr);
                    }
                }
            };
            paint(2119, 163, 336, 10, [200;3]);
            if controller {
                paint(2017,1260,12,12,[63,188,237]);
                paint(2155,1260,12,12,[55,48,224]);
            } else {
                for x in [2019,2217] {
                    paint(x,1256,84,24,[40,40,170]);
                }
            }
            pixels
        };
        let mouse = picker(false);
        let pad = picker(true);
        update(&mut guide, &mouse);
        let title = jobs.try_recv().unwrap();
        results.send((title.generation,Some("血怒".into()))).unwrap();
        guide.poll_background();
        let first = update(&mut guide, &mouse);
        assert_eq!(first.controls.len(), 2);
        let handed = update(&mut guide, &pad);
        assert!(handed.controls.is_empty());
        if let Ok(next) = jobs.try_recv() {
            results.send((next.generation, Some("血怒".into()))).unwrap();
            guide.poll_background();
        }
        let again = update(&mut guide, &pad);
        assert!(again.controls.is_empty() && guide.source.is_none(),
            "controller has no centred gate but got {:?} {:?}", again.instruction, again.controls);
        // Isolate the return transition by supplying a solved gate. Only the
        // picker artwork and title reply are simulated; this is not a test of
        // the controller lattice solver or of physical input.
        guide.source = board.portals.first().cloned();
        update(&mut guide, &pad);
        let next = jobs.try_recv().unwrap();
        results.send((next.generation, Some("血怒".into()))).unwrap();
        guide.poll_background();
        let confirmed = update(&mut guide, &pad);
        assert!(confirmed.instruction.as_deref().unwrap().contains("按 Y 预览"));
        let [_, preview] = confirmed.controls.as_slice() else { panic!("expected name and Y action") };
        // Keep a 3px stroke outside the Y badge and away from B.
        assert!(preview.x + 3 < 2017 - 12 && preview.y + 3 < 1260 - 12);
        assert!(preview.x + preview.w - 3 > 2017 + 12 && preview.y + preview.h - 3 > 1260 + 12);
        assert!(preview.x + preview.w + 3 < 2155 - 12);
        let back = update(&mut guide, &mouse);
        assert!(back.controls.is_empty() && guide.source.is_none());
    }

    #[test]
    fn controller_picker_requires_both_action_badges_and_the_panel_header() {
        let (w, h) = (1280usize, 720usize);
        let mut pixels = vec![0; w * h * 4];
        let panel = w as f32 - h as f32 * 0.306;
        let picker = |pixels: &[u8]| {
            let frame = Frame { pixels, width: w, height: h };
            ParagonGuide::modal_field(&frame).and_then(|field| modal(&frame, field))
        };
        for (x, y, half_width, color) in [
            (panel, h as f32 * 0.113, 170, [200, 200, 200]),
            (w as f32 - h as f32 * 0.377, h as f32 * 0.875, 5, [63, 188, 237]),
            (w as f32 - h as f32 * 0.281, h as f32 * 0.875, 5, [55, 48, 224]),
        ] {
            assert!(picker(&pixels).is_none());
            for row in y as usize - 5..=y as usize + 5 {
                for col in x as usize - half_width..=x as usize + half_width {
                    let i = (row * w + col) * 4;
                    pixels[i..i + 3].copy_from_slice(&color);
                }
            }
        }
        assert!(matches!(picker(&pixels), Some(Modal::Picker { controller: true, .. })));
        // A conflicting skill tab cannot override the picker controls.
        for y in 22..=36 {
            for x in 605..=625 {
                pixels[(y * w + x) * 4 + 2] = 180;
            }
        }
        let frame = Frame { pixels: &pixels, width: w, height: h };
        assert!(matches!(frame.tree_tab(true), Some(crate::paragon::CharacterTab::Skills(_))));
        let class = crate::character_class::ClassFrame::new(&pixels, w, h).unwrap();
        let field = ParagonGuide::modal_field(&frame).unwrap();
        assert_eq!(crate::scene::classify(&frame, class), crate::scene::Scene::Paragon(field));
    }

    // Replay a matching controller picker and correctly rotated preview with part of its parent visible.
    // Supply the session selection.json, both screenshots and the packaged OCR runtime.
    #[test]
    #[ignore = "requires D4_PARAGON_SELECTION, D4_PARAGON_PICKER and D4_PARAGON_PREVIEW captures and onnxruntime.dll next to the test executable"]
    fn replay_controller_picker_and_preview() {
        let path = |key| PathBuf::from(std::env::var_os(key).unwrap());
        let selection: crate::desktop_session::Selection = serde_json::from_slice(
            &std::fs::read(path("D4_PARAGON_SELECTION")).unwrap()
        ).unwrap();
        let build = &selection.build;
        let variant = &build.variants[selection.variant];
        let data = Path::new("../../data");
        let _equipment_worker = OcrWorker::start(&data.join("assets/ocr")).unwrap();
        let mut guide = ParagonGuide::new(data);
        for capture in ["D4_PARAGON_PICKER", "D4_PARAGON_PREVIEW"] {
            let mut img = image::open(path(capture)).unwrap().to_rgba8();
            for p in img.pixels_mut() { p.0.swap(0, 2); }
            let frame = Frame { pixels: img.as_raw(), width: img.width() as usize, height: img.height() as usize };
            let class = crate::character_class::ClassFrame::new(frame.pixels, frame.width, frame.height).unwrap();
            let crate::scene::Scene::Paragon(field) = crate::scene::classify(&frame, class)
                else { panic!("expected paragon tab in {capture}"); };
            let update = |g: &mut ParagonGuide, v: &BuildVariant| g.update(&frame, field, build, v, true, (0.0, 0.0), false);
            let mut view = update(&mut guide, variant);
            match modal(&frame, field).unwrap() {
                Modal::Picker { name, preview, controller } => {
                    assert!(controller);
                    let deadline = Instant::now() + Duration::from_secs(5);
                    while guide.reader.running && Instant::now() < deadline {
                        thread::sleep(Duration::from_millis(15));
                        guide.poll_background();
                        if guide.needs_update() {
                            view = update(&mut guide, variant);
                        }
                    }
                    assert_eq!(view.controls, [name, preview]);
                }
                Modal::Preview { rotate, .. } => {
                    let id = &guide.source.as_ref().expect("picker gate").target;
                    let index = variant.paragon.iter().position(|b| &b.id == id).unwrap();
                    let child = &variant.paragon[index];
                    let link = child.connection.as_ref().unwrap();
                    let parent = variant.paragon.iter().find(|b| b.id == link.parent).unwrap();
                    let models = models_for(build);
                    let (_, x, y, pitch) = preview_model(&frame, &models, &PreviewMask::new(&frame,(0.0,0.0))).unwrap();
                    let field = preview_field(&frame);
                    let expected = |board: &ParagonBoard, offset: [i32; 2]| {
                        board.selected.iter().filter_map(|&[r,c]| {
                            let (r,c) = super::super::rotate(r as usize, c as usize, board.rotation);
                            let col = c as i32 + offset[0] * SIDE as i32;
                            let row = r as i32 + offset[1] * SIDE as i32;
                            let (cx,cy) = (x + col as f32 * pitch, y + row as f32 * pitch);
                            (field.covers(cx,cy,&frame) && !preview_title_covers(&frame,cx,cy)).then_some((col,row))
                        }).collect::<std::collections::BTreeSet<_>>()
                    };
                    let child_cells = expected(child, [0,0]);
                    let parent_cells = expected(parent, link.direction.map(|v| -v));
                    let actual = |v: &ParagonView| v.visible_marks(frame.width as i32, frame.height as i32)
                        .map(|(_, (cx,cy))| (((cx - 0.5 - x) / pitch).round() as i32,
                                              ((cy - 0.5 - y) / pitch).round() as i32))
                        .collect::<std::collections::BTreeSet<_>>();
                    assert!(!child_cells.is_empty() && !parent_cells.is_empty());
                    assert_eq!(actual(&view), &child_cells | &parent_cells);
                    assert_eq!(view.marks.len(), child_cells.len() + parent_cells.len());
                    println!("child={} parent={}", child_cells.len(), parent_cells.len());
                    let mut turned = variant.clone();
                    turned.paragon[index].rotation = (child.rotation + 1) % 4;
                    let wrong = update(&mut guide, &turned);
                    assert_eq!(actual(&wrong), parent_cells);
                    assert_eq!(wrong.controls, [rotate]);
                    guide.clear();
                    let direct = actual(&update(&mut guide, variant));
                    assert!(child_cells.is_subset(&direct));
                    assert!(direct == child_cells || direct == actual(&view));
                    println!("direct preview matched {} cells", direct.len());
                }
            }
        }
    }

    #[test]
    fn tooltip_requires_two_matching_rails_and_a_flat_panel() {
        let (width, height) = (1024, 576);
        let mut pixels = vec![10; width * height * 4];
        for y in 140..275 {
            for x in 300..=570 {
                let value = if x <= 302 || x >= 568 { 82 } else { 36 };
                let i = (y * width + x) * 4;
                pixels[i..i + 3].fill(value);
            }
        }
        let find = |p: &[u8]| hover_card(&Frame { pixels: p, width, height }, (590.0, 290.0));
        let card = find(&pixels).expect("tooltip");
        assert!(card.x <= 302 && card.x + card.w >= 568);
        assert!(card.y <= 145 && card.y + card.h >= 270);
        for x in 302..568 {
            let i = (306 * width + x) * 4;
            pixels[i..i + 3].fill(72);
        }
        let with_footer = find(&pixels).unwrap();
        assert!(with_footer.y + with_footer.h >= 306);
        // A board-wide horizontal edge below the card is not the action footer.
        for x in 30..1000 {
            let i = (306 * width + x) * 4;
            pixels[i..i + 3].fill(72);
        }
        let above_rail = find(&pixels).unwrap();
        assert!(above_rail.y + above_rail.h < 306);
        for y in 140..275 {
            for x in 568..=570 {
                let i = (y * width + x) * 4;
                pixels[i..i + 3].fill(36);
            }
        }
        assert!(find(&pixels).is_none());
    }

    #[test]
    fn reads_the_board_name_independently_of_its_list_position() {
        assert!(title_matches("战争使者 2/7", "战争使者"));
        assert!(title_matches("战争使者4/9", "战争使者"));
        assert!(!title_matches("武器大师 2/7", "战争使者"));
        assert!(!title_matches("战争使者额外 2/7", "战争使者"));
    }
}

#[cfg(test)]
mod preview_replay;
