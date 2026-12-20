use crate::build_data::{BuildData, BuildVariant, ParagonBoard, ParagonDefinition};
use crate::icon_rim::{RimFrame, RimShape};
use crate::matcher::{MatchResult, RectI, ViewKind};
use crate::motion::TreeMotion;
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::{Duration, Instant};

mod guide;
pub use guide::ParagonGuide;
mod labels;
#[cfg(test)]
mod platform_replay;

const SIDE: usize = 21;
const GATE: u8 = 6;
const SOCKET: u8 = 5;
const START: u8 = 7;
const SIDES: [[i32; 2]; 4] = [[0, -1], [1, 0], [0, 1], [-1, 0]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Node,
    Gate,
    Glyph,
}

#[derive(PartialEq)]
pub struct Mark {
    pub x: f32,
    pub y: f32,
    pub pitch: f32,
    pub kind: MarkKind,
    pub label: Option<String>,
}

#[derive(Default, PartialEq)]
pub struct ParagonView {
    pub clip: RectI,
    pub marks: Vec<Mark>,
    pub boards: Vec<String>,
    pub needs_class_confirmation: bool,
    pub instruction: Option<String>,
    pub controls: Vec<RectI>,
    // Keep the measured map fixed while the overlay catches up between captures.
    display_offset: (f32, f32),
    hover_rect: Option<RectI>,
    full_board: bool,
    portals: Vec<Portal>,
    label_boards: Vec<labels::LabelBoard>,
}

impl ParagonView {
    pub fn visible_marks(
        &self,
        width: i32,
        height: i32,
    ) -> impl Iterator<Item = (&Mark, (f32, f32))> {
        self.marks
            .iter()
            .filter_map(move |mark| self.screen_position(mark, width, height).map(|p| (mark, p)))
    }

    fn screen_position(&self, mark: &Mark, width: i32, height: i32) -> Option<(f32, f32)> {
        let (x, y) = (
            mark.x + self.display_offset.0,
            mark.y + self.display_offset.1,
        );
        if x < self.clip.x as f32
            || x >= (self.clip.x + self.clip.w) as f32
            || y < self.clip.y as f32
            || y >= (self.clip.y + self.clip.h) as f32
            || (self.full_board && x > width as f32 * 0.775 && y < height as f32 * 0.138)
        {
            return None;
        }
        if let Some(card) = self.hover_rect {
            // Captions can move independently. Never discard a visible
            // gate or glyph because its old caption position is covered.
            let radius = if mark.kind == MarkKind::Gate { mark.pitch * 0.5 + 1.0 } else { mark.pitch * 0.48 };
            if x + radius >= card.x as f32
                && x - radius <= (card.x + card.w) as f32
                && y + radius >= card.y as f32
                && y - radius <= (card.y + card.h) as f32
            {
                return None;
            }
        }
        Some((x, y))
    }
}

#[derive(Clone, PartialEq)]
struct Portal {
    target: String,
    side: usize,
    x: f32,
    y: f32,
    pitch: f32,
}

pub struct Frame<'a> {
    pub pixels: &'a [u8],
    pub width: usize,
    pub height: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub clip: RectI,
    full: bool,
}

#[derive(Clone, Copy)]
pub enum CharacterTab {
    Equipment,
    Skills(ViewKind),
    Paragon(Field),
}

impl Field {
    fn covers(self, x: f32, y: f32, frame: &Frame<'_>) -> bool {
        x >= self.clip.x as f32
            && y >= self.clip.y as f32
            && x < (self.clip.x + self.clip.w) as f32
            && y < (self.clip.y + self.clip.h) as f32
            && !(self.full && x > frame.width as f32 * 0.775 && y < frame.height as f32 * 0.138)
    }
}

struct Grid {
    x: f32,
    y: f32,
    pitch: f32,
    cols: usize,
    rows: usize,
    cells: Vec<Option<Cell>>,
}

struct Alignment {
    x: f32,
    y: f32,
    step_x: f32,
    step_y: f32,
}

impl Alignment {
    fn pitch(&self) -> f32 {
        (self.step_x + self.step_y) * 0.5
    }

    fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (self.x + x as f32 * self.step_x, self.y + y as f32 * self.step_y)
    }
}

#[derive(Clone, Copy)]
struct Cell {
    presence: f32,
    blue: f32,
    gold: f32,
}

struct Rotated<'a> {
    id: &'a str,
    rotation: u8,
    cells: [u8; SIDE * SIDE],
}

type GridFit<'a> = (Alignment, Vec<Match<'a>>, Option<(i32, i32)>);

struct Match<'a> {
    x: i32,
    y: i32,
    board: &'a Rotated<'a>,
    score: f32,
}

struct PlannedBoard<'a> {
    board: &'a ParagonBoard,
    position: [i32; 2],
    neighbors: [Option<usize>; 4],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Gate {
    Empty,
    Inactive,
    Active,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConnectionState {
    Unknown,
    Aligned,
    Linked,
    Empty,
    Pending(bool),
    Conflict,
}

impl Frame<'_> {
    // Sample the playfield itself. The mouse can complete a short drag between
    // two captured frames, and wheel zoom has no pressed-button state.
    fn board_stamp(&self, field: Field) -> [u8; 512] {
        let clip = field.clip;
        std::array::from_fn(|i| {
            let x = clip.x + (2 * (i as i32 % 32) + 1) * clip.w / 64;
            let y = clip.y + (2 * (i as i32 / 32) + 1) * clip.h / 32;
            self.neutral(x as usize, y as usize)
        })
    }

    fn neutral(&self, x: usize, y: usize) -> u8 {
        let i = (y * self.width + x) * 4;
        // A saturated red particle has little energy in green and blue.
        self.pixels[i].min(self.pixels[i + 1])
    }

    fn rgb(&self, x: usize, y: usize) -> (f32, f32, f32) {
        let offset = (y * self.width + x) * 4;
        (
            self.pixels[offset + 2] as f32,
            self.pixels[offset + 1] as f32,
            self.pixels[offset] as f32,
        )
    }

    #[cfg(test)]
    pub fn character_tab(&self) -> Option<CharacterTab> {
        self.tree_tab(true)
            .or_else(|| self.tree_tab(false))
            .or_else(|| self.equipment_tab())
    }

    // The selected red tab remains fixed while the canvas moves or zooms.
    pub fn tree_tab(&self, full: bool) -> Option<CharacterTab> {
        if self.width < 300 || self.height < 220 || self.pixels.len() != self.width * self.height * 4 {
            return None;
        }
        let (w, h) = (self.width as f32, self.height as f32);
        let (paragon_x, skills_x, y) = if full {
            (w * 0.5 + h * 0.044, w * 0.5 - h * 0.035, h * 0.040)
        } else {
            (w - h * 0.280, w - h * 0.360, h * 0.101)
        };
        let tab_highlight = |x| {
            let edge = h * 0.028;
            self.tab_red(x, y)
                .max(self.tab_red(x - edge, y))
                .max(self.tab_red(x + edge, y))
        };
        let paragon = tab_highlight(paragon_x);
        let skills = tab_highlight(skills_x);
        if skills >= 35.0 && skills - paragon >= 27.0 {
            return Some(CharacterTab::Skills(if full { ViewKind::Fullscreen } else { ViewKind::Panel }));
        }
        if paragon < 35.0 || paragon - skills < 27.0 {
            return None;
        }
        let (left, top, right, bottom) = if full {
            (h * 0.364, h * 0.070, w * 0.992, h * 0.941)
        } else {
            (w - h * 0.625, h * 0.218, w - h * 0.021, h * 0.788)
        };
        Some(CharacterTab::Paragon(Field {
            full,
            clip: RectI {
                x: left.round() as i32,
                y: top.round() as i32,
                w: (right - left).round() as i32,
                h: (bottom - top).round() as i32,
            },
        }))
    }

    pub fn equipment_tab(&self) -> Option<CharacterTab> {
        if self.width < 300 || self.height < 220 || self.pixels.len() != self.width * self.height * 4 {
            return None;
        }
        let (w, h) = (self.width as f32, self.height as f32);
        let equipment = self.tab_red(w - h * 0.237, h * 0.028);
        let next_tab = self.tab_red(w - h * 0.185, h * 0.028);
        (equipment >= 35.0 && equipment - next_tab >= 27.0).then_some(CharacterTab::Equipment)
    }

    fn tab_red(&self, x: f32, y: f32) -> f32 {
        let mut total = 0.0;
        for row in -4..=4 {
            for col in -8..=8 {
                let px = (x + col as f32 * self.height as f32 / 700.0).round() as usize;
                let py = (y + row as f32 * self.height as f32 / 460.0).round() as usize;
                if px < self.width && py < self.height {
                    let (r, g, b) = self.rgb(px, py);
                    total += (r - g.max(b)).max(0.0);
                }
            }
        }
        total / 153.0
    }

    fn cell(&self, x: f32, y: f32, pitch: f32, field: Field) -> Option<Cell> {
        let reach = pitch * 0.20;
        if !field.covers(x - reach, y - reach, self) || !field.covers(x + reach, y + reach, self)
            || !field.covers(x + reach, y - reach, self)
        {
            return None;
        }
        let mut intensity = 0.0;
        let mut blue = 0.0;
        let mut gold = 0.0;
        for row in -2..=2 {
            for col in -2..=2 {
                let px = (x + col as f32 * pitch * 0.078).round() as usize;
                let py = (y + row as f32 * pitch * 0.078).round() as usize;
                let (r, g, b) = self.rgb(px, py);
                intensity += (r + g + b) / 3.0;
                blue += (b - r).max(0.0);
                gold += (g.min(r) - b).max(0.0);
            }
        }
        Some(Cell {
            presence: ((intensity / 25.0 - 27.0) / 15.0).clamp(-0.70, 1.0),
            blue: (blue / 25.0 - 9.0).clamp(0.0, 35.0) / 35.0,
            gold: (gold / 25.0 - 10.0).clamp(0.0, 40.0) / 40.0,
        })
    }

    fn profiles(&self, field: Field, stride: usize, visible: &impl Fn(f32, f32, f32) -> bool) -> (Vec<f32>, Vec<f32>) {
        let rect = field.clip;
        let w = (rect.w as usize).div_ceil(stride);
        let h = (rect.h as usize).div_ceil(stride);
        let (mut xs, mut ys) = (vec![0.0; w], vec![0.0; h]);
        for (iy, total) in ys.iter_mut().enumerate() {
            let y = rect.y as usize + iy * stride;
            for (ix, sum) in xs.iter_mut().enumerate() {
                let x = rect.x as usize + ix * stride;
                if field.covers(x as f32, y as f32, self) && visible(x as f32, y as f32, 0.0) {
                    let (r, g, b) = self.rgb(x, y);
                    let strength = ((r.min(g.max(b)) + g + b) / 3.0 - 30.0).clamp(0.0, 125.0);
                    *sum += strength;
                    *total += strength;
                }
            }
        }
        (xs, ys)
    }

    fn grid(&self, field: Field) -> Option<Grid> {
        self.grid_with_pitch(field, None)
    }

    fn grid_with_pitch(&self, field: Field, known: Option<f32>) -> Option<Grid> {
        self.grid_visible(field, known, |_, _, _| true)
    }

    fn grid_visible(&self, field: Field, known: Option<f32>, visible: impl Fn(f32, f32, f32) -> bool) -> Option<Grid> {
        // A pan preserves cell spacing. At large zoom five-pixel sampling
        // still gives more than sixteen samples per cell on each axis.
        let stride = (self.height / if known.is_some() { 270 } else { 540 }).max(2);
        let (mut xs, mut ys) = self.profiles(field, stride, &visible);
        let size = self.height as f32;
        let radius = (size * 0.047 / stride as f32).round() as usize;
        taper(&mut xs, radius);
        taper(&mut ys, radius);
        let nx = xs.iter().map(|v| v.abs()).sum::<f32>().max(1.0);
        let ny = ys.iter().map(|v| v.abs()).sum::<f32>().max(1.0);
        let evaluate = |step| {
            let advance = TAU * stride as f32 / step;
            let (ax, px) = periodic(&xs, advance);
            let (ay, py) = periodic(&ys, advance);
            let (ax, ay) = (ax / nx, ay / ny);
            (ax + ay + ax.min(ay) * 0.4, ax.min(ay), px, py)
        };
        let pitch = known.unwrap_or_else(|| search_pitch(size, |step| evaluate(step).0));
        let (strength, weakest, px, py) = evaluate(pitch);
        if weakest < 0.12 || strength < 0.60 {
            return None;
        }

        let rect = field.clip;
        let x = rect.x as f32 + (px * pitch / TAU).rem_euclid(pitch);
        let y = rect.y as f32 + (py * pitch / TAU).rem_euclid(pitch);
        let cols = ((rect.x + rect.w) as f32 - x).div_euclid(pitch) as usize + 1;
        let rows = ((rect.y + rect.h) as f32 - y).div_euclid(pitch) as usize + 1;
        let mut cells = Vec::with_capacity(cols * rows);
        for row in 0..rows {
            for col in 0..cols {
                let (cx, cy) = (x + col as f32 * pitch, y + row as f32 * pitch);
                cells.push(if visible(cx, cy, pitch * 0.44) { self.cell(cx, cy, pitch, field) } else { None });
            }
        }
        Some(Grid { x, y, pitch, cols, rows, cells })
    }

    fn seam(&self, field: Field, anchor: f32, pitch: f32, count: usize, vertical: bool) -> Option<i32> {
        let (along_start, along_end, edge_start, edge_end) = if vertical {
            (field.clip.y, field.clip.y + field.clip.h, field.clip.x, field.clip.x + field.clip.w)
        } else {
            (field.clip.x, field.clip.x + field.clip.w, field.clip.y, field.clip.y + field.clip.h)
        };
        let mut best = (0, 0);
        let reach = (pitch * 0.09).ceil() as i32;
        for i in 0..=count as i32 {
            let position = (anchor + (i as f32 - 0.5) * pitch).round() as i32;
            if position - reach < edge_start || position + reach >= edge_end {
                continue;
            }
            let mut red = 0;
            for along in (along_start..along_end).step_by(5) {
                let is_red = (-reach..=reach).step_by(2).any(|delta| {
                    let across = position + delta;
                    let (x, y) = if vertical { (across, along) } else { (along, across) };
                    let (r, g, b) = self.rgb(x as usize, y as usize);
                    r > 70.0 && r - g.max(b) > 38.0
                });
                red += i32::from(is_red);
            }
            if red > best.0 {
                best = (red, i);
            }
        }
        (best.0 * 5 > (along_end - along_start) / 6 && best.0 >= 18).then_some(best.1)
    }

    fn shows_rim(&self, x: f32, y: f32, pitch: f32, gate: bool, field: Field) -> bool {
        const DIRECTIONS: [(f32, f32); 8] = [
            (1.0, 0.0), (0.92388, 0.38268), (std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2),
            (0.38268, 0.92388), (0.0, 1.0), (-0.38268, 0.92388),
            (-std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2), (-0.92388, 0.38268),
        ];
        let (mut visible, mut edges) = (0, 0);
        for sign in [-1.0, 1.0] {
            for (dx, dy) in DIRECTIONS {
                let stretch = if gate { 1.0 / (dx.abs() + dy.abs()) } else { 1.0 };
                let ray = pitch * stretch * sign;
                let (inner, spacing) = if gate { (0.31, 0.036) } else { (0.28, 0.03) };
                let end = inner + 7.0 * spacing;
                if !field.covers(x + dx * ray * end, y + dy * ray * end, self) {
                    continue;
                }
                visible += 1;
                let profile: [f32; 8] = std::array::from_fn(|i| {
                    let radius = ray * (inner + i as f32 * spacing);
                    let (r, g, b) = self.rgb((x + dx * radius) as usize, (y + dy * radius) as usize);
                    r.max(g).max(b)
                });
                if profile.windows(3).any(|s| s[1] - (s[0] + s[2]) * 0.5 >= 8.0) {
                    edges += 1;
                }
            }
        }
        visible >= 8 && edges * 2 >= visible
    }

    fn gate(&self, (x, y): (f32, f32), pitch: f32, field: Field) -> Gate {
        let reach = pitch * 0.52;
        if ![-reach, reach].into_iter().all(|dx| {
            [-reach, reach].into_iter().all(|dy| field.covers(x + dx, y + dy, self))
        }) {
            return Gate::Unknown;
        }
        let sample = |dx: f32, dy: f32| {
            self.rgb((x + dx * pitch).round() as usize, (y + dy * pitch).round() as usize)
        };
        let (mut light, mut dark, mut neutral) = (0, 0, 0);
        for row in -4..=4 {
            for col in -4..=4 {
                let (r, g, b) = sample(col as f32 * 0.045, row as f32 * 0.045);
                light += usize::from(r.min(g).min(b) > 65.0);
                dark += usize::from(r.max(g).max(b) < 47.0);
                neutral += usize::from(r.min(g).min(b) > 46.0);
            }
        }
        if light <= 1 && neutral <= 8 {
            return Gate::Empty;
        }
        if light < 12 || dark < 4 {
            return Gate::Unknown;
        }

        // Allocated gates have a red diamond rim. Sample the sloping edges
        // away from the sparks and the red seam perpendicular to the gate.
        let red_edges = [-1.0, 1.0]
            .into_iter()
            .flat_map(|dx| [-1.0, 1.0].into_iter().map(move |dy| (dx, dy)))
            .filter(|&(dx, dy)| {
                [0.14, 0.18, 0.22, 0.26, 0.30]
                    .into_iter()
                    .filter(|&offset| {
                        [0.39, 0.43, 0.47].into_iter().any(|radius| {
                            let (r, g, b) = sample(dx * offset, dy * (radius - offset));
                            r > 60.0 && r - g.max(b) > 32.0
                        })
                    })
                    .count() >= 2
            })
            .count();
        match red_edges {
            0..=1 if light >= 17 || self.shows_rim(x, y, pitch, true, field) => Gate::Inactive,
            3.. => Gate::Active,
            _ => Gate::Unknown,
        }
    }
}

fn taper(profile: &mut [f32], radius: usize) {
    let mut sums = Vec::with_capacity(profile.len() + 1);
    sums.push(0.0);
    for &value in profile.iter() {
        sums.push(sums.last().unwrap() + value);
    }
    let len = profile.len();
    for (i, value) in profile.iter_mut().enumerate() {
        let lo = i.saturating_sub(radius);
        let hi = (i + radius + 1).min(len);
        *value = (*value - (sums[hi] - sums[lo]) / (hi - lo) as f32)
            * (0.5 - 0.5 * (TAU * i as f32 / len as f32).cos());
    }
}

fn search_pitch(size: f32, evaluate: impl Fn(f32) -> f32) -> f32 {
    let minimum = size * 0.018;
    let maximum = size * 0.103;
    let mut best = (0.0, minimum);
    let step_origin = size * 0.029;
    let coarse_step = 0.35;
    let first = ((minimum - step_origin) / coarse_step).floor() as i32;
    let last = ((maximum - step_origin) / coarse_step).ceil() as i32;
    for i in first..=last {
        let step = step_origin + i as f32 * coarse_step;
        let score = evaluate(step);
        if score > best.0 {
            best = (score, step);
        }
    }
    let initial = best.1;
    for i in -8..=8 {
        let step = initial + i as f32 * 0.045;
        let score = evaluate(step);
        if score > best.0 {
            best = (score, step);
        }
    }
    best.1
}

fn periodic(profile: &[f32], advance: f32) -> (f32, f32) {
    let (s, c) = advance.sin_cos();
    let (mut x, mut y) = (1.0, 0.0);
    let (mut re, mut im) = (0.0, 0.0);
    for &value in profile {
        re += value * x;
        im += value * y;
        (x, y) = (c * x - s * y, s * x + c * y);
    }
    (re.hypot(im), im.atan2(re))
}

fn rotate(row: usize, col: usize, turns: u8) -> (usize, usize) {
    let last = SIDE - 1;
    match turns % 4 {
        0 => (row, col),
        1 => (col, last - row),
        2 => (last - row, last - col),
        _ => (last - col, row),
    }
}

impl<'a> Rotated<'a> {
    fn new(id: &'a str, definition: &ParagonDefinition, rotation: u8) -> Self {
        let mut cells = [0; SIDE * SIDE];
        for (i, &kind) in definition.cells.iter().enumerate() {
            let (row, col) = rotate(i / SIDE, i % SIDE, rotation);
            cells[row * SIDE + col] = kind;
        }
        Self { id, rotation, cells }
    }

    fn occupied_rows(&self) -> [u32; SIDE] {
        std::array::from_fn(|y| {
            (0..SIDE).fold(0, |bits, x| {
                bits | (u32::from(self.cells[y * SIDE + x] != 0) << x)
            })
        })
    }

    fn has_gate(&self, side: usize) -> bool {
        let (x, y) = gate_cell(side);
        self.cells[y as usize * SIDE + x as usize] == GATE
    }
}

fn gate_cell(side: usize) -> (i32, i32) {
    let middle = SIDE as i32 / 2;
    let [dx, dy] = SIDES[side];
    (middle + dx * middle, middle + dy * middle)
}

fn planned_boards<'a>(
    variant: &'a BuildVariant,
    models: &[Rotated<'_>],
) -> Option<Vec<PlannedBoard<'a>>> {
    if !variant.paragon_topology_complete {
        return None;
    }
    let mut plans: Vec<PlannedBoard<'_>> = Vec::new();
    for board in &variant.paragon {
        let model = models.iter().find(|m| m.id == board.id && m.rotation == board.rotation)?;
        if plans.iter().any(|p| p.board.id == board.id) {
            return None;
        }
        let mut neighbors = [None; 4];
        let mut position = None;
        for connection in board.incoming() {
            let side = SIDES.iter().position(|&d| d == connection.direction)?;
            let opposite = (side + 2) % SIDES.len();
            let parent_index = plans.iter().position(|p| p.board.id == connection.parent)?;
            let child_index = plans.len();
            let parent = &mut plans[parent_index];
            let parent_model = models.iter().find(|m| {
                m.id == parent.board.id && m.rotation == parent.board.rotation
            })?;
            if neighbors[opposite].is_some() || parent.neighbors[side].is_some() || !parent_model.has_gate(side) || !model.has_gate(opposite) {
                return None;
            }
            parent.neighbors[side] = Some(child_index);
            neighbors[opposite] = Some(parent_index);
            let [dx, dy] = connection.direction;
            let point = [parent.position[0] + dx, parent.position[1] + dy];
            if position.is_some_and(|p| p != point) {
                return None;
            }
            position = Some(point);
        }
        let position = if let Some(point) = position {
            point
        } else {
            if !plans.is_empty() || !model.cells.contains(&START) {
                return None;
            }
            [0, 0]
        };
        if plans.iter().any(|p| p.position == position) {
            return None;
        }
        plans.push(PlannedBoard { board, position, neighbors });
    }
    Some(plans)
}

fn connections_verified(states: &[ConnectionState; 4]) -> bool {
    states.iter().all(|state| matches!(state, ConnectionState::Empty | ConnectionState::Pending(_) | ConnectionState::Linked))
}

fn connection_states(
    m: &Match<'_>,
    plan: &PlannedBoard<'_>,
    plans: &[PlannedBoard<'_>],
    matches: &[Match<'_>],
    mut known_neighbor: impl FnMut(usize) -> bool,
    mut gate_at: impl FnMut(i32, i32) -> Gate,
) -> [ConnectionState; 4] {
    use ConnectionState as State;
    let mut states = [State::Empty; 4];
    for (side, [dx, dy]) in SIDES.into_iter().enumerate() {
        if !m.board.has_gate(side) {
            continue;
        }
        let (gx, gy) = gate_cell(side);
        let (x, y) = (m.x + gx, m.y + gy);
        let neighbor = matches.iter().find(|n| {
            n.x == m.x + dx * SIDE as i32 && n.y == m.y + dy * SIDE as i32
        });
        let expected = plan.neighbors[side];
        let expected_board = expected.map(|i| plans[i].board);
        if let (Some(expected), Some(actual)) = (expected_board, neighbor) {
            if actual.board.id != expected.id || actual.board.rotation != expected.rotation {
                states[side] = State::Conflict;
                continue;
            }
        }
        let gate = gate_at(x, y);
        let facing = gate_at(x + dx, y + dy);
        if !matches!(gate, Gate::Active | Gate::Inactive) || facing == Gate::Unknown {
            states[side] = State::Unknown;
            continue;
        }
        states[side] = if let Some(index) = expected {
            let expected = plans[index].board;
            if neighbor.is_none() && facing == Gate::Empty && expected.incoming()
                .any(|link| link.parent == plan.board.id)
            {
                State::Pending(gate == Gate::Active)
            } else if gate == Gate::Active && facing == Gate::Active {
                if neighbor.is_some() || known_neighbor(index) { State::Linked } else { State::Unknown }
            } else if neighbor.is_some()
                && matches!((gate, facing), (Gate::Active, Gate::Inactive) | (Gate::Inactive, Gate::Active))
            {
                // A newly attached pair can show only one red gate rim. The
                // matched board IDs and rotations still locate the guide cells.
                State::Aligned
            } else if facing == Gate::Empty && neighbor.is_some() {
                State::Unknown
            } else {
                State::Conflict
            }
        } else {
            let empty = match facing {
                Gate::Empty => neighbor.is_none_or(|n| !n.board.has_gate((side + 2) % SIDES.len())),
                Gate::Inactive => neighbor.is_some_and(|n| n.board.has_gate((side + 2) % SIDES.len())),
                Gate::Active => gate == Gate::Inactive
                    && neighbor.is_some_and(|n| n.board.has_gate((side + 2) % SIDES.len())),
                Gate::Unknown => false,
            };
            if empty {
                State::Empty
            } else if gate == Gate::Active && facing == Gate::Active {
                State::Conflict
            } else {
                State::Unknown
            }
        };
    }
    states
}

impl Grid {
    fn score(&self, x: i32, y: i32, model: &Rotated<'_>) -> Option<f32> {
        self.score_board(x, y, model, false)
    }

    fn score_board(&self, x: i32, y: i32, model: &Rotated<'_>, preview: bool) -> Option<f32> {
        let xmin = (-x).max(0) as usize;
        let ymin = (-y).max(0) as usize;
        let xmax = (self.cols as i32 - x).clamp(0, SIDE as i32) as usize;
        let ymax = (self.rows as i32 - y).clamp(0, SIDE as i32) as usize;
        if xmin >= xmax || ymin >= ymax {
            return None;
        }
        let (mut yes, mut no, mut color) = (0.0, 0.0, 0.0);
        let (mut positives, mut negatives) = (0, 0);
        for r in ymin..ymax {
            for c in xmin..xmax {
                let sample = self.cells[(y + r as i32) as usize * self.cols + (x + c as i32) as usize];
                let Some(cell) = sample else { continue };
                let kind = model.cells[r * SIDE + c];
                if kind == 0 {
                    no += cell.presence;
                    negatives += 1;
                } else {
                    yes += cell.presence;
                    positives += 1;
                    color += match kind {
                        2 => cell.blue * 0.18 - cell.gold * 0.10,
                        3 | 4 | SOCKET => cell.gold * 0.14 - cell.blue * 0.10,
                        1 => -(cell.blue + cell.gold) * 0.10,
                        _ => 0.0,
                    };
                }
            }
        }
        if positives < 13 || negatives < 15 || positives + negatives < 53 {
            return None;
        }
        let yes = yes / positives as f32;
        let no = no / negatives as f32;
        let contrast = yes - no;
        let (max_background, min_contrast) = if preview { (0.67, 0.36) } else { (0.12, 0.90) };
        if yes < 0.63 || no > max_background || contrast < min_contrast {
            return None;
        }
        Some(contrast + color / positives as f32 + ((positives + negatives) as f32 / 235.0).min(1.0) * 0.28)
    }

    fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (self.x + x as f32 * self.pitch, self.y + y as f32 * self.pitch)
    }
}

fn match_boards<'a>(
    grid: &Grid,
    models: &'a [Rotated<'a>],
    sx: Option<i32>,
    sy: Option<i32>,
) -> Vec<Match<'a>> {
    let origins = |length, seam: Option<i32>| {
        (3 - SIDE as i32..=length as i32 - 3)
            .filter(move |i| seam.is_none_or(|s| (i - s).rem_euclid(SIDE as i32) == 0))
    };
    let mut matches = Vec::new();
    for y in origins(grid.rows, sy) {
        for x in origins(grid.cols, sx) {
            if let Some(best) = match_board(grid, models, x, y) {
                matches.push(best);
            }
        }
    }
    matches.sort_unstable_by(|a, b| b.score.total_cmp(&a.score));
    matches
}

fn match_board<'a>(grid: &Grid, models: &'a [Rotated<'a>], x: i32, y: i32) -> Option<Match<'a>> {
    let mut best = None;
    let mut rival = f32::MIN;
    for board in models {
        if let Some(score) = grid.score(x, y, board) {
            if best.as_ref().is_none_or(|m: &Match<'_>| score > m.score) {
                if let Some(previous) = &best {
                    rival = previous.score;
                }
                best = Some(Match { x, y, board, score });
            } else {
                rival = rival.max(score);
            }
        }
    }
    best.filter(|m| m.score - rival > 0.12)
}

fn median(values: &mut [f32]) -> f32 {
    values.sort_unstable_by(f32::total_cmp);
    values[values.len() / 2]
}

fn fit_axis(samples: &[(i32, f32)], anchor: f32, pitch: f32) -> (f32, f32) {
    if samples.len() < 4 {
        return (anchor, pitch);
    }
    let mut slopes = Vec::new();
    for (i, &(cell, offset)) in samples.iter().enumerate() {
        for &(other_cell, other_offset) in &samples[..i] {
            let span = cell - other_cell;
            if span.abs() >= 4 {
                slopes.push((offset - other_offset) / span as f32);
            }
        }
    }
    let correction = if slopes.is_empty() { 0.0 } else { median(&mut slopes).clamp(-pitch * 0.045, pitch * 0.045) };
    let mut offsets: Vec<_> = samples.iter().map(|&(cell, delta)| delta - correction * cell as f32).collect();
    (anchor + median(&mut offsets), pitch + correction)
}

fn board_rail(
    frame: &Frame<'_>,
    field: Field,
    position: f32,
    along: f32,
    pitch: f32,
    vertical: bool,
    visible: &impl Fn(f32, f32, f32) -> bool,
) -> Option<f32> {
    let reach = (pitch * 0.58).round() as i32;
    let mut best = (0.0, 0.0);
    for offset in -reach..=reach {
        let across = position + offset as f32;
        let mut count = 0;
        let mut sum = 0.0;
        let mut red = 0;
        for cell in (1..20).filter(|cell| *cell != 10) {
            let axis = along + cell as f32 * pitch;
            let (x, y) = if vertical { (across, axis) } else { (axis, across) };
            if field.covers(x, y, frame) && visible(x, y, 0.0) {
                count += 1;
                let (r, g, b) = frame.rgb(x.round() as usize, y.round() as usize);
                let strength = r - g.max(b);
                if r > 65.0 && strength > 33.0 {
                    sum += strength;
                    red += 1;
                }
            }
        }
        if count >= 10 && red * 2 >= count {
            let score = sum / count as f32;
            if score > best.0 {
                best = (score, across);
            }
        }
    }
    (best.0 > 0.0).then_some(best.1)
}

fn refine_grid(frame: &Frame<'_>, field: Field, grid: &Grid, boards: &[Match<'_>]) -> Alignment {
    refine_grid_visible(frame, field, grid, boards, |_, _, _| true)
}

fn refine_grid_visible(frame: &Frame<'_>, field: Field, grid: &Grid, boards: &[Match<'_>],
                       visible: impl Fn(f32, f32, f32) -> bool) -> Alignment {
    let rims = RimFrame { pixels: frame.pixels, width: frame.width, height: frame.height };
    let scale = grid.pitch * 0.39 / 16.7;
    let mut samples: Vec<(i32, f32, i32, f32, f32)> = Vec::new();
    let mut visited = 0;
    'boards: for m in boards {
        for (i, &kind) in m.board.cells.iter().enumerate() {
            if kind != 1 {
                continue;
            }
            let (col, row) = (m.x + (i % SIDE) as i32, m.y + (i / SIDE) as i32);
            let (x, y) = grid.point(col, row);
            let margin = grid.pitch * 0.48;
            if !visible(x, y, margin) || !field.covers(x - margin, y - margin, frame) || !field.covers(x + margin, y + margin, frame)
                || !field.covers(x + margin, y - margin, frame)
            {
                continue;
            }
            visited += 1;
            if visited % 5 != 1 {
                continue;
            }
            if let Some((rim, _)) = rims.locate(RimShape::Circle, x, y, scale) {
                let (dx, dy) = (rim.x - x, rim.y - y);
                if dx.hypot(dy) <= grid.pitch * 0.145 {
                    samples.push((col, dx, row, dy, rim.rx));
                }
            }
            if samples.len() == 18 {
                break 'boards;
            }
        }
    }
    // Every plain node on a board shares one rim radius. A fit that locked onto a
    // different feature - an outer socket ring, a neighbouring cell border - reports
    // a visibly different radius, and its centre would drag the pitch fit, so drop
    // those before fitting.
    if samples.len() >= 4 {
        let mut radii: Vec<f32> = samples.iter().map(|s| s.4).collect();
        let typical = median(&mut radii);
        let tolerance = (typical * 0.05).max(1.2);
        samples.retain(|s| (s.4 - typical).abs() <= tolerance);
    }
    let xs: Vec<(i32, f32)> = samples.iter().map(|s| (s.0, s.1)).collect();
    let ys: Vec<(i32, f32)> = samples.iter().map(|s| (s.2, s.3)).collect();
    let (mut x, mut step_x) = fit_axis(&xs, grid.x, grid.pitch);
    let (mut y, mut step_y) = fit_axis(&ys, grid.y, grid.pitch);
    // The dormant board has dim rims. Its two outer rails can still give
    // the origin and pitch even when the fit has too few good node samples.
    if samples.len() < 6 {
        for vertical in [true, false] {
            if let Some((origin, pitch)) = boards.iter().find_map(|m| {
                let (bx, by) = grid.point(m.x, m.y);
                let (across, along, index) = if vertical { (bx, by, m.x) } else { (by, bx, m.y) };
                let first = board_rail(frame, field, across - grid.pitch * 0.5, along, grid.pitch, vertical, &visible)?;
                let last = board_rail(frame, field, across + grid.pitch * 20.5, along, grid.pitch, vertical, &visible)?;
                let pitch = (last - first) / SIDE as f32;
                ((pitch / grid.pitch - 1.0).abs() < 0.06)
                    .then_some((first + (0.5 - index as f32) * pitch, pitch))
            }) {
                if vertical {
                    (x, step_x) = (origin, pitch);
                } else {
                    (y, step_y) = (origin, pitch);
                }
            }
        }
    }
    Alignment { x, y, step_x, step_y }
}

fn models_for(build: &BuildData) -> Vec<Rotated<'_>> {
    build.paragon_boards.iter().filter(|(_, board)| board.cells.len() == SIDE * SIDE)
        .flat_map(|(id, board)| (0..4).map(|rotation| Rotated::new(id, board, rotation)))
        .collect()
}

// Each bit is one cell of the rotated guide. All boards vote for the same
// translation, including boards that are only partly inside the viewport.
struct Atlas {
    boards: Vec<([i32; 2], [u32; SIDE])>,
    min: [i32; 2],
    max: [i32; 2],
}

impl Atlas {
    fn new(plans: &[PlannedBoard<'_>], models: &[Rotated<'_>]) -> Self {
        let boards: Vec<_> = plans
            .iter()
            .map(|plan| {
                // planned_boards has already validated these definitions.
                let model = models
                    .iter()
                    .find(|m| m.id == plan.board.id && m.rotation == plan.board.rotation)
                    .unwrap();
                let rows = model.occupied_rows();
                (plan.position.map(|v| v * SIDE as i32), rows)
            })
            .collect();
        let min =
            std::array::from_fn(|axis| boards.iter().map(|(p, _)| p[axis]).min().unwrap_or(0));
        let max =
            std::array::from_fn(|axis| boards.iter().map(|(p, _)| p[axis]).max().unwrap_or(0));
        Self { boards, min, max }
    }

    fn empty_tile(&self, col: i32, row: i32) -> bool {
        self.boards.iter().any(|([left, top], rows)| {
            let (x, y) = (col - left, row - top);
            (0..SIDE as i32).contains(&x)
                && (0..SIDE as i32).contains(&y)
                && rows[y as usize] & (1 << x) == 0
        })
    }

    fn origin(&self, grid: &Grid) -> Option<(i32, i32)> {
        let radius = SIDE as i32 - 1;
        let x0 = -radius - self.max[0];
        let y0 = -radius - self.max[1];
        let width = (grid.cols as i32 - self.min[0] - x0) as usize;
        let height = (grid.rows as i32 - self.min[1] - y0) as usize;
        let seen = grid
            .cells
            .iter()
            .flatten()
            .filter(|c| c.presence > 0.12)
            .count();
        if seen < 20 {
            return None;
        }
        let mut votes = vec![(0u32, 0u32); width * height];
        let mut rows = vec![(0u32, 0u32); grid.rows];
        for x in -radius..grid.cols as i32 {
            // Slide one new column into the right edge of the board window.
            let entering = x + radius;
            for (y, (known, occupied)) in rows.iter_mut().enumerate() {
                let cell = (entering < grid.cols as i32)
                    .then(|| grid.cells[y * grid.cols + entering as usize])
                    .flatten();
                *known = (*known >> 1) | (u32::from(cell.is_some()) << radius);
                *occupied = (*occupied >> 1)
                    | (u32::from(cell.is_some_and(|c| c.presence > 0.12)) << radius);
            }
            for (pos, template) in &self.boards {
                for y in -radius..grid.rows as i32 {
                    let begin = (-y).max(0) as usize;
                    let end = (grid.rows as i32 - y).min(SIDE as i32) as usize;
                    let mut hits = 0;
                    let mut expected = 0;
                    for (i, bits) in template[begin..end].iter().enumerate() {
                        let (known, occupied) = rows[(y + (begin + i) as i32) as usize];
                        hits += (bits & occupied).count_ones();
                        expected += (bits & known).count_ones();
                    }
                    let v =
                        &mut votes[(y - pos[1] - y0) as usize * width + (x - pos[0] - x0) as usize];
                    v.0 += hits;
                    v.1 += expected;
                }
            }
        }
        let (mut best, mut rival, mut index) = (0.0f32, 0.0f32, 0);
        for (i, (hits, expected)) in votes.into_iter().enumerate() {
            if hits < 18 {
                continue;
            }
            let score = 2.0 * hits as f32 / (expected as usize + seen) as f32;
            if score > best {
                rival = best;
                (best, index) = (score, i);
            } else {
                rival = rival.max(score);
            }
        }
        (best >= 0.65 && best - rival >= 0.055)
            .then_some((x0 + (index % width) as i32, y0 + (index / width) as i32))
    }
}

// Compare small patches inside grid cells against the last absolute fit.
// No samples are taken on the four rails, between cells, or over the search UI.
struct NodeReference {
    samples: Vec<(usize, usize, u8)>,
    offset: (i32, i32),
    field: Field,
}

impl NodeReference {
    fn at(frame: &Frame<'_>, field: Field, alignment: &Alignment) -> Self {
        let clip = field.clip;
        let left = ((clip.x as f32 - alignment.x) / alignment.step_x).ceil() as i32;
        let top = ((clip.y as f32 - alignment.y) / alignment.step_y).ceil() as i32;
        let cols = (clip.w as f32 / alignment.step_x).ceil() as i32;
        let rows = (clip.h as f32 / alignment.step_y).ceil() as i32;
        let mut samples = Vec::new();
        for row in top..top + rows {
            for col in left..left + cols {
                let (cx, cy) = alignment.point(col, row);
                for (dx, dy) in [(-0.13, 0.08), (0.09, -0.12)] {
                    let x = (cx + dx * alignment.step_x).round();
                    let y = (cy + dy * alignment.step_y).round();
                    if !field.covers(x, y, frame) {
                        continue;
                    }
                    let (x, y) = (x as usize, y as usize);
                    let value = frame.neutral(x, y);
                    // Dark background is abundant and cannot establish a lock.
                    if value >= 34 {
                        samples.push((x, y, value));
                    }
                }
            }
        }
        Self {
            samples,
            offset: (0, 0),
            field,
        }
    }

    fn agrees(&self, frame: &Frame<'_>) -> bool {
        self.match_error(frame, self.offset, false).is_some()
    }

    // Use the last absolutely located image as the reference for the whole
    // drag. Never accumulate subpixel errors or move marks on cursor input alone.
    fn match_error(&self, frame: &Frame<'_>, offset: (i32, i32), coarse: bool) -> Option<u32> {
        let stride = if coarse {
            (self.samples.len() / 64).max(1)
        } else {
            1
        };
        let (mut seen, mut changed, mut total) = (0, 0, 0u32);
        for &(x, y, value) in self.samples.iter().step_by(stride) {
            let (x, y) = (x as i32 + offset.0, y as i32 + offset.1);
            if !self.field.covers(x as f32, y as f32, frame) {
                continue;
            }
            let difference = frame.neutral(x as usize, y as usize).abs_diff(value);
            seen += 1;
            changed += usize::from(difference > 12);
            total += u32::from(difference.min(32));
        }
        if seen < 24
            || seen * stride * 2 < self.samples.len()
            || (!coarse && changed * 100 >= seen * 14)
        {
            return None;
        }
        Some(total * 256 / seen as u32)
    }

    fn follow_pan(&mut self, frame: &Frame<'_>, delta: (f32, f32)) -> Option<(i32, i32)> {
        let old = self.offset;
        let mut best = old;
        let mut error = u32::MAX;
        // A compositor frame can precede or follow the cursor reading. Search
        // around both possibilities and validate against node interiors.
        for gain in [0.0, 1.0, 1.25] {
            let guess = (
                old.0 + (delta.0 * gain).round() as i32,
                old.1 + (delta.1 * gain).round() as i32,
            );
            for dy in (-12..=12).step_by(4) {
                for dx in (-12..=12).step_by(4) {
                    let candidate = (guess.0 + dx, guess.1 + dy);
                    if let Some(score) = self.match_error(frame, candidate, true) {
                        if score < error {
                            error = score;
                            best = candidate;
                        }
                    }
                }
            }
        }
        let center = best;
        let mut solution = None;
        error = u32::MAX;
        for dy in -3..=3 {
            for dx in -3..=3 {
                let candidate = (center.0 + dx, center.1 + dy);
                if let Some(score) = self.match_error(frame, candidate, false) {
                    if score < error {
                        error = score;
                        solution = Some(candidate);
                    }
                }
            }
        }
        let found = solution?;
        self.offset = found;
        Some((found.0 - old.0, found.1 - old.1))
    }
}

#[cfg(test)]
fn locate<'a>(
    frame: &Frame<'_>,
    field: Field,
    models: &'a [Rotated<'a>],
) -> Option<(Alignment, Vec<Match<'a>>)> {
    let grid = frame.grid(field)?;
    locate_grid(frame, field, models, &grid, None).map(|(a, m, _)| (a, m))
}

fn locate_grid<'a>(
    frame: &Frame<'_>, field: Field, models: &'a [Rotated<'a>], grid: &Grid, atlas: Option<&Atlas>,
) -> Option<GridFit<'a>> {
    if let Some(origin) = atlas.and_then(|a| a.origin(grid)) {
        let matches = match_boards(grid, models, Some(origin.0), Some(origin.1));
        if !matches.is_empty() {
            return Some((refine_grid(frame, field, grid, &matches), matches, Some(origin)));
        }
    }
    let sx = frame.seam(field, grid.x, grid.pitch, grid.cols, true);
    let sy = frame.seam(field, grid.y, grid.pitch, grid.rows, false);
    let mut matches = match_boards(&grid, models, sx, sy);
    // At high zoom an allocated connection can look like a board seam. Let
    // the board's node layout establish the origin when that estimate fails.
    if matches.is_empty() && (sx.is_some() || sy.is_some()) {
        matches = match_boards(&grid, models, None, None);
    }
    let anchor = matches.first()?;
    let (ax, ay) = (anchor.x, anchor.y);
    matches.retain(|m| (m.x - ax) % SIDE as i32 == 0 && (m.y - ay) % SIDE as i32 == 0);
    let alignment = refine_grid(frame, field, &grid, &matches);
    Some((alignment, matches, None))
}

// Keep display compensation separate from the measured pose. A blank-tile
// press permits a bounded preview until the first moving image arrives.
struct DragDisplay {
    cell: (f32, f32),
    start: (f32, f32),
    pointer: (f32, f32),
    pitch: f32,
    history: std::collections::VecDeque<(Instant, (f32, f32))>,
    last_visual: (f32, f32),
    composited: bool,
    blank_press: bool,
    input_started: Option<Instant>,
    last_motion: Instant,
    confirmed: bool,
}

impl DragDisplay {
    fn new(a: &Alignment, field: Field, pointer: (f32, f32), now: Instant) -> Self {
        let cx = (field.clip.x + field.clip.w / 2) as f32;
        let cy = (field.clip.y + field.clip.h / 2) as f32;
        let cell = (
            ((cx - a.x) / a.step_x).round(),
            ((cy - a.y) / a.step_y).round(),
        );
        let start = (a.x + cell.0 * a.step_x, a.y + cell.1 * a.step_y);
        Self {
            cell,
            start,
            pitch: a.pitch(),
            pointer,
            history: Default::default(),
            last_visual: start,
            composited: false,
            blank_press: false,
            input_started: None,
            last_motion: now,
            confirmed: false,
        }
    }

    fn correction(
        &mut self,
        a: &Alignment,
        pointer: (f32, f32),
        now: Instant,
    ) -> Option<(f32, f32)> {
        if (a.pitch() / self.pitch - 1.0).abs() > 0.015 {
            return None;
        }
        // D4 pans 1.2 screen pixels per physical pointer pixel. Check that
        // relationship on each image before using it for the displayed layer.
        let predicted = (
            self.start.0 + (pointer.0 - self.pointer.0) * 1.2,
            self.start.1 + (pointer.1 - self.pointer.1) * 1.2,
        );
        let visual = (a.x + self.cell.0 * a.step_x, a.y + self.cell.1 * a.step_y);
        let distance = |p: (f32, f32), q: (f32, f32)| (p.0 - q.0).hypot(p.1 - q.1);
        while self
            .history
            .front()
            .is_some_and(|(t, _)| now.duration_since(*t) > Duration::from_millis(110))
        {
            self.history.pop_front();
        }
        self.history.push_back((now, predicted));
        let agrees = self
            .history
            .iter()
            .any(|(_, p)| distance(*p, visual) <= self.pitch * 0.17)
            || self
                .history
                .iter()
                .zip(self.history.iter().skip(1))
                .any(|((_, u), (_, v))| {
                    let (dx, dy) = (v.0 - u.0, v.1 - u.1);
                    let frac = (((visual.0 - u.0) * dx + (visual.1 - u.1) * dy)
                        / (dx * dx + dy * dy).max(1.0))
                    .clamp(0.0, 1.0);
                    distance((u.0 + frac * dx, u.1 + frac * dy), visual) <= self.pitch * 0.12
                });
        if !agrees {
            return None;
        }
        if distance(visual, self.last_visual) > 2.0 {
            self.last_motion = now;
            self.last_visual = visual;
            if distance(visual, self.start) > self.pitch * 0.09
                && distance(predicted, self.start) > self.pitch * 0.10
            {
                self.confirmed = true;
            }
        }
        if distance(predicted, self.start) >= 3.0 {
            self.input_started.get_or_insert(now);
        }
        let limit = if self.confirmed
            && now.duration_since(self.last_motion) <= Duration::from_millis(75)
        {
            0.8
        } else if !self.confirmed
            && self.blank_press
            && self
                .input_started
                .is_some_and(|t| now.duration_since(t) <= Duration::from_millis(70))
        {
            // A verified empty tile can start a pan while capture still shows the
            // stationary board. Stop the bounded preview if no node actually moves.
            0.40
        } else {
            return Some((0.0, 0.0));
        };
        // Interpolate in input time, including across a direction change. At
        // submission the game and the layered window both still await presentation.
        // The fast composition plane can otherwise display the cursor ahead of
        // the game image. Follow the recent path, preserving its turning points.
        let at = now - Duration::from_millis(if self.composited { 20 } else { 3 });
        let mut target = self.history.front()?.1;
        for (&(t0, p0), &(t1, p1)) in self.history.iter().zip(self.history.iter().skip(1)) {
            if t1 <= at {
                target = p1;
                continue;
            }
            let mix = at.saturating_duration_since(t0).as_secs_f32()
                / t1.duration_since(t0).as_secs_f32().max(0.0001);
            target = (p0.0 + (p1.0 - p0.0) * mix, p0.1 + (p1.1 - p0.1) * mix);
            break;
        }
        let cap = (self.pitch * limit / distance(target, visual).max(1.0)).min(1.0);
        Some(((target.0 - visual.0) * cap, (target.1 - visual.1) * cap))
    }
}

#[derive(Default)]
struct ParagonTracking {
    atlas: Option<Arc<Atlas>>,
    atlas_verified: bool,
    node_reference: Option<NodeReference>,
    previous_cursor: Option<(f32, f32)>,
    drag_display: Option<DragDisplay>,
    left_was_down: bool,
    composited: bool,
    board_stamp: Option<[u8; 512]>,
    settle_at: Option<Instant>,
    motion: TreeMotion,
    pose: Option<MatchResult>,
    // TreeMotion uses an isotropic transform. Preserve the relative axis steps
    // from the last lattice fit so error does not grow across several boards.
    axis_ratio: f32,
    // Identity can be seen on a different frame from the two active gates.
    identities: HashSet<String>,
    connections: HashMap<String, [ConnectionState; 4]>,
    next_scan: Option<Instant>,
}

impl ParagonTracking {
    fn clear(&mut self) {
        self.atlas = None;
        self.atlas_verified = false;
        self.node_reference = None;
        self.previous_cursor = None;
        self.drag_display = None;
        self.left_was_down = false;
        self.board_stamp = None;
        self.settle_at = None;
        self.motion.reset();
        self.pose = None;
        self.identities.clear();
        self.connections.clear();
        self.next_scan = None;
    }

    #[cfg(test)]
    fn view(
        &mut self,
        frame: &Frame<'_>,
        field: Field,
        build: &BuildData,
        variant: &BuildVariant,
        confirmed: bool,
        pointer: ((f32, f32), bool),
    ) -> ParagonView {
        self.view_with_background(frame, field, build, variant, confirmed, pointer, None)
    }

    fn view_with_background(
        &mut self,
        frame: &Frame<'_>,
        field: Field,
        build: &BuildData,
        variant: &BuildVariant,
        confirmed: bool,
        pointer: ((f32, f32), bool),
        search: Option<&mut guide::ParagonSearch>,
    ) -> ParagonView {
        let now = Instant::now();
        let (cursor, down) = pointer;
        let just_pressed = down && !self.left_was_down;
        let mut view = self.measured_view(frame, field, build, variant, confirmed, pointer, search);
        self.left_was_down = down;
        view.full_board = field.full;
        let pitch_unit = frame.height as f32 * 0.03132;
        let Some(pose) = self.pose.filter(|p| {
            down && !view.marks.is_empty()
                && p.scale * pitch_unit >= frame.height as f32 * 0.054
                && self.node_reference.is_some()
        }) else {
            self.drag_display = None;
            return view;
        };
        let pitch = pose.scale * pitch_unit;
        let a = Alignment {
            x: pose.tx,
            y: pose.ty,
            step_x: pitch * self.axis_ratio,
            step_y: pitch * (2.0 - self.axis_ratio),
        };
        if self
            .drag_display
            .as_ref()
            .is_some_and(|d| (pitch / d.pitch - 1.0).abs() > 0.015)
        {
            self.drag_display = None;
        }
        self.drag_display.get_or_insert_with(|| {
            let mut drag = DragDisplay::new(&a, field, cursor, now);
            let col = ((cursor.0 - a.x) / a.step_x).round() as i32;
            let row = ((cursor.1 - a.y) / a.step_y).round() as i32;
            drag.blank_press = just_pressed
                && field.covers(cursor.0, cursor.1, frame)
                && self.atlas_verified
                && self
                    .atlas
                    .as_ref()
                    .is_some_and(|atlas| atlas.empty_tile(col, row));
            drag
        });
        self.refresh_display(&mut view, cursor, down, now);
        view
    }

    fn refresh_display(
        &mut self,
        view: &mut ParagonView,
        pointer: (f32, f32),
        down: bool,
        now: Instant,
    ) -> bool {
        let Some(drag) = self.drag_display.as_mut() else {
            return false;
        };
        drag.composited = self.composited;
        let previous = view.display_offset;
        let correction = self.pose.filter(|_| down).and_then(|p| {
            let pitch = view.marks.first()?.pitch;
            let a = Alignment {
                x: p.tx,
                y: p.ty,
                step_x: pitch * self.axis_ratio,
                step_y: pitch * (2.0 - self.axis_ratio),
            };
            drag.correction(&a, pointer, now)
        });
        if correction.is_none() {
            self.drag_display = None;
        }
        view.display_offset = correction.unwrap_or_default();
        view.display_offset != previous
    }

    fn measured_view(
        &mut self,
        frame: &Frame<'_>,
        field: Field,
        build: &BuildData,
        variant: &BuildVariant,
        confirmed: bool,
        pointer: ((f32, f32), bool),
        mut search: Option<&mut guide::ParagonSearch>,
    ) -> ParagonView {
        let mut result = ParagonView {
            clip: field.clip,
            needs_class_confirmation: !confirmed && !variant.paragon.is_empty(),
            ..ParagonView::default()
        };
        if !confirmed || !build.paragon_catalog_complete || !variant.paragon_topology_complete {
            self.clear();
            return result;
        }
        let models = models_for(build);
        let Some(plans) = planned_boards(variant, &models).filter(|plans| !plans.is_empty()) else {
            self.clear();
            return result;
        };
        if self.pose.is_some_and(|pose| pose.clip_rect != Some(field.clip)) {
            self.node_reference = None;
            // Opening or closing fullscreen changes the camera discontinuously.
            self.atlas_verified = false;
            self.motion.reset();
            self.pose = None;
            self.next_scan = None;
        }
        let (cursor, dragging) = pointer;
        let unit = frame.height as f32 * 0.03132;
        let stamp = frame.board_stamp(field);
        let stamp_changed = self.board_stamp.replace(stamp).is_some_and(|old| {
            old.iter().zip(stamp).filter(|(a, b)| a.abs_diff(*b) > 14).count() >= 40
        });
        let prior_cursor = self.previous_cursor.replace(cursor).unwrap_or(cursor);
        let stationary = self.pose.is_some()
            && self
                .node_reference
                .as_ref()
                .is_some_and(|r| r.agrees(frame));
        let pan = if !stationary
            && dragging
            && self
                .pose
                .is_some_and(|p| p.scale * unit >= frame.height as f32 * 0.054)
        {
            self.node_reference.as_mut().and_then(|reference| {
                reference.follow_pan(
                    frame,
                    (cursor.0 - prior_cursor.0, cursor.1 - prior_cursor.1),
                )
            })
        } else {
            None
        };
        if let (Some(pose), Some((dx, dy))) = (&mut self.pose, pan) {
            pose.tx += dx as f32;
            pose.ty += dy as f32;
        }
        let image_locked = stationary || pan.is_some();
        let camera_changed = !image_locked && stamp_changed;
        let now = Instant::now();
        // In a magnified crop the rails and gates may all be offscreen. Fit
        // the new lattice phase to this frame and verify its absolute location
        // against the guide before publishing any marks from the previous pose.
        let fast_fit = self.pose.filter(|p| !image_locked && p.scale * unit >= frame.height as f32 * 0.054)
            .inspect(|_| crate::telemetry::count("paragon_fast_fit_attempt"))
            .and_then(|p| frame.grid_with_pitch(field, Some(p.scale * unit)))
            .and_then(|grid| {
                let origin = self.atlas.as_ref()?.origin(&grid)?;
                let matches: Vec<_> = plans.iter().filter_map(|plan| {
                    let x = origin.0 + plan.position[0] * SIDE as i32;
                    let y = origin.1 + plan.position[1] * SIDE as i32;
                    match_board(&grid, &models, x, y).filter(|m| same_board(m, plan))
                }).collect();
                if matches.is_empty() { return None; }
                Some((refine_grid(frame, field, &grid, &matches), matches, Some(origin)))
            });
        if image_locked || fast_fit.is_some() { self.settle_at = None; }
        if camera_changed && self.pose.is_some() && fast_fit.is_none() {
            // Discard the old marks while the game animates to the new pose.
            // Solving an intermediate zoom frame can present it after the next
            // game frame is already on screen.
            self.settle_at = Some(now + Duration::from_millis(20));
        }
        if self.settle_at.is_some_and(|time| now < time) {
            return result;
        }
        let reacquire = self.settle_at.take().is_some() || camera_changed;
        let mut tracked = if image_locked { self.pose } else { None };
        if !image_locked && !reacquire {
            tracked = self.pose.and_then(|previous| {
                self.motion.track(frame.pixels, frame.width, frame.height, cursor, dragging, previous)
            });
        }
        let solved = search.as_mut().and_then(|search| search.take_grid(&models));
        let scan_due = reacquire || (!image_locked && self.next_scan.is_none_or(|time| now >= time));
        let fit = fast_fit.or(solved).or_else(|| {
            if !scan_due {
                return None;
            }
            self.next_scan = Some(now + Duration::from_millis(if tracked.is_some() { 200 } else { 55 }));
            let atlas = self.atlas.get_or_insert_with(|| Arc::new(Atlas::new(&plans, &models)));
            if let Some(search) = search {
                search.submit_grid(frame, field, Some(atlas.clone()));
                None
            } else {
                frame.grid(field).and_then(|grid| locate_grid(frame, field, &models, &grid, Some(atlas)))
            }
        });
        if let Some((alignment, matches, origin)) = fit {
            self.next_scan = Some(now + Duration::from_millis(if tracked.is_some() { 200 } else { 55 }));
            let mut anchors = Vec::new();
            for m in &matches {
                let Some(plan) = plans.iter().find(|plan| same_board(m, plan)) else {
                    continue;
                };
                let states = observe_connections(frame, field, &alignment, m, plan, &plans, &matches, |_| false);
                if states.contains(&ConnectionState::Conflict) {
                    self.connections.remove(&plan.board.id);
                }
                let complete = connections_verified(&states);
                let verified = self.connections.get(&plan.board.id).is_some_and(connections_verified);
                // A visible, correctly oriented pair gives a fixed
                // position even when their other connections are out of view.
                let aligned = states.iter().any(|s| matches!(s, ConnectionState::Linked | ConnectionState::Aligned));
                let global = origin == Some((m.x - plan.position[0] * SIDE as i32,
                    m.y - plan.position[1] * SIDE as i32));
                if global || complete || aligned || verified || self.identities.contains(&plan.board.id)
                    || plan.board.incoming().next().is_none()
                {
                    let (x, y) = alignment.point(
                        m.x - plan.position[0] * SIDE as i32,
                        m.y - plan.position[1] * SIDE as i32,
                    );
                    if global && !states.contains(&ConnectionState::Conflict) {
                        anchors.insert(0, (x, y, true));
                    } else {
                        anchors.push((x, y, complete || aligned));
                    }
                }
            }
            let pitch = alignment.pitch();
            let near = |&(x, y, _): &(f32, f32, bool)| {
                tracked.is_some_and(|p| {
                    (x - p.tx).hypot(y - p.ty) <= pitch * 0.75
                        && (pitch / (p.scale * unit) - 1.0).abs() < 0.04
                })
            };
            // Prefer a match agreeing with the moving camera. A new,
            // fully verified match can recover after a large jump.
            if let Some(&(tx, ty, _)) = anchors.iter().find(|candidate| near(candidate))
                .or_else(|| anchors.iter().find(|(_, _, complete)| *complete))
                .or_else(|| tracked.is_none().then(|| anchors.first()).flatten())
            {
                let pose = MatchResult {
                    tx,
                    ty,
                    scale: pitch / unit,
                    locked: true,
                    view: if field.full { ViewKind::Fullscreen } else { ViewKind::Panel },
                    clip_rect: Some(field.clip),
                    ..MatchResult::idle(0.0)
                };
                self.axis_ratio = alignment.step_x / pitch;
                self.pose = Some(pose);
                self.motion.seed(frame.pixels, frame.width, frame.height, cursor, pose);
                // Use the full scan's evidence before falling back to the
                // per-frame lattice whose samples straddle the same nodes.
                let observed = Alignment {
                    x: tx,
                    y: ty,
                    step_x: alignment.step_x,
                    step_y: alignment.step_y,
                };
                self.node_reference = Some(NodeReference::at(frame, field, &observed));
                let col = ((alignment.x - tx) / alignment.step_x).round() as i32;
                let row = ((alignment.y - ty) / alignment.step_y).round() as i32;
                let corroborated = matches.iter().filter(|m| {
                    plans.iter().any(|p| same_board(m, p) && p.position.map(|v| v * SIDE as i32)
                        == [m.x + col, m.y + row])
                }).collect::<Vec<_>>();
                // A single identifiable board can retain a prior lock when
                // the same atlas origin is independently recovered in a crop.
                self.atlas_verified = origin == Some((-col, -row))
                    && (corroborated.len() >= 2 || corroborated.iter()
                        .any(|m| self.identities.contains(m.board.id)));
                let matches: Vec<_> = matches.into_iter().map(|m| Match {
                    x: m.x + col,
                    y: m.y + row,
                    ..m
                }).collect();
                self.draw(frame, field, build, &plans, &models, &observed, &matches, &mut result);
                return result;
            }
        }
        // A cropped board may lack enough unique cells for an absolute fit.
        // Keep its visual reference for this fallback, even after a large jump.
        if reacquire {
            tracked = self.pose.and_then(|previous| {
                self.motion.track(frame.pixels, frame.width, frame.height, cursor, dragging, previous)
            });
        }
        let Some(pose) = tracked else {
            return result;
        };
        if !image_locked {
            self.node_reference = None;
            self.atlas_verified = false;
        }
        self.pose = Some(pose);
        let pitch = pose.scale * unit;
        let alignment = Alignment {
            x: pose.tx,
            y: pose.ty,
            step_x: pitch * self.axis_ratio,
            step_y: pitch * (2.0 - self.axis_ratio),
        };
        let matches = match_planned_slots(frame, field, &alignment, &plans, &models);
        self.draw(frame, field, build, &plans, &models, &alignment, &matches, &mut result);
        result
    }

    fn draw(
        &mut self,
        frame: &Frame<'_>,
        field: Field,
        build: &BuildData,
        plans: &[PlannedBoard<'_>],
        models: &[Rotated<'_>],
        alignment: &Alignment,
        matches: &[Match<'_>],
        result: &mut ParagonView,
    ) {
        // Only remember a board identity at its expected world position.
        for m in matches {
            if let Some(plan) = plans.iter().find(|p| p.position.map(|i| i * SIDE as i32) == [m.x, m.y]) {
                if same_board(m, plan) {
                    self.identities.insert(plan.board.id.clone());
                } else {
                    self.identities.remove(&plan.board.id);
                    self.connections.remove(&plan.board.id);
                }
            }
        }
        for plan in plans {
            let [x, y] = plan.position.map(|i| i * SIDE as i32);
            let (left, top) = alignment.point(x, y);
            let (right, bottom) = alignment.point(x + SIDE as i32 - 1, y + SIDE as i32 - 1);
            let clip = field.clip;
            if right < clip.x as f32 || bottom < clip.y as f32
                || left >= (clip.x + clip.w) as f32 || top >= (clip.y + clip.h) as f32
            {
                continue;
            }
            let sensed = matches.iter().find(|m| m.x == x && m.y == y);
            if sensed.is_some_and(|m| !same_board(m, plan)) {
                continue;
            }
            let cached = self.connections.get(&plan.board.id).copied();
            let board = sensed.map(|m| m.board).or_else(|| {
                cached.as_ref().filter(|states| connections_verified(states))?;
                models.iter().find(|m| m.id == plan.board.id && m.rotation == plan.board.rotation)
            });
            let Some(board) = board else { continue };
            let m = Match { x, y, board, score: 0.0 };
            let observed = observe_connections(frame, field, alignment, &m, plan, plans, matches, |index| {
                self.identities.contains(&plans[index].board.id)
            });
            if observed.contains(&ConnectionState::Conflict) {
                // A cropped board can lose registration during a quick
                // movement. Hide it until the pose recovers, and discard its
                // earlier evidence once the board itself is located again.
                if sensed.is_some() {
                    self.connections.remove(&plan.board.id);
                }
                continue;
            }
            let states = complete_connections(observed, cached);
            self.connections.insert(plan.board.id.clone(), states);
            let verified = connections_verified(&states) || (sensed.is_some()
                && (self.atlas_verified || observed.contains(&ConnectionState::Aligned)));
            // The starting board can be identified even with its exit offscreen.
            if !verified && !(plan.board.incoming().next().is_none() && sensed.is_some()) {
                continue;
            }
            let before = result.marks.len();
            // Cached connections can keep the board registered while panning.
            // Only the current frame can say whether an exit is usable.
            draw_board(frame, field, build, plans, plan, &m, alignment, &observed, result);
            if verified || result.marks.len() > before {
                result.boards.push(build.paragon_boards[&plan.board.id].name.clone());
                if !verified {
                    result.instruction.get_or_insert_with(|| "起始盘已定位 · 移动视图确认相邻盘接门".into());
                }
            }
        }
    }
}

fn same_board(m: &Match<'_>, plan: &PlannedBoard<'_>) -> bool {
    m.board.id == plan.board.id && m.board.rotation == plan.board.rotation
}

fn complete_connections(
    observed: [ConnectionState; 4],
    verified: Option<[ConnectionState; 4]>,
) -> [ConnectionState; 4] {
    std::array::from_fn(|side| match (observed[side], verified) {
        (ConnectionState::Unknown, Some(previous)) => previous[side],
        (known, _) => known,
    })
}

fn observe_connections(
    frame: &Frame<'_>,
    field: Field,
    alignment: &Alignment,
    m: &Match<'_>,
    plan: &PlannedBoard<'_>,
    plans: &[PlannedBoard<'_>],
    matches: &[Match<'_>],
    known_neighbor: impl FnMut(usize) -> bool,
) -> [ConnectionState; 4] {
    connection_states(m, plan, plans, matches, known_neighbor, |x, y| {
        frame.gate(alignment.point(x, y), alignment.pitch(), field)
    })
}

fn match_planned_slots<'a>(
    frame: &Frame<'_>,
    field: Field,
    alignment: &Alignment,
    plans: &[PlannedBoard<'_>],
    models: &'a [Rotated<'a>],
) -> Vec<Match<'a>> {
    let clip = field.clip;
    let x0 = ((clip.x as f32 - alignment.x) / alignment.step_x).ceil() as i32;
    let y0 = ((clip.y as f32 - alignment.y) / alignment.step_y).ceil() as i32;
    let cols = (clip.w as f32 / alignment.step_x).ceil() as usize;
    let rows = (clip.h as f32 / alignment.step_y).ceil() as usize;
    let mut cells = Vec::with_capacity(cols * rows);
    let pitch = alignment.pitch();
    for row in 0..rows {
        for col in 0..cols {
            let (x, y) = alignment.point(x0 + col as i32, y0 + row as i32);
            cells.push(frame.cell(x, y, pitch, field));
        }
    }
    let grid = Grid { x: 0.0, y: 0.0, pitch, cols, rows, cells };
    let slots: HashSet<_> = plans.iter().flat_map(|plan| {
        std::iter::once([0, 0]).chain(SIDES).map(move |[dx, dy]| {
            ((plan.position[0] + dx) * SIDE as i32, (plan.position[1] + dy) * SIDE as i32)
        })
    }).collect();
    slots.into_iter().filter_map(|(x, y)| {
        let m = match_board(&grid, models, x - x0, y - y0)?;
        Some(Match { x, y, ..m })
    }).collect()
}

fn draw_board(
    frame: &Frame<'_>,
    field: Field,
    build: &BuildData,
    plans: &[PlannedBoard<'_>],
    plan: &PlannedBoard<'_>,
    m: &Match<'_>,
    alignment: &Alignment,
    observed: &[ConnectionState; 4],
    result: &mut ParagonView,
) {
    let pitch = alignment.pitch();
    result.label_boards.push(labels::LabelBoard::new(m, alignment));
    draw_selected(frame, field, plan.board, m, alignment, &mut result.marks,
        |x, y, kind| frame.shows_rim(x, y, pitch, kind == MarkKind::Gate, field), |c, r, x, y| {
        let (side, active, next) = observed.iter().enumerate().find_map(|(side, state)| {
            let ConnectionState::Pending(active) = state else { return None };
            if gate_cell(side) != (c, r) { return None; }
            Some((side, *active, plans[plan.neighbors[side]?].board))
        })?;
        result.portals.push(Portal { target: next.id.clone(), side, x, y, pitch });
        let name = &build.paragon_boards[&next.id].name;
        // Keep the cue on its gate so it disappears with the mark. Multiple
        // exits never compete for the HUD or replace a positioning hint.
        let status = if active { "可接入" } else { "待解锁" };
        Some(format!("{status}·{name}"))
    });
}

fn draw_selected(
    frame: &Frame<'_>, field: Field, board: &ParagonBoard, m: &Match<'_>,
    alignment: &Alignment, marks: &mut Vec<Mark>,
    visible: impl Fn(f32, f32, MarkKind) -> bool,
    mut gate_label: impl FnMut(i32, i32, f32, f32) -> Option<String>,
) {
    let pitch = alignment.pitch();
    for cell in &board.selected {
        if cell.iter().any(|&v| v as usize >= SIDE) {
            continue;
        }
        let (r, c) = rotate(cell[0] as usize, cell[1] as usize, board.rotation);
        let (x, y) = alignment.point(m.x + c as i32, m.y + r as i32);
        if !field.covers(x, y, frame) {
            continue;
        }
        let kind = match m.board.cells[r * SIDE + c] {
            GATE => MarkKind::Gate,
            SOCKET => MarkKind::Glyph,
            _ => MarkKind::Node,
        };
        // gate_label also records where the picker was opened. Never publish
        // an invisible gate as a possible source.
        if !visible(x, y, kind) {
            continue;
        }
        let label = match kind {
            MarkKind::Gate => gate_label(c as i32, r as i32, x, y),
            // Only the glyph's name is drawn, centred on its socket ring.
            // Rank and the "目标·" prefix would clutter the small ring.
            MarkKind::Glyph => board.glyphs.iter().find(|glyph| glyph.cell == *cell)
                .map(|glyph| glyph.name.clone()),
            MarkKind::Node => None,
        };
        marks.push(Mark { x: x + 0.5, y: y + 0.5, pitch, kind, label });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eternal_zoom_shows_a_planner_glyph_only_after_class_confirmation() {
        let selection: crate::desktop_session::Selection =
            serde_json::from_str(include_str!("../../../test/fixtures/paragon/25bm-v5.json")).unwrap();
        let build = &selection.build;
        let variant = &build.variants[selection.variant];
        let mut pixels = image::open("../../test/fixtures/paragon/eternal-zoom.png").unwrap().into_rgba8();
        assert_eq!(pixels.dimensions(), (2560, 1440));
        for pixel in pixels.pixels_mut() { pixel.0.swap(0, 2); }
        let f = Frame { pixels: pixels.as_raw(), width: 2560, height: 1440 };
        let class = crate::ClassFrame::new(f.pixels, f.width, f.height).unwrap();
        let crate::scene::Scene::Paragon(field) = crate::scene::classify(&f, class) else {
            panic!("expected the Eternal side panel");
        };
        let mut guide = ParagonGuide::new(std::path::Path::new("../../data"));
        let mut solve = |confirmed| guide.update(&f, field, build, variant, confirmed, (2094.,636.), false);
        assert!(solve(false).marks.is_empty());
        let view = solve(true);
        let shown: Vec<_> = view.visible_marks(2560, 1440).collect();
        let glyphs: Vec<_> = shown.iter().filter(|(m, _)| m.kind == MarkKind::Glyph).collect();
        assert_eq!(glyphs.len(), 1);
        let (glyph, (x, y)) = glyphs[0];
        assert_eq!(glyph.label.as_deref(), Some("利用"));
        assert!((x - 2276.).hypot(y - 434.) <= 3., "glyph ({x}, {y})");
        println!("visible={} glyph=({x},{y})", shown.len());
        assert!(solve(false).marks.is_empty());
    }

    #[test]
    fn isolated_board_replay_only_marks_visible_nodes_after_confirmation() {
        let selection: crate::desktop_session::Selection =
            serde_json::from_str(include_str!("../../../test/fixtures/paragon/25bm-v5.json")).unwrap();
        let mut build = selection.build;
        let variant = &mut build.variants[selection.variant];
        variant.paragon.retain(|b| b.glyphs.iter().any(|g| g.name == "利用"));
        assert_eq!(variant.paragon.len(), 1);
        variant.paragon[0].connection = None;
        variant.paragon_partial = true;
        variant.paragon_topology_complete = false;
        let build = Arc::new(build);
        let mut pixels = image::open("../../test/fixtures/paragon/eternal-zoom.png").unwrap().into_rgba8();
        for pixel in pixels.pixels_mut() { pixel.0.swap(0, 2); }
        let frame = Frame { pixels: pixels.as_raw(), width: 2560, height: 1440 };
        let class = crate::ClassFrame::new(frame.pixels, frame.width, frame.height).unwrap();
        let crate::scene::Scene::Paragon(field) = crate::scene::classify(&frame, class) else { panic!() };
        let mut guide = ParagonGuide::new(std::path::Path::new("../../data"));
        guide.enable_background(build.clone(), selection.variant).unwrap();
        let mut solve = |confirmed| {
            guide.poll_background();
            guide.update(&frame, field, &build, &build.variants[selection.variant], confirmed, (2094.,636.), false)
        };
        assert!(solve(false).marks.is_empty());
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let view = solve(true);
            assert!(view.portals.is_empty() && view.marks.iter().all(|m| m.kind != MarkKind::Gate));
            if view.visible_marks(2560,1440).any(|(m,(x,y))|
                m.label.as_deref()==Some("利用") && (x-2276.).hypot(y-434.)<=3.) { break; }
            assert!(Instant::now() < deadline, "isolated glyph was not recognized");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(solve(false).marks.is_empty());
    }

    #[test]
    fn guide_marks_stay_on_selected_cells_across_gate_states() {
        use ConnectionState::*;
        let mut cells = vec![1; SIDE * SIDE];
        cells[10 * SIDE] = GATE;
        cells[7 * SIDE + 9] = SOCKET;
        let build: BuildData = serde_json::from_value(serde_json::json!({
            "bd": "test", "title": "test",
            "paragonBoards": {"root": {"name": "Root", "cells": cells}, "next": {"name": "Next", "cells": []}},
            "variants": [{"name": "test", "totalPoints": 0, "nodes": [], "paragon": [
                {"id": "root", "rotation": 1, "selected": [[10,0], [7,9], [16,13]],
                 "glyphs": [{"cell": [7,9], "name": "Glyph", "rank": 15}]},
                {"id": "next", "rotation": 0, "selected": [], "glyphs": []}
            ]}]
        })).unwrap();
        let boards = &build.variants[0].paragon;
        let plans = [
            PlannedBoard { board: &boards[0], position: [0,0], neighbors: [Some(1), None, None, None] },
            PlannedBoard { board: &boards[1], position: [0,-1], neighbors: [None, None, Some(0), None] },
        ];
        let model = Rotated::new("root", &build.paragon_boards["root"], 1);
        let m = Match { x: 0, y: 0, board: &model, score: 1.0 };
        let alignment = Alignment { x: 32.0, y: 32.0, step_x: 32.0, step_y: 32.0 };
        let width = (SIDE + 1) * 32;
        let field = Field { clip: RectI { x: 0, y: 0, w: width as i32, h: width as i32 }, full: false };
        // Include an unselected node with a visible rim at (10, 1), next to the gate.
        let mut pixels = vec![0; width * width * 4];
        for (c, r, gate) in [(10, 0, true), (13, 9, false), (4, 13, false), (10, 1, false)] {
            let (cx, cy) = alignment.point(c, r);
            for dy in -16i32..=16 {
                for dx in -16i32..=16 {
                    let radius = if gate { (dx.abs() + dy.abs()) as f32 } else { (dx as f32).hypot(dy as f32) };
                    if (radius - 12.0).abs() < 1.1 {
                        let pos = ((cy as i32 + dy) as usize * width + (cx as i32 + dx) as usize) * 4;
                        pixels[pos..pos + 3].fill(255);
                    }
                }
            }
        }
        let frame = Frame { pixels: &pixels, width, height: width };
        for state in [Unknown, Empty, Pending(false), Pending(true), Aligned, Linked] {
            let mut view = ParagonView {
                clip: field.clip,
                instruction: Some("等待确认接门".into()),
                ..ParagonView::default()
            };
            draw_board(&frame, field, &build, &plans, &plans[0], &m, &alignment,
                &[state, Empty, Empty, Empty], &mut view);
            let marks: Vec<_> = view.marks.iter().map(|m| (m.x, m.y, m.kind)).collect();
            assert_eq!(marks, [(352.5, 32.5, MarkKind::Gate), (448.5, 320.5, MarkKind::Glyph),
                               (160.5, 448.5, MarkKind::Node)]);
            assert_eq!(view.marks[1].label.as_deref(), Some("Glyph"));
            assert_eq!(view.portals.len(), usize::from(matches!(state, Pending(_))));
            assert_eq!(view.instruction.as_deref(), Some("等待确认接门"));
            assert_eq!(view.marks[0].label.as_deref(), match state {
                Pending(false) => Some("待解锁·Next"),
                Pending(true) => Some("可接入·Next"),
                _ => None,
            });
            // The tooltip touches only the caption, not the gate diamond.
            let card = RectI { x: 400, y: 55, w: 60, h: 40 };
            view.hover_rect = Some(card);
            let gate_visible = view.visible_marks(width as i32, width as i32)
                .any(|(m, _)| m.kind == MarkKind::Gate);
            assert!(gate_visible);
            // Captions may move to another side, but must never overlap the
            // hover card that covers the original slot.
            for (_, r) in view.captions(width as i32, width as i32).placed {
                let overlap = r.x < card.x + card.w && r.x + r.w > card.x
                    && r.y < card.y + card.h && r.y + r.h > card.y;
                assert!(!overlap, "caption {r:?} overlaps hover card {card:?}");
            }
            view.hover_rect = Some(RectI { x: 343, y: 32, w: 60, h: 40 });
            assert!(!view.visible_marks(width as i32, width as i32)
                .any(|(m, _)| m.kind == MarkKind::Gate));
        }
    }

    #[test]
    fn gate_actions_require_a_visible_rim_and_current_evidence_on_both_sides() {
        let mut cells = vec![0; SIDE * SIDE];
        cells[10] = GATE;
        cells[10 * SIDE + 10] = START;
        let build: BuildData = serde_json::from_value(serde_json::json!({
            "bd":"test", "title":"test",
            "paragonBoards":{"root":{"name":"起始盘","cells":cells}, "next":{"name":"下盘","cells":cells}},
            "variants":[{"name":"test","totalPoints":0,"nodes":[],"paragonTopologyComplete":true,
                "paragon":[{"id":"root","rotation":0,"selected":[[0,10]],"glyphs":[]},
                           {"id":"next","rotation":2,"selected":[],"glyphs":[],
                            "connection":{"parent":"root","direction":[0,-1]}}]}]
        })).unwrap();
        let models = models_for(&build);
        let plans = planned_boards(&build.variants[0], &models).unwrap();
        let root = models.iter().find(|m| m.id == "root" && m.rotation == 0).unwrap();
        let matches = [Match { board: root, x: 0, y: 0, score: 1.0 }];
        let alignment = Alignment { x: -256., y: 64., step_x: 32., step_y: 32. };
        let mut tracking = ParagonTracking::default();
        let mut render = |pixels: &[u8], top| {
            let frame = Frame { pixels, width: 128, height: 128 };
            let field = Field { clip: RectI { x: 0, y: top, w: 128, h: 128 - top }, full: false };
            let mut view = ParagonView { clip: field.clip, ..ParagonView::default() };
            tracking.draw(&frame, field, &build, &plans, &models, &alignment, &matches, &mut view);
            view
        };
        for (rim, expected) in [([255,255,255], "待解锁·下盘"), ([0,0,255], "可接入·下盘")] {
            let mut pixels = vec![0u8; 128 * 128 * 4];
            for y in 61..=67 {
                for x in 61..=67 {
                    let i = (y * 128 + x) * 4;
                    pixels[i..i + 3].fill(255);
                }
            }
            let absent = render(&pixels, 0);
            assert!(absent.marks.is_empty() && absent.portals.is_empty() && absent.instruction.is_none());
            for y in 50usize..=78 {
                for x in 50usize..=78 {
                    if (11..=13).contains(&(x.abs_diff(64) + y.abs_diff(64))) {
                        let i = (y * 128 + x) * 4;
                        pixels[i..i + 3].copy_from_slice(&rim);
                    }
                }
            }
            let clear = render(&pixels, 0);
            assert_eq!(clear.marks.len(), 1);
            assert_eq!(clear.marks[0].label.as_deref(), Some(expected));
            assert_eq!(clear.portals.len(), 1);
            assert!(clear.instruction.is_none());
            // The gate is still in view. Its facing cell is now outside the
            // clip, so cached Pending must not imply either actionable state.
            let clipped = render(&pixels, 40);
            assert_eq!(clipped.marks.len(), 1);
            assert!(clipped.marks[0].label.is_none() && clipped.portals.is_empty());
            assert!(clipped.instruction.is_none());
            assert!(render(&pixels, 0) == clear);
        }
    }

    #[test]
    fn locked_node_pixels_track_a_round_trip_without_drift() {
        let width = 320usize;
        let height = 240usize;
        let field = Field {
            clip: RectI {
                x: 0,
                y: 0,
                w: 320,
                h: 240,
            },
            full: false,
        };
        let a = Alignment {
            x: 9.0,
            y: 11.0,
            step_x: 18.0,
            step_y: 18.0,
        };
        let mut state = 17u32;
        let original: Vec<_> = (0..width * height)
            .flat_map(|_| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                [((state >> 24) as u8).max(40); 4]
            })
            .collect();
        let frame = Frame {
            pixels: &original,
            width,
            height,
        };
        let mut reference = NodeReference::at(&frame, field, &a);
        let mut shifted = vec![0; original.len()];
        for y in 8..height {
            let src = y * width * 4;
            let dest = ((y - 8) * width + 4) * 4;
            shifted[dest..dest + (width - 4) * 4]
                .copy_from_slice(&original[src..src + (width - 4) * 4]);
        }
        let moved = Frame {
            pixels: &shifted,
            width,
            height,
        };
        assert!(!reference.agrees(&moved));
        assert_eq!(reference.follow_pan(&moved, (0.0, 0.0)), Some((4, -8)));
        assert!(reference.agrees(&moved));
        assert_eq!(reference.follow_pan(&frame, (0.0, 0.0)), Some((-4, 8)));
        assert!(reference.agrees(&frame));
        let blank = vec![0; original.len()];
        assert_eq!(
            reference.follow_pan(
                &Frame {
                    pixels: &blank,
                    width,
                    height
                },
                (4.0, -8.0)
            ),
            None
        );
        assert_eq!(reference.offset, (0, 0));
    }

    #[test]
    fn shifted_marks_respect_the_tooltip_and_panel_clip() {
        let mut view = ParagonView {
            clip: RectI { x: 10, y: 10, w: 300, h: 200 },
            hover_rect: Some(RectI { x: 160, y: 80, w: 50, h: 50 }),
            ..ParagonView::default()
        };
        let mark = Mark { x: 100.0, y: 100.0, pitch: 30.0, kind: MarkKind::Node, label: None };
        assert_eq!(view.screen_position(&mark, 800, 600), Some((100.0, 100.0)));
        view.display_offset = (52.0, 0.0);
        assert_eq!(view.screen_position(&mark, 800, 600), None);
        view.display_offset = (-91.0, 0.0);
        assert_eq!(view.screen_position(&mark, 800, 600), None);
    }

    #[test]
    fn confirmed_drag_follows_a_reversal_between_captures() {
        let base = Alignment {
            x: 100.0,
            y: 80.0,
            step_x: 100.0,
            step_y: 100.0,
        };
        let field = Field {
            clip: RectI {
                x: 0,
                y: 0,
                w: 800,
                h: 600,
            },
            full: false,
        };
        let now = Instant::now();
        let step = |ms| now + Duration::from_millis(ms);
        let mut drag = DragDisplay::new(&base, field, (0.0, 0.0), now);
        drag.correction(&base, (0.0, 0.0), now).unwrap();
        let moved = Alignment { x: 120.0, ..base };
        let outward = drag.correction(&moved, (40.0, 0.0), step(30)).unwrap();
        let inward = drag.correction(&moved, (5.0, 0.0), step(50)).unwrap();
        assert!(outward.0 > 0.0 && inward.0 < 0.0);
        assert_eq!(outward.1, inward.1);

        // At the same instant, the composited layer still corresponds to the
        // corner in the input history. It follows the return leg on a later tick.
        drag.composited = true;
        let corner = drag.correction(&moved, (5.0, 0.0), step(50)).unwrap();
        let returning = drag.correction(&moved, (0.0, 0.0), step(70)).unwrap();
        assert!(corner.0 > 0.0 && returning.0 < 0.0);
    }

    #[test]
    fn blank_tile_preview_expires_without_camera_motion() {
        let base = Alignment {
            x: 100.0,
            y: 80.0,
            step_x: 100.0,
            step_y: 100.0,
        };
        let field = Field {
            clip: RectI {
                x: 0,
                y: 0,
                w: 800,
                h: 600,
            },
            full: false,
        };
        let now = Instant::now();
        let mut drag = DragDisplay::new(&base, field, (0.0, 0.0), now);
        drag.blank_press = true;
        let step = |ms| now + Duration::from_millis(ms);
        assert_eq!(drag.correction(&base, (0.0, 0.0), now), Some((0.0, 0.0)));
        drag.correction(&base, (24.0, 0.0), step(18)).unwrap();
        let (dx, dy) = drag.correction(&base, (50.0, 0.0), step(40)).unwrap();
        assert!(dx > 0.0 && dx <= 40.0 && dy == 0.0);
        assert_eq!(
            drag.correction(&base, (50.0, 0.0), step(89)),
            Some((0.0, 0.0))
        );
        assert!(!drag.confirmed);
    }

    #[test]
    fn drag_display_requires_visible_motion_and_resets_on_zoom() {
        let base = Alignment {
            x: 100.0,
            y: 80.0,
            step_x: 100.0,
            step_y: 100.0,
        };
        let field = Field {
            clip: RectI {
                x: 0,
                y: 0,
                w: 800,
                h: 600,
            },
            full: false,
        };
        let now = Instant::now();
        let mut drag = DragDisplay::new(&base, field, (0.0, 0.0), now);
        let step = |ms| now + Duration::from_millis(ms);
        assert_eq!(drag.correction(&base, (0.0, 0.0), now), Some((0.0, 0.0)));
        assert_eq!(
            drag.correction(&base, (20.0, 0.0), step(16)),
            Some((0.0, 0.0))
        );
        let moved = Alignment { x: 118.0, ..base };
        let (dx, dy) = drag.correction(&moved, (35.0, 0.0), step(32)).unwrap();
        assert!(dx > 0.0 && dx < base.step_x && dy == 0.0);
        assert_eq!(
            drag.correction(&moved, (35.0, 0.0), step(108)),
            Some((0.0, 0.0))
        );
        let zoom = Alignment {
            step_x: 120.0,
            step_y: 120.0,
            ..moved
        };
        assert_eq!(drag.correction(&zoom, (35.0, 0.0), step(120)), None);
    }

    #[test]
    fn atlas_uses_both_halves_of_a_crop_and_rejects_a_tie() {
        let board = |seed: u32| {
            let mut state = seed;
            std::array::from_fn(|_| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                (state >> 5) & ((1 << SIDE) - 1)
            })
        };
        let (left, right) = (board(11), board(19));
        let cols = 12;
        let rows = 12;
        let mut cells = Vec::new();
        for y in 4..4+rows {
            for x in 15..15+cols {
                let bits = if x < SIDE { left[y] } else { right[y] };
                cells.push(Some(Cell {
                    presence: if bits & (1 << (x % SIDE)) == 0 { -0.7 } else { 1.0 },
                    blue: 0.0, gold: 0.0,
                }));
            }
        }
        let grid = Grid { x: 0.0, y: 0.0, pitch: 36.0, cols, rows, cells };
        let mut atlas = Atlas { boards: vec![([0,0],left), ([21,0],right)], min: [0,0], max: [21,0] };
        assert_eq!(atlas.origin(&grid), Some((-15,-4)));
        atlas.boards.extend([([0,21],left), ([21,21],right)]);
        atlas.max[1] = 21;
        assert_eq!(atlas.origin(&grid), None);
    }

    #[test]
    #[ignore = "requires 25BM board captures and recorded seam animation"]
    fn replay_atlas_and_stationary_camera() {
        let dir = std::path::PathBuf::from(std::env::var_os("D4_PARAGON_REPLAY").unwrap());
        let capture = std::path::PathBuf::from(std::env::var_os("D4_PARAGON_STATIC").unwrap());
        let build = BuildData::load(&dir.join("build.json")).unwrap();
        let variant = build.variants.iter().find(|v| v.name == "开荒《旋风斩》").unwrap();
        let models = models_for(&build);
        let plans = planned_boards(variant, &models).unwrap();
        let atlas = Atlas::new(&plans, &models);
        assert_eq!(plans.len(), 5);
        let load = |path| {
            let img = image::open(path).unwrap().to_rgba8();
            let (w,h) = img.dimensions();
            let mut pixels = img.into_raw();
            for p in pixels.chunks_exact_mut(4) { p.swap(0, 2); }
            (pixels, w as usize, h as usize)
        };
        for plan in &plans {
            let file = dir.join(format!("{}.jpg", plan.board.id));
            if !file.exists() { continue; }
            let (pixels,width,height) = load(file);
            let f = Frame { pixels: &pixels, width, height };
            let Some(CharacterTab::Paragon(field)) = f.character_tab() else { panic!("tab") };
            let grid = f.grid(field).unwrap();
            let (x,y) = atlas.origin(&grid).expect("unambiguous global solution");
            let [dx,dy] = plan.position.map(|p| p * SIDE as i32);
            let m = match_board(&grid, &models, x+dx, y+dy).unwrap();
            assert!(same_board(&m,plan), "world location for {}", plan.board.id);
            println!("world {} origin=({x},{y})", m.board.id);
        }
        let mut files: Vec<_> = std::fs::read_dir(&capture).unwrap().flatten().map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "jpg")).collect();
        files.sort();
        assert!(files.len() >= 10);
        let mut tracker = ParagonTracking::default();
        let mut first = None;
        let mut max_shift = 0.0f32;
        let mut minimum = usize::MAX;
        let mut maximum = 0;
        let mut identical = 0;
        let mut previous_view = None;
        for (index, file) in files.iter().enumerate() {
            let (pixels,width,height) = load(file.clone());
            let frame = Frame { pixels: &pixels, width, height };
            let Some(CharacterTab::Paragon(field)) = frame.character_tab() else { panic!("tab") };
            let button_down = index > 0 && index < files.len() - 1;
            let view = tracker.view(&frame,field,&build,variant,true,((0.0,0.0), button_down));
            let p = tracker.pose.expect("pose");
            let reference = *first.get_or_insert((p.tx,p.ty));
            max_shift = max_shift.max((p.tx-reference.0).hypot(p.ty-reference.1));
            minimum = minimum.min(view.marks.len());
            maximum = maximum.max(view.marks.len());
            identical += usize::from(previous_view.as_ref() == Some(&view));
            previous_view = Some(view);
            assert!(tracker.atlas_verified, "expected multi-board agreement at {}",file.display());
        }
        println!("stationary frames={} marks={minimum}..{maximum} max_pose_delta={max_shift:.2}px equal_views={identical}",files.len());
        assert!(minimum > 0 && max_shift <= 2.0);
        if let Some(file) = std::env::var_os("D4_PARAGON_MOVED") {
            let (pixels,width,height) = load(file.into());
            let moved = Frame { pixels: &pixels, width, height };
            assert!(!tracker.node_reference.as_ref().unwrap().agrees(&moved));
        }
    }

    /// D4_PARAGON_REPLAY points to a directory with build.json and one
    /// <board-id>.jpg per board, captured with the markers hidden.
    #[test]
    #[ignore = "requires real game screenshots"]
    fn benchmark_board_localization() {
        let dir = std::path::PathBuf::from(std::env::var_os("D4_PARAGON_REPLAY").unwrap());
        let build = BuildData::load(&dir.join("build.json")).unwrap();
        let models = models_for(&build);
        let mut tested = 0;
        for board in build.paragon_boards.keys() {
            let file = dir.join(format!("{board}.jpg"));
            if !file.is_file() {
                continue;
            }
            let img = image::open(file).unwrap().to_rgba8();
            let (w, h) = img.dimensions();
            let mut pixels = img.into_raw();
            for pixel in pixels.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
            let frame = Frame { pixels: &pixels, width: w as usize, height: h as usize };
            let Some(CharacterTab::Paragon(field)) = frame.character_tab() else { panic!("paragon tab missing") };
            let mut durations = Vec::new();
            let mut hits = 0;
            for sample in 0..41 {
                let start = Instant::now();
                let result = locate(&frame, field, &models);
                let ms = start.elapsed().as_secs_f64() * 1000.0;
                if sample > 0 {
                    durations.push(ms);
                    if result.is_some_and(|(_, matches)| matches.iter().any(|m| m.board.id == board)) {
                        hits += 1;
                    }
                }
            }
            durations.sort_by(f64::total_cmp);
            println!("{board} found={hits}/40 p50={:.2}ms p95={:.2}ms", durations[19], durations[37]);
            assert_eq!(hits, 40, "expected {board} in every timed replay");
            tested += 1;
        }
        assert!(tested > 0, "no board screenshots available");
    }

    #[test]
    fn two_entrances_must_resolve_to_the_same_board_position() {
        let mut variant: BuildVariant = serde_json::from_str(r#"{
            "name":"two entrances","nodes":[],"totalPoints":0,"paragonTopologyComplete":true,
            "paragon":[
                {"id":"root","rotation":0,"selected":[],"glyphs":[]},
                {"id":"north","rotation":0,"selected":[],"glyphs":[],"connection":{"parent":"root","direction":[0,-1]}},
                {"id":"east","rotation":0,"selected":[],"glyphs":[],"connection":{"parent":"root","direction":[1,0]}},
                {"id":"both","rotation":0,"selected":[],"glyphs":[],"connections":[
                    {"parent":"north","direction":[1,0]},{"parent":"east","direction":[0,-1]}]}
            ]}"#).unwrap();
        let mut cells = [0; SIDE * SIDE];
        for side in 0..4 {
            let (x, y) = gate_cell(side);
            cells[y as usize * SIDE + x as usize] = GATE;
        }
        let mut models = ["root", "north", "east", "both"].map(|id| Rotated { id, rotation: 0, cells });
        models[0].cells[10 * SIDE + 10] = START;
        let plans = planned_boards(&variant, &models).unwrap();
        assert_eq!(plans[3].position, [1, -1]);
        assert_eq!(plans[3].neighbors, [None, None, Some(2), Some(1)]);
        assert_eq!(plans[1].neighbors[1], Some(3));
        assert_eq!(plans[2].neighbors[0], Some(3));
        variant.paragon[3].connections[1].direction = [0, 1];
        assert!(planned_boards(&variant, &models).is_none());
    }

    #[test]
    fn verifies_each_gate_against_the_expected_neighbor() {
        let boards = [
            ParagonBoard { id: "root".into(), rotation: 0, selected: vec![], glyphs: vec![], connection: None, connections: vec![] },
            ParagonBoard { id: "child".into(), rotation: 2, selected: vec![], glyphs: vec![], connection: None, connections: vec![] },
        ];
        let plans = [
            PlannedBoard { board: &boards[0], position: [0, 0], neighbors: [Some(1), None, None, None] },
            PlannedBoard { board: &boards[1], position: [0, -1], neighbors: [None, None, Some(0), None] },
        ];
        let mut cells = [0; SIDE * SIDE];
        cells[10] = GATE;
        cells[10 * SIDE + 20] = GATE;
        cells[20 * SIDE + 10] = GATE;
        let root = Rotated { id: "root", rotation: 0, cells };
        let child = Rotated { id: "child", rotation: 2, cells };
        let turned = Rotated { id: "child", rotation: 1, cells };
        let other = Rotated { id: "other", rotation: 2, cells };
        let root_match = Match { x: 0, y: 0, board: &root, score: 1.5 };
        let check = |board, x, y, east_facing, north_facing| {
            let neighbors = [Match { x, y, board, score: 1.5 }];
            connections_verified(&connection_states(&root_match, &plans[0], &plans, &neighbors, |_| false, |x, y| {
                match (x, y) {
                    (10, 0) | (20, 10) => Gate::Active,
                    (10, -1) => north_facing,
                    (21, 10) => east_facing,
                    (10, 20) => Gate::Inactive,
                    (10, 21) => Gate::Empty,
                    _ => Gate::Unknown,
                }
            }))
        };
        assert!(check(&child, 0, -21, Gate::Empty, Gate::Active));
        assert!(!check(&turned, 0, -21, Gate::Empty, Gate::Active));
        assert!(!check(&other, 0, -21, Gate::Empty, Gate::Active));
        assert!(!check(&child, 21, 0, Gate::Active, Gate::Empty));
        assert!(!check(&child, 0, -21, Gate::Active, Gate::Active));
        assert!(!check(&child, 0, -21, Gate::Empty, Gate::Inactive));
        assert!(!check(&child, 0, -21, Gate::Unknown, Gate::Active));
        let gate_at = |x, y| match (x, y) {
            (10, 0) | (10, -1) => Gate::Active,
            _ => Gate::Unknown,
        };
        let observed = connection_states(&root_match, &plans[0], &plans, &[], |i| i == 1, gate_at);
        assert!(matches!(observed[0], ConnectionState::Linked));
        let attached = [Match { x: 0, y: -21, board: &child, score: 1.5 }];
        let one_lit = |x, y| if (x, y) == (10, -1) { Gate::Inactive } else { gate_at(x, y) };
        let observed = connection_states(&root_match, &plans[0], &plans, &attached, |_| false, one_lit);
        assert!(matches!(observed[0], ConnectionState::Aligned));
        let unseen = connection_states(&root_match, &plans[0], &plans, &[], |_| true, one_lit);
        assert!(!matches!(unseen[0], ConnectionState::Aligned | ConnectionState::Linked));
        let wrong = [Match { x: 0, y: -21, board: &turned, score: 1.5 }];
        let observed = connection_states(&root_match, &plans[0], &plans, &wrong, |_| true, gate_at);
        assert!(matches!(observed[0], ConnectionState::Conflict));
    }

    #[test]
    fn accumulates_visible_connections_without_hiding_a_conflict() {
        use ConnectionState::*;

        let first = [Linked, Unknown, Empty, Unknown];
        assert!(!connections_verified(&first));
        let second = [Unknown, Empty, Unknown, Linked];
        let joined = complete_connections(second, Some(first));
        assert!(connections_verified(&joined));
        assert!(matches!(joined, [Linked, Empty, Empty, Linked]));

        let obscured = complete_connections([Unknown; 4], Some(joined));
        assert!(connections_verified(&obscured));
        let contradicted = complete_connections([Conflict, Unknown, Unknown, Unknown], Some(joined));
        assert!(!connections_verified(&contradicted));
        let refunded = complete_connections([Pending(false), Unknown, Unknown, Unknown], Some(joined));
        assert!(matches!(refunded, [Pending(false), Empty, Empty, Linked]));

        let mut tracking = ParagonTracking::default();
        tracking.connections.insert("root".into(), joined);
        tracking.clear();
        assert!(tracking.connections.is_empty());
    }

    #[test]
    fn only_an_active_character_tab_is_recognized() {
        let (width, height) = (800, 450);
        for (x, y, paragon) in [(384, 18, false), (420, 18, true), (638, 45, false), (674, 45, true)] {
            let mut pixels = vec![0; width * height * 4];
            for row in y - 6..=y + 6 {
                for column in x - 8..=x + 8 {
                    pixels[(row * width + column) * 4 + 2] = 180;
                }
            }
            let frame = Frame { pixels: &pixels, width, height };
            assert!(match frame.character_tab() {
                Some(CharacterTab::Paragon(_)) => paragon,
                Some(CharacterTab::Skills(_)) => !paragon,
                Some(CharacterTab::Equipment) => false,
                None => false,
            });
        }
        let blank = vec![0; width * height * 4];
        assert!(Frame { pixels: &blank, width, height }.character_tab().is_none());

        // The hover effect covers the tab center while leaving some red at the edge.
        let mut pixels = blank;
        for row in 39..=51 {
            for column in 621..=628 {
                pixels[(row * width + column) * 4 + 2] = 180;
            }
            for column in 633..=644 {
                pixels[(row * width + column) * 4] = 180;
            }
        }
        let frame = Frame { pixels: &pixels, width, height };
        assert!(matches!(frame.character_tab(), Some(CharacterTab::Skills(ViewKind::Panel))));
    }

    #[test]
    fn a_loaded_plan_needs_class_confirmation_before_positioning() {
        let build: BuildData = serde_json::from_value(serde_json::json!({
            "bd": "test",
            "title": "test",
            "variants": [{
                "name": "test",
                "totalPoints": 0,
                "nodes": [],
                "paragon": [{"id": "board", "rotation": 0, "selected": [[10, 10]], "glyphs": []}],
            }],
        })).unwrap();
        let field = Field { clip: RectI { x: 0, y: 0, w: 1, h: 1 }, full: false };
        let frame = Frame { pixels: &[0; 4], width: 1, height: 1 };
        let mut tracking = ParagonTracking::default();
        let pointer = ((0.0, 0.0), false);
        let waiting = tracking.view(&frame, field, &build, &build.variants[0], false, pointer);
        assert!(waiting.needs_class_confirmation);
        assert!(waiting.marks.is_empty());
        assert!(!tracking.view(&frame, field, &build, &build.variants[0], true, pointer).needs_class_confirmation);
    }
}
