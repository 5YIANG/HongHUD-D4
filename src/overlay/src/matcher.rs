use crate::build_data::BuildData;
use crate::icon_rim::{RimFrame, RimShape};
use crate::motion::TreeMotion;
use std::path::Path;
use std::time::Instant;

const HUB_SPECS: [(&str, f32, f32); 6] = [
    ("hub_basic.webp", 1265.5, 1083.8),
    ("hub_core.webp", 966.3, 1618.6),
    ("hub_defensive.webp", 1564.7, 2131.1),
    ("hub_brawling.webp", 966.3, 2644.6),
    ("hub_weapon_mastery.webp", 1265.3, 3264.2),
    ("hub_ultimate.webp", 1265.1, 4012.9),
];

const HUB_TO_CANVAS_SCALE: f32 = 1.2677;
const COARSE_T: usize = 16;
const FINE_T: usize = 32;
const SKILL_COARSE: usize = 8;
const HUB_CANVAS_WIDTH: f32 = 148.0 / HUB_TO_CANVAS_SCALE;
const SKILL_ART_WIDTH: f32 = 50.0;
// Template width as a fraction of the client height, independent of view width.
// Try the default panel scale first, then walk outward to both zoom limits.
const HUB_WIDTHS: &[f32] = &[
    0.074, 0.154, 0.065, 0.083, 0.094, 0.056, 0.106, 0.120, 0.136, 0.047, 0.175, 0.040, 0.199,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewKind {
    None,
    Fullscreen,
    Panel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackMode {
    Idle,
    Pyramid,
    FastTrack,
    Static,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RectI {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct MatchResult {
    pub locked: bool,
    pub scale: f32,
    pub tx: f32,
    pub ty: f32,
    pub elapsed_ms: f32,
    pub mode: TrackMode,
    pub view: ViewKind,
    pub clip_rect: Option<RectI>,
}

impl Default for MatchResult {
    fn default() -> Self { Self::idle(0.0) }
}

impl MatchResult {
    pub fn idle(elapsed_ms: f32) -> Self {
        Self {
            locked: false,
            scale: 0.0,
            tx: 0.0,
            ty: 0.0,
            elapsed_ms,
            mode: TrackMode::Idle,
            view: ViewKind::None,
            clip_rect: None,
        }
    }

    #[inline]
    pub fn canvas_to_screen(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.scale + self.tx, y * self.scale + self.ty)
    }
}

struct HubTemplate {
    hx: f32,
    hy: f32,
    distinctive: bool,
    unique_icon: bool,
    t18_zm: [f32; COARSE_T * COARSE_T],
    t18_l2: f32,
    t32_zm: [f32; FINE_T * FINE_T],
    t32_l2: f32,
}

#[derive(serde::Deserialize)]
struct SkillSignature {
    x: f32,
    y: f32,
    pixels: String,
}

mod skill_arms;

struct SkillTemplate {
    arms: Vec<Vec<skill_arms::Tip>>,
    signature: [u8; 256],
    x: f32,
    y: f32,
    coarse: [f32; SKILL_COARSE * SKILL_COARSE],
    coarse_norm: f32,
    fine: [f32; FINE_T * FINE_T],
    fine_norm: f32,
}

#[derive(Clone, Copy)]
struct AnchorHit {
    canvas: (f32, f32),
    screen: (f32, f32),
    scale: f32,
    score: f32,
}

impl AnchorHit {
    fn pose(self) -> (f32, f32, f32) {
        let (x, y) = self.screen;
        let (cx, cy) = self.canvas;
        (
            self.scale,
            x - self.scale * cx,
            y - self.scale * cy,
        )
    }

    fn pair(self, other: Self) -> Option<Self> {
        let dx = other.canvas.0 - self.canvas.0;
        let dy = other.canvas.1 - self.canvas.1;
        let sx = other.screen.0 - self.screen.0;
        let sy = other.screen.1 - self.screen.1;
        let scale = (dx * sx + dy * sy) / (dx * dx + dy * dy);
        let residual = (sx - dx * scale).hypot(sy - dy * scale);
        ((scale / self.scale - 1.0).abs() <= 0.13
            && (scale / other.scale - 1.0).abs() <= 0.13
            && residual <= (scale * 8.0).max(3.0))
        .then_some(Self {
            canvas: (
                (self.canvas.0 + other.canvas.0) * 0.5,
                (self.canvas.1 + other.canvas.1) * 0.5,
            ),
            screen: (
                (self.screen.0 + other.screen.0) * 0.5,
                (self.screen.1 + other.screen.1) * 0.5,
            ),
            scale,
            score: (self.score + other.score) * 0.5,
        })
    }
}

pub struct SkillTreeMatcher {
    skills: std::sync::Arc<Vec<SkillTemplate>>,
    tmpls: std::sync::Arc<Vec<HubTemplate>>,
    require_class_match: bool,
    class_confirmed: bool,
    skill_view: Option<ViewKind>,
    motion: TreeMotion,
    last_match: MatchResult,
    lost_since: Option<Instant>,
}

/// Fast area/bilinear resize of a grayscale buffer.
fn resize_gray(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize, dst: &mut Vec<f32>) {
    dst.clear();
    dst.resize(dw * dh, 0.0);
    let sx_ratio = sw as f32 / dw as f32;
    let sy_ratio = sh as f32 / dh as f32;

    if sx_ratio >= 1.5 && sy_ratio >= 1.5 {
        // Box-filter downsampling (equivalent to INTER_AREA)
        for dy in 0..dh {
            let y0 = (dy as f32 * sy_ratio) as usize;
            let y1 = (((dy + 1) as f32 * sy_ratio).ceil() as usize)
                .min(sh)
                .max(y0 + 1);
            let row_out = dy * dw;
            for dx in 0..dw {
                let x0 = (dx as f32 * sx_ratio) as usize;
                let x1 = (((dx + 1) as f32 * sx_ratio).ceil() as usize)
                    .min(sw)
                    .max(x0 + 1);
                let mut sum = 0u32;
                let mut cnt = 0u32;
                for y in y0..y1 {
                    let base = y * sw;
                    for x in x0..x1 {
                        sum += src[base + x] as u32;
                        cnt += 1;
                    }
                }
                dst[row_out + dx] = sum as f32 / cnt as f32;
            }
        }
    } else {
        // Bilinear interpolation
        for dy in 0..dh {
            let fy = ((dy as f32 + 0.5) * sy_ratio - 0.5).clamp(0.0, (sh - 1) as f32);
            let y0 = fy as usize;
            let y1 = (y0 + 1).min(sh - 1);
            let wy = fy - y0 as f32;
            let row_out = dy * dw;
            let r0 = y0 * sw;
            let r1 = y1 * sw;
            for dx in 0..dw {
                let fx = ((dx as f32 + 0.5) * sx_ratio - 0.5).clamp(0.0, (sw - 1) as f32);
                let x0 = fx as usize;
                let x1 = (x0 + 1).min(sw - 1);
                let wx = fx - x0 as f32;
                let v00 = src[r0 + x0] as f32;
                let v10 = src[r0 + x1] as f32;
                let v01 = src[r1 + x0] as f32;
                let v11 = src[r1 + x1] as f32;
                let top = v00 + (v10 - v00) * wx;
                let bot = v01 + (v11 - v01) * wx;
                dst[row_out + dx] = top + (bot - top) * wy;
            }
        }
    }
}

/// Extract downscaled grayscale ROI directly from BGRA buffer in a single pass.
fn extract_bgra_roi_gray(
    bgra: &[u8],
    fw: usize,
    roi: RectI,
    max_w: usize,
    out: &mut Vec<u8>,
) -> (usize, usize, f32) {
    let rw = roi.w as usize;
    let rh = roi.h as usize;
    let (dw, dh, wscale) = if rw > max_w {
        let s = max_w as f32 / rw as f32;
        (max_w, ((rh as f32 * s).round() as usize).max(16), s)
    } else {
        (rw, rh, 1.0)
    };
    out.clear();
    out.resize(dw * dh, 0);
    let step_x = rw as f32 / dw as f32;
    let step_y = rh as f32 / dh as f32;
    let rx = roi.x as usize;
    let ry = roi.y as usize;

    for dy in 0..dh {
        let sy0 = ry + ((dy as f32 + 0.25) * step_y) as usize;
        let sy1 = ry + ((dy as f32 + 0.75) * step_y) as usize;
        let row_dst = dy * dw;
        for dx in 0..dw {
            let sx0 = rx + ((dx as f32 + 0.25) * step_x) as usize;
            let sx1 = rx + ((dx as f32 + 0.75) * step_x) as usize;
            let mut sum = 0;
            for p in [
                sy0 * fw + sx0,
                sy0 * fw + sx1,
                sy1 * fw + sx0,
                sy1 * fw + sx1,
            ] {
                let p = p * 4;
                sum += 77 * bgra[p + 2] as u32 + 150 * bgra[p + 1] as u32 + 29 * bgra[p] as u32;
            }
            out[row_dst + dx] = (sum >> 10) as u8;
        }
    }
    (dw, dh, wscale)
}

/// Integral-image accelerated 18x18 TM_CCOEFF_NORMED peak finder.
fn find_best_coarse<const SIZE: usize>(
    img: &[f32],
    w: usize,
    h: usize,
    int_sum: &[f64],
    int_sq: &[f64],
    tmpl_zm: &[f32],
    tmpl_l2: f32,
) -> (f32, usize, usize) {
    if w < SIZE || h < SIZE {
        return (-1.0, 0, 0);
    }
    let iw = w + 1;
    let n = (SIZE * SIZE) as f64;
    let mut best_score = -1.0f32;
    let mut best_x = 0usize;
    let mut best_y = 0usize;

    let max_y = h - SIZE;
    let max_x = w - SIZE;
    // Use exact 1px stride on compact levels (Panel & Max-Zoom), 2px stride only on wide zoomed-out levels
    let stride = if w > 260 { 2usize } else { 1usize };

    let mut y = 0usize;
    while y <= max_y {
        let y1 = y + SIZE;
        let r0 = y * iw;
        let r1 = y1 * iw;
        let mut x = 0usize;
        while x <= max_x {
            let x1 = x + SIZE;
            let sum = int_sum[r1 + x1] - int_sum[r0 + x1] - int_sum[r1 + x] + int_sum[r0 + x];
            let sq = int_sq[r1 + x1] - int_sq[r0 + x1] - int_sq[r1 + x] + int_sq[r0 + x];
            let var = sq - (sum * sum) / n;
            if var >= 1600.0 {
                let mut dot = 0.0f32;
                for ty in 0..SIZE {
                    let s_row = (y + ty) * w + x;
                    let t_row = ty * SIZE;
                    let s_slice = &img[s_row..s_row + SIZE];
                    let t_slice = &tmpl_zm[t_row..t_row + SIZE];
                    for tx in 0..SIZE {
                        dot += s_slice[tx] * t_slice[tx];
                    }
                }
                let denom = (var.sqrt() as f32) * tmpl_l2;
                if denom > 1e-6 {
                    let ncc = dot / denom;
                    if ncc > best_score {
                        best_score = ncc;
                        best_x = x;
                        best_y = y;
                    }
                }
            }
            x += stride;
        }
        y += stride;
    }

    // Refine stride-2 coarse peak with its immediate +-1px neighbors (8 checks, ~0.005ms)
    if best_score > 0.25 {
        let bx0 = best_x;
        let by0 = best_y;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nx = bx0 as i32 + dx;
                let ny = by0 as i32 + dy;
                if nx < 0 || ny < 0 || nx as usize > max_x || ny as usize > max_y {
                    continue;
                }
                let x = nx as usize;
                let y = ny as usize;
                let r0 = y * iw;
                let r1 = (y + SIZE) * iw;
                let x1 = x + SIZE;
                let sum = int_sum[r1 + x1] - int_sum[r0 + x1] - int_sum[r1 + x] + int_sum[r0 + x];
                let sq = int_sq[r1 + x1] - int_sq[r0 + x1] - int_sq[r1 + x] + int_sq[r0 + x];
                let var = sq - (sum * sum) / n;
                if var >= 1600.0 {
                    let mut dot = 0.0f32;
                    for ty in 0..SIZE {
                        let s_row = (y + ty) * w + x;
                        let t_row = ty * SIZE;
                        let s_slice = &img[s_row..s_row + SIZE];
                        let t_slice = &tmpl_zm[t_row..t_row + SIZE];
                        for tx in 0..SIZE {
                            dot += s_slice[tx] * t_slice[tx];
                        }
                    }
                    let denom = (var.sqrt() as f32) * tmpl_l2;
                    if denom > 1e-6 {
                        let ncc = dot / denom;
                        if ncc > best_score {
                            best_score = ncc;
                            best_x = x;
                            best_y = y;
                        }
                    }
                }
            }
        }
    }

    (best_score, best_x, best_y)
}

fn build_integrals(img: &[f32], w: usize, h: usize, int_sum: &mut Vec<f64>, int_sq: &mut Vec<f64>) {
    let iw = w + 1;
    let ih = h + 1;
    int_sum.clear();
    int_sum.resize(iw * ih, 0.0);
    int_sq.clear();
    int_sq.resize(iw * ih, 0.0);

    for y in 0..h {
        let mut row_s = 0.0f64;
        let mut row_sq = 0.0f64;
        let src_row = y * w;
        let prev_row = y * iw;
        let curr_row = (y + 1) * iw;
        for x in 0..w {
            let v = img[src_row + x] as f64;
            row_s += v;
            row_sq += v * v;
            int_sum[curr_row + x + 1] = int_sum[prev_row + x + 1] + row_s;
            int_sq[curr_row + x + 1] = int_sq[prev_row + x + 1] + row_sq;
        }
    }
}

impl SkillTreeMatcher {
    pub fn new(assets_dir: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        Self::from_templates(
            HUB_SPECS
                .into_iter()
                .map(|(name, x, y)| (assets_dir.join(name), x, y, false, false)),
            false,
        )
    }

    pub fn for_build(
        bundled: &Path,
        cache: &Path,
        build: &BuildData,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut matcher = if build.hubs.is_empty() {
            if build.source.is_some() || build.class_name != "Barbarian" {
                return Err("缺少当前职业的技能定位模板".into());
            }
            Self::new(bundled)?
        } else {
            Self::from_templates(
                build.hubs.iter().map(|hub| {
                    let name = format!("{}.webp", hub.icon);
                    let mut path = bundled.join(&name);
                    if !path.is_file() {
                        path = cache.join(name);
                    }
                    (path, hub.x, hub.y, hub.distinctive, hub.unique_icon)
                }),
                true,
            )?
        };
        let mut signatures: std::collections::HashMap<String, Vec<SkillSignature>> =
            serde_json::from_str(include_str!("../../../data/assets/skill_tree_anchors.json"))?;
        let mut layouts: std::collections::HashMap<String, Vec<skill_arms::Layout>> =
            serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/skill_arms.json")))?;
        let mut layouts = layouts.remove(&build.class_name).unwrap_or_default();
        for skill in signatures.remove(&build.class_name).unwrap_or_default() {
            if skill.pixels.len() != 16 * 16 * 2 {
                return Err("Invalid skill icon signature size".into());
            }
            let pixels = (0..skill.pixels.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&skill.pixels[i..i + 2], 16))
                .collect::<Result<Vec<_>, _>>()?;
            let (coarse, coarse_norm) =
                Self::skill_pixels::<SKILL_COARSE, { SKILL_COARSE * SKILL_COARSE }>(&pixels);
            let (fine, fine_norm) = Self::skill_pixels::<FINE_T, { FINE_T * FINE_T }>(&pixels);
            std::sync::Arc::get_mut(&mut matcher.skills).unwrap().push(SkillTemplate {
                arms: layouts
                    .iter()
                    .position(|l| {
                        (l.center[0] - skill.x).abs() < 0.11 && (l.center[1] - skill.y).abs() < 0.11
                    })
                    .map(|i| layouts.swap_remove(i).arms)
                    .unwrap_or_default(),
                signature: pixels.try_into().map_err(|_| "Invalid signature length")?,
                x: skill.x,
                y: skill.y,
                coarse,
                coarse_norm,
                fine,
                fine_norm,
            });
        }
        Ok(matcher)
    }

    fn skill_pixels<const SIZE: usize, const N: usize>(pixels: &[u8]) -> ([f32; N], f32) {
        let mut resized = Vec::new();
        resize_gray(pixels, 16, 16, SIZE, SIZE, &mut resized);
        let mean = resized.iter().sum::<f32>() / N as f32;
        let centered = std::array::from_fn(|i| resized[i] - mean);
        let norm = centered.iter().map(|v| v * v).sum::<f32>().sqrt();
        (centered, norm)
    }

    fn from_templates(
        specs: impl IntoIterator<Item = (std::path::PathBuf, f32, f32, bool, bool)>,
        require_class_match: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut tmpls = Vec::new();
        for (path, hx, hy, distinctive, unique_icon) in specs {
            let dyn_img = image::open(&path)?;
            let rgba = dyn_img.to_rgba8();
            let (iw, ih) = (rgba.width() as usize, rgba.height() as usize);
            let mut gray = vec![0u8; iw * ih];
            for (i, px) in rgba.pixels().enumerate() {
                let a = px[3] as f32 / 255.0;
                let r = px[0] as f32 * a + 32.0 * (1.0 - a);
                let g = px[1] as f32 * a + 32.0 * (1.0 - a);
                let b = px[2] as f32 * a + 32.0 * (1.0 - a);
                gray[i] = (0.299 * r + 0.587 * g + 0.114 * b).clamp(0.0, 255.0) as u8;
            }

            let mut t18 = Vec::new();
            resize_gray(&gray, iw, ih, COARSE_T, COARSE_T, &mut t18);
            let m18: f32 = t18.iter().sum::<f32>() / (COARSE_T * COARSE_T) as f32;
            let mut t18_zm = [0.0f32; COARSE_T * COARSE_T];
            let mut sq18 = 0.0f32;
            for i in 0..t18_zm.len() {
                let d = t18[i] - m18;
                t18_zm[i] = d;
                sq18 += d * d;
            }

            let mut t32 = Vec::new();
            resize_gray(&gray, iw, ih, FINE_T, FINE_T, &mut t32);
            let m32: f32 = t32.iter().sum::<f32>() / (FINE_T * FINE_T) as f32;
            let mut t32_zm = [0.0f32; FINE_T * FINE_T];
            let mut sq32 = 0.0f32;
            for i in 0..t32_zm.len() {
                let d = t32[i] - m32;
                t32_zm[i] = d;
                sq32 += d * d;
            }

            tmpls.push(HubTemplate {
                hx,
                hy,
                distinctive,
                unique_icon,
                t18_zm,
                t18_l2: sq18.sqrt().max(1e-6),
                t32_zm,
                t32_l2: sq32.sqrt().max(1e-6),
            });
        }

        Ok(Self {
            tmpls: tmpls.into(),
            skills: Default::default(),
            require_class_match,
            class_confirmed: false,
            skill_view: None,
            motion: TreeMotion::default(),
            last_match: MatchResult::idle(0.0),
            lost_since: None,
        })
    }

    pub fn search_copy(&self) -> Self {
        Self {
            skills: self.skills.clone(),
            tmpls: self.tmpls.clone(),
            require_class_match: self.require_class_match,
            class_confirmed: self.class_confirmed,
            skill_view: self.skill_view,
            motion: TreeMotion::default(),
            last_match: self.last_match,
            lost_since: None,
        }
    }

    pub fn take_lock(&mut self, solved: Self) {
        self.motion = solved.motion;
        self.last_match = solved.last_match;
        self.lost_since = None;
    }

    pub fn view_clip(&self, width: usize, height: usize) -> RectI {
        match self.skill_view {
            Some(ViewKind::Panel) => Self::panel_clip_rect(width, height),
            _ => Self::fullscreen_clip_rect(width, height),
        }
    }

    pub fn reset(&mut self) {
        self.motion.reset();
        self.last_match = MatchResult::idle(0.0);
        self.lost_since = None;
    }

    pub fn needs_class_evidence(&self) -> bool {
        self.require_class_match && !self.class_confirmed
    }

    pub fn set_skill_view(&mut self, view: Option<ViewKind>, confirmed: bool) -> bool {
        let changed = self.skill_view != view || (self.class_confirmed && !confirmed);
        if changed {
            self.reset();
        }
        self.skill_view = view;
        self.class_confirmed = confirmed;
        changed
    }

    pub fn track_bgra(
        &mut self,
        bgra: &[u8],
        width: usize,
        height: usize,
        cursor: (f32, f32),
        dragging: bool,
    ) -> Option<MatchResult> {
        let start = Instant::now();
        if self
            .lost_since
            .is_some_and(|lost| lost.elapsed().as_millis() >= 450)
        {
            self.reset();
            return None;
        }
        let Some(mut matched) =
            self.motion
                .track(bgra, width, height, cursor, dragging, self.last_match)
        else {
            if self.last_match.locked {
                self.lost_since.get_or_insert(start);
            }
            return None;
        };
        matched.mode = if (matched.scale, matched.tx, matched.ty)
            == (
                self.last_match.scale,
                self.last_match.tx,
                self.last_match.ty,
            ) {
            TrackMode::Static
        } else {
            TrackMode::FastTrack
        };
        matched.elapsed_ms = start.elapsed().as_secs_f32() * 1000.0;
        self.lost_since = None;
        self.last_match = matched;
        Some(matched)
    }

    pub fn has_reference(&self) -> bool {
        self.last_match.locked
    }

    pub fn reanchor_after_drag(
        &mut self,
        bgra: &[u8],
        width: usize,
        height: usize,
        cursor: (f32, f32),
    ) -> Option<MatchResult> {
        let start = Instant::now();
        let prior = self.last_match;
        let clip = prior.clip_rect?;
        let icon_px = prior.scale * 148.0 / HUB_TO_CANVAS_SCALE;
        let margin = (height as f32 * 0.13).clamp(56.0, 180.0);
        let mut hits = Vec::new();
        for (idx, tmpl) in self.tmpls.iter().enumerate() {
            let (x, y) = prior.canvas_to_screen(tmpl.hx, tmpl.hy);
            if x + margin < clip.x as f32
                || x - margin >= (clip.x + clip.w) as f32
                || y + margin < clip.y as f32
                || y - margin >= (clip.y + clip.h) as f32
            {
                continue;
            }
            let radius = margin + icon_px * 0.58;
            let left = (x - radius).floor().max(0.0) as usize;
            let top = (y - radius).floor().max(0.0) as usize;
            let right = ((x + radius).ceil() as usize).min(width);
            let bottom = ((y + radius).ceil() as usize).min(height);
            if right <= left || bottom <= top {
                continue;
            }
            let roi = RectI {
                x: left as i32,
                y: top as i32,
                w: (right - left) as i32,
                h: (bottom - top) as i32,
            };
            let (score, cx, cy, ipx) = Self::find_hub_near(bgra, width, height, tmpl, roi, icon_px);
            let icon_scale = ipx / 148.0 * HUB_TO_CANVAS_SCALE;
            if score >= 0.66
                && (cx - x).hypot(cy - y) <= margin
                && (icon_scale / prior.scale - 1.0).abs() < 0.12
            {
                hits.push((score, idx, cx, cy, icon_scale));
            }
        }
        hits.sort_by(|a, b| b.0.total_cmp(&a.0));
        let &(score, idx, x, y, _) = hits.first()?;
        let anchor = &self.tmpls[idx];
        let mut pair = None;
        for &(_, idx, cx, cy, _) in &hits[1..] {
            let other = &self.tmpls[idx];
            let (dx, dy) = (other.hx - anchor.hx, other.hy - anchor.hy);
            let (sx, sy) = (cx - x, cy - y);
            let scale = (sx * dx + sy * dy) / (dx * dx + dy * dy);
            let residual = (sx - scale * dx).hypot(sy - scale * dy);
            if (scale / prior.scale - 1.0).abs() < 0.08 && residual <= (scale * 10.0).max(3.0) {
                pair = Some((
                    scale,
                    (x + cx) * 0.5,
                    (y + cy) * 0.5,
                    (anchor.hx + other.hx) * 0.5,
                    (anchor.hy + other.hy) * 0.5,
                ));
                break;
            }
        }
        // Only a confirmed pair can adjust scale. A single hub can correct translation.
        let (scale, cx, cy, hx, hy) = match pair {
            Some(alignment) => alignment,
            None if score >= 0.72 => (prior.scale, x, y, anchor.hx, anchor.hy),
            None => return None,
        };
        let mut result = MatchResult {
            scale,
            tx: cx - scale * hx,
            ty: cy - scale * hy,
            mode: TrackMode::Pyramid,
            ..prior
        };
        self.motion.seed(bgra, width, height, cursor, result);
        self.lost_since = None;
        result.elapsed_ms = start.elapsed().as_secs_f32() * 1000.0;
        self.last_match = result;
        Some(result)
    }

    fn find_hub_near(
        bgra: &[u8],
        width: usize,
        height: usize,
        tmpl: &HubTemplate,
        roi: RectI,
        icon_px: f32,
    ) -> (f32, f32, f32, f32) {
        let mut gray = Vec::new();
        let (gw, gh, _) = extract_bgra_roi_gray(bgra, width, roi, roi.w as usize, &mut gray);
        let factor = COARSE_T as f32 / icon_px;
        let sw = (gw as f32 * factor).round() as usize;
        let sh = (gh as f32 * factor).round() as usize;
        if sw < COARSE_T || sh < COARSE_T {
            return (-1.0, 0.0, 0.0, icon_px);
        }
        let (mut small, mut integral, mut squared) = (Vec::new(), Vec::new(), Vec::new());
        resize_gray(&gray, gw, gh, sw, sh, &mut small);
        build_integrals(&small, sw, sh, &mut integral, &mut squared);
        let (score, x, y) = find_best_coarse::<COARSE_T>(
            &small,
            sw,
            sh,
            &integral,
            &squared,
            &tmpl.t18_zm,
            tmpl.t18_l2,
        );
        if score < 0.42 {
            return (-1.0, 0.0, 0.0, icon_px);
        }
        let cx = roi.x as f32 + (x as f32 + COARSE_T as f32 * 0.5) * gw as f32 / sw as f32;
        let cy = roi.y as f32 + (y as f32 + COARSE_T as f32 * 0.5) * gh as f32 / sh as f32;
        Self::refine_hub_bgra(bgra, width, height, tmpl, cx, cy, icon_px)
    }

    #[inline]
    fn panel_detect_roi(fw: usize, fh: usize) -> RectI {
        let x = (fw as f32 * 0.642).round() as i32;
        let y = (fh as f32 * 0.130).round() as i32;
        RectI {
            x,
            y,
            w: fw as i32 - x,
            h: (fh as f32 * 0.805).round() as i32,
        }
    }

    #[inline]
    fn panel_clip_rect(fw: usize, fh: usize) -> RectI {
        let x = (fw as f32 * 0.646).round() as i32;
        let y = (fh as f32 * 0.185).round() as i32;
        RectI {
            x,
            y,
            w: (fw as i32 - x - 4).max(16),
            h: (fh as f32 * 0.745).round() as i32,
        }
    }

    #[inline]
    fn fullscreen_clip_rect(fw: usize, fh: usize) -> RectI {
        let y = (fh as f32 * 0.065).round() as i32;
        RectI {
            x: 0,
            y,
            w: fw as i32,
            h: (fh as f32 * 0.875).round() as i32,
        }
    }

    /// Evaluate 32x32 unmasked NCC directly from BGRA screen pixels (zero full-frame copy!).
    fn score_patch_ncc32_bgra(
        bgra: &[u8],
        fw: usize,
        fh: usize,
        cx: f32,
        cy: f32,
        icon_px: f32,
        template: &[f32; FINE_T * FINE_T],
        template_norm: f32,
    ) -> f32 {
        let half = icon_px * 0.5;
        let x0 = cx - half;
        let y0 = cy - half;
        if x0 < 0.0
            || y0 < 0.0
            || (x0 + icon_px) >= fw as f32
            || (y0 + icon_px) >= fh as f32
            || icon_px < 12.0
        {
            return -1.0;
        }
        let mut patch = [0.0f32; FINE_T * FINE_T];
        let step = icon_px / FINE_T as f32;
        let mut sum = 0.0f32;

        for py in 0..FINE_T {
            let fy = y0 + (py as f32 + 0.5) * step;
            let sy = (fy as usize).min(fh - 1);
            let row = sy * fw * 4;
            let out_row = py * FINE_T;
            for px in 0..FINE_T {
                let fx = x0 + (px as f32 + 0.5) * step;
                let sx = (fx as usize).min(fw - 1);
                let p = row + sx * 4;
                let v = (77 * bgra[p + 2] as u32 + 150 * bgra[p + 1] as u32 + 29 * bgra[p] as u32)
                    as f32
                    / 256.0;
                patch[out_row + px] = v;
                sum += v;
            }
        }
        let mean = sum / (FINE_T * FINE_T) as f32;
        let mut dot = 0.0f32;
        let mut sq = 0.0f32;
        for i in 0..patch.len() {
            let d = patch[i] - mean;
            sq += d * d;
            dot += d * template[i];
        }
        let denom = sq.sqrt() * template_norm;
        if denom < 1e-6 {
            -1.0
        } else {
            dot / denom
        }
    }

    fn refine_hub_bgra(
        bgra: &[u8],
        fw: usize,
        fh: usize,
        tmpl: &HubTemplate,
        cx: f32,
        cy: f32,
        ipx: f32,
    ) -> (f32, f32, f32, f32) {
        Self::refine_art(bgra, fw, fh, &tmpl.t32_zm, tmpl.t32_l2, cx, cy, ipx)
    }

    fn refine_art(
        bgra: &[u8],
        fw: usize,
        fh: usize,
        template: &[f32; FINE_T * FINE_T],
        norm: f32,
        mut cx: f32,
        mut cy: f32,
        mut ipx: f32,
    ) -> (f32, f32, f32, f32) {
        let mut best_ncc = Self::score_patch_ncc32_bgra(bgra, fw, fh, cx, cy, ipx, template, norm);
        let stages = [
            ((ipx * 0.08).max(3.0), 0.07f32),
            ((ipx * 0.035).max(1.5), 0.035f32),
            ((ipx * 0.015).max(0.7), 0.015f32),
        ];
        for (step_xy, step_s) in stages {
            for _ in 0..8 {
                let mut best_local = (best_ncc, cx, cy, ipx);
                for &dx in &[-step_xy, 0.0, step_xy] {
                    for &dy in &[-step_xy, 0.0, step_xy] {
                        if dx == 0.0 && dy == 0.0 {
                            continue;
                        }
                        let sc = Self::score_patch_ncc32_bgra(
                            bgra,
                            fw,
                            fh,
                            cx + dx,
                            cy + dy,
                            ipx,
                            template,
                            norm,
                        );
                        if sc > best_local.0 + 1e-4 {
                            best_local = (sc, cx + dx, cy + dy, ipx);
                        }
                    }
                }
                for &ds in &[-step_s, step_s] {
                    let nipx = ipx * (1.0 + ds);
                    let sc =
                        Self::score_patch_ncc32_bgra(bgra, fw, fh, cx, cy, nipx, template, norm);
                    if sc > best_local.0 + 1e-4 {
                        best_local = (sc, cx, cy, nipx);
                    }
                }
                if best_local.0 > best_ncc + 1e-4 {
                    best_ncc = best_local.0;
                    cx = best_local.1;
                    cy = best_local.2;
                    ipx = best_local.3;
                } else {
                    break;
                }
            }
        }
        (best_ncc, cx, cy, ipx)
    }

    fn sample_mean_bgra(bgra: &[u8], fw: usize, roi: RectI, stride: usize) -> f32 {
        let mut sum = 0u64;
        let mut cnt = 0u64;
        let x0 = roi.x.max(0) as usize;
        let y0 = roi.y.max(0) as usize;
        let x1 = (roi.x + roi.w).max(0) as usize;
        let y1 = (roi.y + roi.h).max(0) as usize;
        let mut y = y0;
        while y < y1 {
            let row = y * fw * 4;
            let mut x = x0;
            while x < x1 {
                let p = row + x * 4;
                sum += bgra[p] as u64 + bgra[p + 1] as u64 + bgra[p + 2] as u64;
                cnt += 3;
                x += stride;
            }
            y += stride;
        }
        if cnt == 0 {
            255.0
        } else {
            sum as f32 / cnt as f32
        }
    }

    fn match_hubs_pyramid(
        &self,
        bgra: &[u8],
        fw: usize,
        fh: usize,
        roi: RectI,
        is_panel: bool,
        cancelled: &impl Fn() -> bool,
    ) -> Option<(f32, f32, f32)> {
        let work_max_w = if is_panel { 360 } else { 640 };
        let mut gray = Vec::new();
        let (gw, gh, wscale) = extract_bgra_roi_gray(bgra, fw, roi, work_max_w, &mut gray);

        let fracs: &[f32] = if is_panel {
            &[0.088, 0.110, 0.138, 0.172, 0.215, 0.270]
        } else {
            &[0.032, 0.0355, 0.040, 0.050, 0.063, 0.079, 0.099, 0.124]
        };

        let mut peaks = Vec::new();
        let mut small = Vec::new();
        let mut int_sum = Vec::new();
        let mut int_sq = Vec::new();

        for &frac in fracs {
            let ipx = gw as f32 * frac;
            if ipx < 12.0 {
                continue;
            }
            let s = COARSE_T as f32 / ipx;
            let nw = ((gw as f32 * s).round() as usize).max(COARSE_T + 2);
            let nh = ((gh as f32 * s).round() as usize).max(COARSE_T + 2);
            resize_gray(&gray, gw, gh, nw, nh, &mut small);
            build_integrals(&small, nw, nh, &mut int_sum, &mut int_sq);

            for (idx, tmpl) in self.tmpls.iter().enumerate() {
                if cancelled() {
                    return None;
                }
                let (sc, mx, my) = find_best_coarse::<COARSE_T>(
                    &small,
                    nw,
                    nh,
                    &int_sum,
                    &int_sq,
                    &tmpl.t18_zm,
                    tmpl.t18_l2,
                );
                if sc >= 0.42 {
                    let cx = (mx as f32 + COARSE_T as f32 * 0.5) * gw as f32 / nw as f32;
                    let cy = (my as f32 + COARSE_T as f32 * 0.5) * gh as f32 / nh as f32;
                    peaks.push((sc, idx, cx, cy, ipx));
                }
            }
        }

        peaks.sort_by(|a, b| b.0.total_cmp(&a.0));
        // A strong coarse peak can belong to the wrong zoom. Keep other levels available
        // until each hub has a verified match in the full-resolution frame.
        let mut hits: Vec<(f32, usize, f32, f32, f32, f32)> = Vec::new();
        for &(_, idx, wcx, wcy, wipx) in &peaks {
            if cancelled() { return None; }
            if hits.iter().any(|hit| hit.1 == idx) {
                continue;
            }
            let full_cx = roi.x as f32 + wcx / wscale;
            let full_cy = roi.y as f32 + wcy / wscale;
            let full_ipx = wipx / wscale;
            let tmpl = &self.tmpls[idx];
            let (ncc, rcx, rcy, ripx) =
                Self::refine_hub_bgra(bgra, fw, fh, tmpl, full_cx, full_cy, full_ipx);
            if ncc >= 0.66 {
                let cscale = (ripx / 148.0) * HUB_TO_CANVAS_SCALE;
                if (0.14..=3.5).contains(&cscale) {
                    hits.push((ncc, idx, rcx, rcy, ripx, cscale));
                }
            }
        }

        if hits.is_empty() {
            return None;
        }
        hits.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let is_class_anchor = |hit: &(f32, usize, f32, f32, f32, f32)| {
            !self.require_class_match
                || ((self.class_confirmed || self.tmpls[hit.1].distinctive) && hit.0 >= 0.70)
        };
        for &h1 in hits.iter().filter(|hit| is_class_anchor(hit)) {
            let t1 = &self.tmpls[h1.1];
            for &h2 in hits.iter().filter(|hit| hit.1 != h1.1) {
                let t2 = &self.tmpls[h2.1];
                let dx = t2.hx - t1.hx;
                let dy = t2.hy - t1.hy;
                let sx = h2.2 - h1.2;
                let sy = h2.3 - h1.3;
                let scale = (dx * sx + dy * sy) / (dx * dx + dy * dy);
                let residual = (sx - dx * scale).hypot(sy - dy * scale);
                if (scale - h1.5).abs() < h1.5 * 0.15
                    && (scale - h2.5).abs() < h2.5 * 0.15
                    && residual < (scale * 10.0).max(3.0)
                {
                    let tx = 0.5 * ((h1.2 - t1.hx * scale) + (h2.2 - t2.hx * scale));
                    let ty = 0.5 * ((h1.3 - t1.hy * scale) + (h2.3 - t2.hy * scale));
                    return Some((scale, tx, ty));
                }
            }
        }

        // A shared hub alone cannot establish the canvas pose. With an active
        // tab candidate require a unique hub, a geometric pair, or skill art.
        let &h1 = hits.iter().find(|hit| {
            is_class_anchor(hit) && (self.tmpls[hit.1].unique_icon
                || (!self.require_class_match && self.skill_view.is_none()))
        })?;
        let t1 = &self.tmpls[h1.1];
        let s = h1.5;
        let tx = h1.2 - t1.hx * s;
        let ty = h1.3 - t1.hy * s;
        Some((s, tx, ty))
    }

    fn inside_skill_canvas(fw: usize, fh: usize, roi: RectI, x: f32, y: f32, margin: f32) -> bool {
        let (w, h) = (fw as f32, fh as f32);
        if x < roi.x as f32 + margin
            || x > (roi.x + roi.w) as f32 - margin
            || y < roi.y as f32 + margin
            || y > (roi.y + roi.h) as f32 - margin
        {
            return false;
        }
        // Ignore the stationary points counter, search bar and skill assignment controls.
        if roi.x == 0 {
            !((x - margin < h * 0.316 && y - margin < h * 0.217)
                || (x + margin > w - h * 0.395 && y - margin < h * 0.138)
                || ((x - w * 0.5).abs() < h * 0.235 + margin && y + margin > h * 0.866))
        } else {
            y - margin > h * 0.173 && (x - margin > w - h * 0.392 || y - margin > h * 0.216)
        }
    }

    fn has_skill_rim(bgra: &[u8], width: usize, height: usize, x: f32, y: f32, scale: f32) -> bool {
        let frame = RimFrame {
            pixels: bgra,
            width,
            height,
        };
        frame
            .locate_skill(RimShape::Square, x, y, scale)
            .is_some_and(|(rim, _)| (rim.x - x).hypot(rim.y - y) <= (3.5 * scale).max(2.0))
    }

    fn edge_score(
        &self,
        bgra: &[u8],
        fw: usize,
        fh: usize,
        roi: RectI,
        center: (f32, f32),
        width: f32,
        other: &SkillTemplate,
        minimum: f32,
    ) -> Option<f32> {
        let (cx, cy) = center;
        let mut samples = [(0usize, 0f32); 256];
        let (mut used, mut sum, mut sum_sq) = (0, 0.0, 0.0);
        for row in 0..16 {
            for col in 0..16 {
                let sx = cx + ((col as f32 + 0.5) / 16.0 - 0.5) * width;
                let sy = cy + ((row as f32 + 0.5) / 16.0 - 0.5) * width;
                let d = width / 64.0;
                if !Self::inside_skill_canvas(fw, fh, roi, sx, sy, d + 1.0) {
                    continue;
                }
                let mut value = 0.0;
                for (x, y) in [
                    (sx - d, sy - d),
                    (sx + d, sy - d),
                    (sx - d, sy + d),
                    (sx + d, sy + d),
                ] {
                    let k = (y as usize * fw + x as usize) * 4;
                    value += (77 * bgra[k + 2] as u32
                        + 150 * bgra[k + 1] as u32
                        + 29 * bgra[k] as u32) as f32
                        / 1024.0;
                }
                samples[used] = (row * 16 + col, value);
                used += 1;
                sum += value;
                sum_sq += value * value;
            }
        }
        if used < 144 {
            return None;
        }
        let n = used as f32;
        let energy = (sum_sq - sum * sum / n).max(0.0);
        let correlation = |template: &SkillTemplate| {
            let (mut t, mut tt, mut vt) = (0.0, 0.0, 0.0);
            for &(i, v) in &samples[..used] {
                let a = template.signature[i] as f32;
                t += a;
                tt += a * a;
                vt += v * a;
            }
            (vt - sum * t / n) / (energy * (tt - t * t / n)).max(1.0).sqrt()
        };
        let score = correlation(other);
        (score > minimum
            && self
                .skills
                .iter()
                .filter(|s| !std::ptr::eq(*s, other))
                .all(|s| correlation(s) < score - 0.08))
        .then_some(score)
    }

    // A canvas edge can clip the second icon before its best full-template
    // correlation becomes detectable. Project its possible positions from a
    // verified first icon and correlate only artwork visible inside the canvas.
    fn edge_pair(
        &self,
        bgra: &[u8],
        fw: usize,
        fh: usize,
        roi: RectI,
        anchor: AnchorHit,
    ) -> Option<AnchorHit> {
        let mut best = None;
        let mut best_score = 0.64;
        for other in self.skills.iter() {
            let dx = other.x - anchor.canvas.0;
            let dy = other.y - anchor.canvas.1;
            if dx.hypot(dy) < SKILL_ART_WIDTH * 1.5 {
                continue;
            }
            for i in -24..=24 {
                let scale = anchor.scale * (1.0 + i as f32 * 0.005);
                let width = SKILL_ART_WIDTH * scale;
                let x = anchor.screen.0 + dx * scale;
                let y = anchor.screen.1 + dy * scale;
                if !Self::inside_skill_canvas(fw, fh, roi, x, y, 0.0)
                    || Self::inside_skill_canvas(fw, fh, roi, x, y, width * 0.72)
                {
                    continue;
                }
                for ox in [-0.035, 0.0, 0.035] {
                    for oy in [-0.035, 0.0, 0.035] {
                        let (cx, cy) = (x + ox * width, y + oy * width);
                        if let Some(score) =
                            self.edge_score(bgra, fw, fh, roi, (cx, cy), width, other, best_score)
                        {
                            if let Some(pair) = anchor.pair(AnchorHit {
                                canvas: (other.x, other.y),
                                screen: (cx, cy),
                                scale,
                                score,
                            }) {
                                best_score = score;
                                best = Some(pair);
                            }
                        }
                    }
                }
            }
        }
        best
    }

    // A single hub can get the matrix nearly right while missing a square
    // bezel by several pixels. Refine it against two independent skill icons.
    fn refine_with_pair(
        &self,
        bgra: &[u8],
        fw: usize,
        fh: usize,
        roi: RectI,
        pose: (f32, f32, f32),
    ) -> Option<(f32, f32, f32)> {
        let (scale, tx, ty) = pose;
        let width = scale * SKILL_ART_WIDTH;
        let mut hits = Vec::new();
        for skill in self.skills.iter() {
            let x = skill.x * scale + tx;
            let y = skill.y * scale + ty;
            if !Self::inside_skill_canvas(fw, fh, roi, x, y, width * 0.5) {
                continue;
            }
            let (score, cx, cy, w) =
                Self::refine_art(bgra, fw, fh, &skill.fine, skill.fine_norm, x, y, width);
            if score >= 0.65 && (w / width - 1.0).abs() < 0.18 {
                hits.push(AnchorHit {
                    canvas: (skill.x, skill.y),
                    screen: (cx, cy),
                    scale,
                    score,
                });
            }
        }
        let mut best: Option<AnchorHit> = None;
        for (i, &a) in hits.iter().enumerate() {
            for &b in &hits[i + 1..] {
                if a.score.max(b.score) < 0.74 {
                    continue;
                }
                if let Some(pair) = a.pair(b) {
                    if best.is_none_or(|old| pair.score > old.score) {
                        best = Some(pair);
                    }
                }
            }
        }
        best.map(AnchorHit::pose)
    }

    fn match_skill_pair(
        &self,
        bgra: &[u8],
        fw: usize,
        fh: usize,
        roi: RectI,
        cancelled: &impl Fn() -> bool,
    ) -> Option<(f32, f32, f32)> {
        let mut gray = Vec::new();
        let (gw, gh, sampling) = extract_bgra_roi_gray(bgra, fw, roi, 640, &mut gray);
        let mut small = Vec::new();
        let mut sums = Vec::new();
        let mut squares = Vec::new();
        for &fraction in HUB_WIDTHS {
            let width = fh as f32 * fraction * SKILL_ART_WIDTH / HUB_CANVAS_WIDTH;
            let factor = SKILL_COARSE as f32 / (width * sampling);
            let nw = (gw as f32 * factor).round() as usize;
            let nh = (gh as f32 * factor).round() as usize;
            if nw < SKILL_COARSE || nh < SKILL_COARSE || width < 14.0 {
                continue;
            }
            resize_gray(&gray, gw, gh, nw, nh, &mut small);
            build_integrals(&small, nw, nh, &mut sums, &mut squares);
            let mut peaks = Vec::new();
            for skill in self.skills.iter() {
                if cancelled() {
                    return None;
                }
                let (coarse, x, y) = find_best_coarse::<SKILL_COARSE>(
                    &small,
                    nw,
                    nh,
                    &sums,
                    &squares,
                    &skill.coarse,
                    skill.coarse_norm,
                );
                if coarse >= 0.70 {
                    peaks.push((coarse, skill, x, y));
                }
            }
            peaks.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
            let mut skills = Vec::new();
            for &(coarse, skill, x, y) in peaks.iter().take(16) {
                let cx = roi.x as f32
                    + (x as f32 + SKILL_COARSE as f32 * 0.5) * roi.w as f32 / nw as f32;
                let cy = roi.y as f32
                    + (y as f32 + SKILL_COARSE as f32 * 0.5) * roi.h as f32 / nh as f32;
                if !Self::inside_skill_canvas(fw, fh, roi, cx, cy, width * 0.5) {
                    continue;
                }
                let (score, x, y, art_width) =
                    Self::refine_art(bgra, fw, fh, &skill.fine, skill.fine_norm, cx, cy, width);
                if score >= 0.58 && (art_width / width - 1.0).abs() <= 0.18 {
                    skills.push((
                        AnchorHit {
                            canvas: (skill.x, skill.y),
                            screen: (x, y),
                            scale: width / SKILL_ART_WIDTH,
                            score,
                        },
                        coarse,
                    ));
                }
            }
            let mut best: Option<AnchorHit> = None;
            for (index, &(first, first_coarse)) in skills.iter().enumerate() {
                for &(second, second_coarse) in &skills[index + 1..] {
                    let strongest = first.score.max(second.score);
                    let weakest = first.score.min(second.score);
                    if strongest < 0.72 {
                        continue;
                    }
                    let Some(pair) = first.pair(second) else {
                        continue;
                    };
                    if pair.score < 0.665 || best.is_some_and(|hit| hit.score >= pair.score) {
                        continue;
                    }
                    // Dimmed artwork can lose fine detail while both symbols
                    // still agree at the coarser resolution.
                    let strong_art = weakest >= 0.73
                        || (first_coarse.min(second_coarse) >= 0.86 && strongest >= 0.74);
                    if strong_art
                        || (pair.score >= 0.69
                            && weakest >= 0.64
                            && [first, second].iter().any(|hit| {
                                Self::has_skill_rim(
                                    bgra,
                                    fw,
                                    fh,
                                    hit.screen.0,
                                    hit.screen.1,
                                    pair.scale,
                                )
                            }))
                    {
                        best = Some(pair);
                    }
                }
            }
            if let Some(pair) = best {
                return Some(pair.pose());
            }
            for &(anchor, coarse) in &skills {
                if coarse >= 0.74
                    && anchor.score >= 0.72
                    && Self::has_skill_rim(
                        bgra,
                        fw,
                        fh,
                        anchor.screen.0,
                        anchor.screen.1,
                        anchor.scale,
                    )
                {
                    if let Some(pair) = self.edge_pair(bgra, fw, fh, roi, anchor) {
                        return Some(pair.pose());
                    }
                    if let Some(skill) = self
                        .skills
                        .iter()
                        .find(|s| (s.x, s.y) == anchor.canvas && !s.arms.is_empty())
                    {
                        let frame = RimFrame {
                            pixels: bgra,
                            width: fw,
                            height: fh,
                        };
                        if let Some(scale) =
                            skill_arms::fit(&frame, roi, anchor.screen, anchor.scale, &skill.arms)
                        {
                            let correlation = |template: &SkillTemplate| {
                                Self::score_patch_ncc32_bgra(
                                    bgra,
                                    fw,
                                    fh,
                                    anchor.screen.0,
                                    anchor.screen.1,
                                    scale * SKILL_ART_WIDTH,
                                    &template.fine,
                                    template.fine_norm,
                                )
                            };
                            let score = correlation(skill);
                            if score >= 0.65
                                && self
                                    .skills
                                    .iter()
                                    .filter(|s| !std::ptr::eq(*s, skill))
                                    .all(|s| correlation(s) < score - 0.08)
                            {
                                return Some(AnchorHit { scale, ..anchor }.pose());
                            }
                        }
                    }
                }
            }
        }
        None
    }

    #[cfg(test)]
    pub fn acquire_bgra(
        &mut self,
        bgra: &[u8],
        fw: usize,
        fh: usize,
        cursor: (f32, f32),
    ) -> MatchResult {
        self.acquire_until_cancelled(bgra, fw, fh, cursor, || false)
    }

    pub fn acquire_until_cancelled(
        &mut self,
        bgra: &[u8],
        fw: usize,
        fh: usize,
        cursor: (f32, f32),
        cancelled: impl Fn() -> bool,
    ) -> MatchResult {
        let t0 = Instant::now();
        let left_roi = RectI {
            x: (fw as f32 * 0.05) as i32,
            y: (fh as f32 * 0.15) as i32,
            w: (fw as f32 * 0.50) as i32,
            h: (fh as f32 * 0.70) as i32,
        };
        let panel = Self::panel_detect_roi(fw, fh);
        let candidates = [
            (
                ViewKind::Fullscreen,
                left_roi,
                Self::fullscreen_clip_rect(fw, fh),
                Self::fullscreen_clip_rect(fw, fh),
                68.0,
                16,
            ),
            (
                ViewKind::Panel,
                panel,
                panel,
                Self::panel_clip_rect(fw, fh),
                75.0,
                12,
            ),
        ];
        for (view, gate, roi, clip, brightness, stride) in candidates {
            if cancelled() { break; }
            if self.skill_view.is_some_and(|known| known != view)
                || (self.skill_view.is_none()
                    && Self::sample_mean_bgra(bgra, fw, gate, stride) >= brightness)
            {
                continue;
            }
            if let Some((scale, tx, ty)) =
                match self.match_hubs_pyramid(bgra, fw, fh, roi, view == ViewKind::Panel, &cancelled) {
                    Some(pose)
                        if self.class_confirmed
                            && pose.0 * SKILL_ART_WIDTH >= fh as f32 * 0.043 =>
                    {
                        self.refine_with_pair(bgra, fw, fh, roi, pose)
                            .or(Some(pose))
                    }
                    None if self.class_confirmed && !self.skills.is_empty() && !cancelled() => {
                        self.match_skill_pair(bgra, fw, fh, roi, &cancelled)
                    }
                    hub => hub,
                }
            {
                let mut matched = MatchResult {
                    locked: true,
                    scale,
                    tx,
                    ty,
                    elapsed_ms: 0.0,
                    mode: TrackMode::Pyramid,
                    view,
                    clip_rect: Some(clip),
                };
                self.motion.seed(bgra, fw, fh, cursor, matched);
                matched.elapsed_ms = t0.elapsed().as_secs_f32() * 1000.0;
                self.last_match = matched;
                self.lost_since = None;
                return matched;
            }
        }
        MatchResult::idle(t0.elapsed().as_secs_f32() * 1000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::imageops::FilterType;

    fn cold_fixture(
        name: &str,
        left: u32,
        top: u32,
        view: ViewKind,
    ) -> (SkillTreeMatcher, Vec<u8>) {
        let project = Path::new(env!("CARGO_MANIFEST_DIR"));
        let data = project.join("../../data");
        let assets = data.join("assets");
        let build = BuildData::load(&data.join("build_25BM.json")).unwrap();
        let mut matcher = SkillTreeMatcher::for_build(&assets, &assets, &build).unwrap();
        matcher.set_skill_view(Some(view), true);
        let path = project.join(format!("../../test/fixtures/skill-pair-{name}.webp"));
        let crop = image::open(path).unwrap().to_rgba8();
        let mut pixels = vec![0; 2560 * 1440 * 4];
        for (x, y, p) in crop.enumerate_pixels() {
            let i = (((y + top) * 2560 + x + left) * 4) as usize;
            pixels[i..i + 4].copy_from_slice(&[p[2], p[1], p[0], 255]);
        }
        (matcher, pixels)
    }

    #[test]
    fn stationary_tree_waits_for_class_then_resumes_on_the_same_pixels() {
        use std::time::Duration;
        let (mut matcher, pixels) = cold_fixture("full", 1600, 0, ViewKind::Fullscreen);
        // Use the imported guide policy with the existing skill-pair crop.
        // The legacy fixture itself has no class-specific hub metadata.
        matcher.require_class_match = true;
        matcher.set_skill_view(Some(ViewKind::Fullscreen), false);
        assert!(matcher.needs_class_evidence());
        let mut search = crate::skill_search::SkillSearch::new().unwrap();
        let cursor = (800.0, 800.0);
        let now = Instant::now();
        search.submit(&matcher, &pixels, 2560, 1440, cursor, false, true, now);
        assert!(search.pending());
        while search.pending() {
            assert!(search.poll(&mut matcher, now).is_none());
            assert!(now.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(3));
        }
        let later = now + Duration::from_secs(60);
        search.observe(&pixels, 2560, matcher.view_clip(2560, 1440));
        search.submit(&matcher, &pixels, 2560, 1440, cursor, false, true, later);
        assert!(!search.pending());
        matcher.set_skill_view(Some(ViewKind::Fullscreen), true);
        // The matcher itself must release the class gate even on an unchanged
        // frame. The main loop additionally resets the backoff on class change.
        search.submit(&matcher, &pixels, 2560, 1440, cursor, false, true, later);
        while search.poll(&mut matcher, later).is_none() {
            assert!(search.pending() && now.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(3));
        }
        assert!(matcher.has_reference());
    }

    #[test]
    fn switching_from_skills_clears_highlights_on_activity_panels() {
        use crate::{
            character_class::ClassFrame, markers_moved, paragon::Frame, scene, update_skill_candidate,
        };

        let (mut matcher, mut tree) = cold_fixture("full", 1600, 0, ViewKind::Fullscreen);
        // The real skill crop contains the nodes; restore its cropped-out tab.
        for y in 35..80 {
            for x in 1190..1270 {
                tree[(y * 2560 + x) * 4 + 2] = 180;
            }
        }
        let tab = |pixels: &[u8]| {
            let f = Frame { pixels, width: 2560, height: 1440 };
            scene::classify(&f, ClassFrame::new(pixels, f.width, f.height).unwrap())
        };
        let cursor = (800.0, 800.0);
        for file in ["war-plans.png", "spirit-brazier.png", "blacksmith-salvage.png"] {
            let mut image = image::open(Path::new("../../test/fixtures").join(file)).unwrap().into_rgba8();
            assert_eq!(image.dimensions(), (2560, 1440));
            for pixel in image.pixels_mut() { pixel.0.swap(0, 2); }
            for generic_candidate in [false, true] {
                matcher.set_skill_view(None, false);
                let mut current = MatchResult::idle(0.0);
                assert!(update_skill_candidate(&mut matcher, &mut current, tab(&tree), true));
                assert!(!current.locked);
                current = matcher.acquire_bgra(&tree, 2560, 1440, cursor);
                assert!(current.locked);
                let presented = current;

                // Also exercise an unrecognized menu with the same red tab:
                // bypass the known activity header and retain the prior view.
                let menu = if generic_candidate {
                    Frame { pixels: image.as_raw(), width: 2560, height: 1440 }
                        .character_tab()
                        .map_or(scene::Scene::Unknown, scene::Scene::from)
                } else {
                    tab(image.as_raw())
                };
                let changed = update_skill_candidate(&mut matcher, &mut current, menu, true);
                if generic_candidate {
                    assert!(!changed);
                    assert!(matcher.track_bgra(&image, 2560, 1440, cursor, false).is_none());
                    current = matcher.acquire_bgra(&image, 2560, 1440, cursor);
                } else {
                    assert!(changed && !matcher.has_reference());
                }
                assert!(!current.locked, "{file}: {current:?}");
                assert!(markers_moved(presented, current, 2560, 1440), "{file}");
            }
        }
    }

    #[test]
    fn cold_skill_anchors_place_lunging_strike_on_its_bezel() {
        for (name, left, top, view, x, y) in [
            ("panel", 1640, 0, ViewKind::Panel, 2447.0, 534.0),
            ("full", 1600, 0, ViewKind::Fullscreen, 2405.0, 872.0),
            ("single", 1640, 0, ViewKind::Panel, 2446.0, 846.0),
            (
                "single-full",
                1650,
                625,
                ViewKind::Fullscreen,
                2426.0,
                862.0,
            ),
        ] {
            let (mut matcher, pixels) = cold_fixture(name, left, top, view);
            let cursor = (800.0, 800.0);
            let pose = if name == "panel" {
                let mut search = crate::skill_search::SkillSearch::new().unwrap();
                let start = Instant::now();
                search.submit(&matcher, &pixels, 2560, 1440, cursor, false, true, start);
                loop {
                    if let Some((matched, reference)) = search.poll(&mut matcher, Instant::now()) {
                        assert_eq!(reference, pixels);
                        assert!(matcher.has_reference());
                        break matched;
                    }
                    assert!(search.pending() && start.elapsed() < std::time::Duration::from_secs(30));
                    std::thread::sleep(std::time::Duration::from_millis(3));
                }
            } else {
                matcher.acquire_bgra(&pixels, 2560, 1440, cursor)
            };
            assert!(pose.locked, "{name}");
            if name.starts_with("single") {
                assert!((pose.scale - 1.845).abs() < 0.035, "{name}: {pose:?}");
            }
            let (cx, cy) = pose.canvas_to_screen(1094.8, 1083.8);
            let frame = RimFrame {
                pixels: &pixels,
                width: 2560,
                height: 1440,
            };
            let (rim, _) = frame
                .locate_skill(RimShape::Square, cx, cy, pose.scale)
                .unwrap();
            assert!((rim.x - x).hypot(rim.y - y) < 8.0, "{name}");
        }
    }

    // Keep the skill artwork and the other evidence intact. For a missing line,
    // interpolate its background from both flanks to avoid drawing a new stripe.
    fn mask_support(pixels: &[u8], skill: &SkillTemplate, remove_tips: bool) -> Vec<u8> {
        // Measured on the native screenshot independently of the matcher.
        let (cx, cy, reference_scale) = (2446.0, 846.0, 1.845);
        let mut masked = pixels.to_vec();
        for tip in skill.arms.iter().flatten() {
            let from = (
                cx + tip.from[0] * reference_scale,
                cy + tip.from[1] * reference_scale,
            );
            let to = (
                cx + tip.to[0] * reference_scale,
                cy + tip.to[1] * reference_scale,
            );
            let shape = if tip.diamond {
                RimShape::Diamond
            } else {
                RimShape::Circle
            };
            let radius = shape.nominal_rim(to.0, to.1, reference_scale).rx;
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let len = dx.hypot(dy);
            let pad = radius.ceil() as i32 + 9;
            for py in
                (from.1.min(to.1) as i32 - pad).max(0)..=(from.1.max(to.1) as i32 + pad).min(1439)
            {
                for px in (from.0.min(to.0) as i32 - pad).max(0)
                    ..=(from.0.max(to.0) as i32 + pad).min(2559)
                {
                    let (u, v) = (px as f32 - from.0, py as f32 - from.1);
                    let along = (u * dx + v * dy) / len;
                    let across = (u * dy - v * dx).abs() / len;
                    let erase = if remove_tips {
                        (px as f32 - to.0).abs().max((py as f32 - to.1).abs()) <= radius + 7.0
                    } else {
                        along >= 6.0 * reference_scale
                            && along < len - radius - 2.0
                            && across <= 7.0 * reference_scale
                    };
                    if erase {
                        let i = (py as usize * 2560 + px as usize) * 4;
                        if remove_tips {
                            masked[i..i + 3].fill(20);
                        } else {
                            let flank = 10.0 * reference_scale;
                            let signed = (dx * v - dy * u) / len;
                            let sample = |offset: f32| {
                                let step = offset - signed;
                                let sx = (px as f32 - dy / len * step).round() as usize;
                                let sy = (py as f32 + dx / len * step).round() as usize;
                                (sy * 2560 + sx) * 4
                            };
                            let l = sample(-flank);
                            let r = sample(flank);
                            let t = (signed / flank + 1.0) * 0.5;
                            for c in 0..3 {
                                masked[i + c] = ((1.0 - t) * pixels[l + c] as f32
                                    + t * pixels[r + c] as f32)
                                    .round() as u8;
                            }
                        }
                    }
                }
            }
        }
        masked
    }

    #[test]
    fn isolated_skill_needs_connectors_and_upgrade_bezels() {
        for remove_tips in [false, true] {
            let (mut matcher, pixels) = cold_fixture("single", 1640, 0, ViewKind::Panel);
            let skill = matcher
                .skills
                .iter()
                .find(|s| (s.x - 1094.8).abs() < 0.1 && (s.y - 1083.8).abs() < 0.1)
                .unwrap();
            let masked = mask_support(&pixels, skill, remove_tips);
            let after = matcher.acquire_bgra(&masked, 2560, 1440, (800.0, 800.0));
            assert!(
                !after.locked,
                "missing evidence, remove_tips={remove_tips}: {after:?}"
            );
            if remove_tips {
                let cursor = (800.0, 800.0);
                let mut search = crate::skill_search::SkillSearch::new().unwrap();
                let start = Instant::now();
                search.submit(&matcher, &masked, 2560, 1440, cursor, false, true, start);
                let submitted = start.elapsed();
                let mut ticks = 0;
                while search.pending() {
                    assert!(search.poll(&mut matcher, Instant::now()).is_none());
                    assert!(start.elapsed() < std::time::Duration::from_secs(30));
                    if search.pending() {
                        ticks += 1;
                        std::thread::sleep(std::time::Duration::from_millis(3));
                    }
                }
                println!(
                    "failed skill search: synchronous={:.2}ms dispatch={:.2}ms background_delivery={:.2}ms caller_ticks={ticks}",
                    after.elapsed_ms, submitted.as_secs_f64() * 1000.0, start.elapsed().as_secs_f64() * 1000.0
                );
                crate::telemetry::flush();
            }
        }
    }

    #[test]
    fn drag_settle_corrects_a_stable_but_shifted_match() {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/assets");
        let mut matcher = SkillTreeMatcher::new(&data).unwrap();
        let (width, height) = (1280, 720);
        let mut frame = vec![32; width * height * 4];
        let target = MatchResult {
            locked: true,
            scale: 0.61,
            tx: -245.0,
            ty: -450.0,
            mode: TrackMode::Pyramid,
            view: ViewKind::Fullscreen,
            clip_rect: Some(SkillTreeMatcher::fullscreen_clip_rect(width, height)),
            ..MatchResult::idle(0.0)
        };
        let size = (target.scale * 148.0 / HUB_TO_CANVAS_SCALE).round() as u32;
        for (name, hx, hy) in HUB_SPECS.into_iter().take(2) {
            let template = image::open(data.join(name)).unwrap().to_rgba8();
            let template = image::imageops::resize(&template, size, size, FilterType::Triangle);
            let (cx, cy) = target.canvas_to_screen(hx, hy);
            let left = (cx - size as f32 * 0.5).round() as usize;
            let top = (cy - size as f32 * 0.5).round() as usize;
            for (x, y, rgba) in template.enumerate_pixels() {
                let i = ((top + y as usize) * width + left + x as usize) * 4;
                let alpha = rgba[3] as f32 / 255.0;
                for channel in 0..3 {
                    frame[i + channel] =
                        (rgba[2 - channel] as f32 * alpha + 32.0 * (1.0 - alpha)) as u8;
                }
            }
        }
        let drifted = MatchResult {
            tx: target.tx - 65.0,
            ty: target.ty + 49.0,
            ..target
        };
        let cursor = (580.0, 300.0);
        matcher.last_match = drifted;
        let aligned = matcher
            .reanchor_after_drag(&frame, width, height, cursor)
            .unwrap();
        for (_, hx, hy) in HUB_SPECS.into_iter().take(2) {
            let (x, y) = target.canvas_to_screen(hx, hy);
            let (ax, ay) = aligned.canvas_to_screen(hx, hy);
            assert!((x - ax).hypot(y - ay) < 3.0, "{aligned:?}");
        }
        assert!((aligned.scale - target.scale).abs() < 0.01);
    }
}
