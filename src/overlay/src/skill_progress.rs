//! Read only a confirmed skill tree and its visible action bar. A build rank,
//! a rank on a game badge and the contents of an action slot are independent.
use crate::build_data::{
    class_mechanics::definition, BuildData, SkillGoal, SkillNode, SkillPlan as Plan, SkillReward,
};
use crate::icon_rim::{IconRim, RimFrame, RimShape};
use crate::matcher::ViewKind;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

pub(crate) mod identity;

pub(crate) mod assignment;
pub(crate) mod drawer;

fn number(v: &Value) -> Option<u32> {
    u32::try_from(v.as_u64()?).ok()
}

fn text(v: &Value) -> Option<&str> {
    v.as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control))
}

impl BuildData {
    // Build or replace all variant targets before publishing this snapshot.
    // Changing the selected variant only changes which plan we borrow.
    pub(crate) fn with_skill_plans(mut self) -> Self {
        for i in 0..self.variants.len() {
            self.variants[i].skill_plan = Plan::read(&self, i).map(Box::new);
        }
        self
    }
}

impl Plan {
    pub(crate) fn read(build: &BuildData, index: usize) -> Option<Self> {
        let variant = build.variants.get(index)?;
        let source = variant.source.as_ref()?;
        let catalog = &build.class_catalog;
        let table = &catalog["skills"];
        let class = build.class_name.as_str();
        if build.source.as_ref()?.version != 1
            || source.number != index + 1
            || catalog["char"] != class
            || table.as_array()?.len() > 128
        {
            return None;
        }
        // Missing bar slots do not invalidate a tree. Missing tree geometry
        // does not invalidate the ability attached to an explicit bar slot.
        let bar = source
            .fields
            .get("equipSkills")
            .and_then(Value::as_array)
            .filter(|slots| slots.len() == 6);
        let requested = bar.map_or(0, |bar| {
            bar.iter().filter(|s| text(&s["key"]).is_some()).count()
        });
        let slots = std::array::from_fn(|i| {
            let bar = bar?;
            let target = &bar[i];
            let key = text(&target["key"])?;
            if bar.iter().filter(|entry| entry["key"] == key).count() != 1 {
                return None;
            }
            let row = definition(table, class, key)?;
            let icon = number(&row["icon"])?;
            let shown = number(&target["icon"])?;
            // Some major branches change the planner art. Do not bind an
            // unexplained icon to a base ability, even on a matching key.
            if icon != shown {
                let modifiers = row["mods"].as_array()?;
                let known = target["mods"].as_array()?.iter().any(|selected| {
                    let mut rows = modifiers
                        .iter()
                        .filter(|entry| selected.is_string() && entry["engName"] == *selected);
                    rows.next()
                        .is_some_and(|m| number(&m["icon"]) == Some(shown))
                        && rows.next().is_none()
                });
                if !known {
                    return None;
                }
            }
            Some(SkillGoal {
                name: text(&row["name"])?.to_owned(),
                icon,
            })
        });
        let mut rewards = HashMap::new();
        if let Some(points) = source.fields.get("skill").and_then(Value::as_object) {
            for row in table.as_array()? {
                if row["char"] != class {
                    continue;
                }
                let (Some(id), Some(icon)) = (number(&row["id"]), number(&row["icon"])) else {
                    continue;
                };
                let mut add = |item: &Value, key: String, branch: bool| {
                    let (Some(node), Some(name), Some(rank)) = (
                        number(&item["node"]),
                        text(&item["name"]),
                        points.get(&key).and_then(number),
                    ) else {
                        return;
                    };
                    if rank == 0 {
                        return;
                    }
                    let reward = SkillReward {
                        name: name.to_owned(),
                        icon,
                        branch,
                        points: rank,
                    };
                    rewards
                        .entry(node)
                        .and_modify(|r| *r = None)
                        .or_insert(Some(reward));
                };
                add(row, id.to_string(), false);
                for branch in row["mods"].as_array().into_iter().flatten() {
                    if let Some(modifier) = number(&branch["id"]) {
                        add(branch, format!("{id}_{modifier}"), true);
                    }
                }
            }
        }
        Some(Self {
            class: class.to_owned(),
            requested,
            slots,
            rewards,
        })
    }

    fn reward(&self, node: &SkillNode) -> Option<&SkillReward> {
        self.rewards.get(&node.id)?.as_ref().filter(|r| {
            r.points == node.points
                && node.points <= node.max_ranks
                && if r.branch {
                    node.kind == "major" || node.kind == "minor"
                } else {
                    node.kind == "skill" && node.name == r.name
                }
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Binding {
    Unknown,
    Equipped(usize),
    Absent,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Bar([Option<u32>; 6]);

impl Bar {
    fn binding(&self, icon: u32) -> Binding {
        let mut positions = self
            .0
            .iter()
            .enumerate()
            .filter(|(_, observed)| **observed == Some(icon));
        match (positions.next(), positions.next()) {
            (Some((i, _)), None) => Binding::Equipped(i + 1),
            (None, None) if self.0.iter().all(Option::is_some) => Binding::Absent,
            _ => Binding::Unknown,
        }
    }

    fn summary(&self, plan: &Plan) -> Option<String> {
        let mut detail = Vec::new();
        let count = plan.requested;
        let mut correct = 0;
        let mut unknown = count - plan.slots.iter().flatten().count();
        for (i, target) in plan.slots.iter().enumerate() {
            let Some(target) = target else {
                continue;
            };
            if !supported(&plan.class, target.icon) {
                unknown += 1;
                continue;
            }
            match self.binding(target.icon) {
                Binding::Equipped(pos) if pos == i + 1 => correct += 1,
                Binding::Equipped(pos) => detail.push(format!("{} {}→{}", target.name, pos, i + 1)),
                Binding::Absent => detail.push(format!("{} 未装·目标{}", target.name, i + 1)),
                Binding::Unknown => unknown += 1,
            }
        }
        if count == 0 || unknown == count {
            return None;
        }
        if unknown > 0 {
            detail.push(format!("{unknown} 项待确认"));
        }
        let mut s = format!("技能栏 {correct}/{count} 同位");
        for part in detail {
            s.push_str(" · ");
            s.push_str(&part);
        }
        Some(s)
    }
}

struct Template {
    icon: u32,
    pixels: [f32; 256],
}

fn templates(class: &str) -> Option<&'static [Template]> {
    static TEMPLATES: OnceLock<HashMap<String, Vec<Template>>> = OnceLock::new();
    let all = TEMPLATES.get_or_init(|| {
        let mut result = HashMap::new();
        let Ok(Value::Object(groups)) =
            serde_json::from_str(include_str!("../../../data/assets/skill_tree_anchors.json"))
        else {
            return result;
        };
        for (class, group) in groups {
            let rows = group
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| {
                    let icon = number(&row["icon"])?;
                    let encoded = row["pixels"].as_str()?.as_bytes();
                    if encoded.len() != 512 {
                        return None;
                    }
                    let mut pixels = [0.0; 256];
                    for (v, hex) in pixels.iter_mut().zip(encoded.chunks_exact(2)) {
                        *v = u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()? as f32;
                    }
                    let mean = pixels.iter().sum::<f32>() / 256.;
                    let norm = pixels
                        .iter()
                        .map(|v| (v - mean).powi(2))
                        .sum::<f32>()
                        .sqrt();
                    if norm <= 0. {
                        return None;
                    }
                    for v in &mut pixels {
                        *v = (*v - mean) / norm;
                    }
                    Some(Template { icon, pixels })
                })
                .collect();
            result.insert(class, rows);
        }
        result
    });
    all.get(class).map(Vec::as_slice)
}

fn supported(class: &str, icon: u32) -> bool {
    templates(class).is_some_and(|items| items.iter().filter(|t| t.icon == icon).count() == 1)
}

fn score_templates(
    choices: &[Template],
    pixels: &[f32; 256],
    mean: f32,
    mut record: impl FnMut(&Template, f32),
) {
    // Four independent dot products in the original accumulation order.
    let mut blocks = choices.chunks_exact(4);
    for block in &mut blocks {
        let mut sums = [0.0; 4];
        for (i, pixel) in pixels.iter().enumerate() {
            let centered = pixel - mean;
            for j in 0..4 {
                sums[j] += block[j].pixels[i] * centered;
            }
        }
        for (item, sum) in block.iter().zip(sums) {
            record(item, sum);
        }
    }
    for t in blocks.remainder() {
        let dot: f32 = t
            .pixels
            .iter()
            .zip(pixels)
            .map(|(t, p)| t * (p - mean))
            .sum();
        record(t, dot);
    }
}

const ICON_SCORE: f32 = 0.72;

fn icon_at(frame: &RimFrame<'_>, choices: &[Template], x: f32, y: f32, size: f32) -> Option<u32> {
    let (icon, score) = icon_candidate::<false>(frame, choices, x, y, size)?;
    (score >= ICON_SCORE).then_some(icon)
}

// Both samplers require an unambiguous winner. The area check only samples
// the original centre, never an additional grid of shifted candidates.
fn icon_candidate<const AREA: bool>(
    frame: &RimFrame<'_>,
    choices: &[Template],
    x: f32,
    y: f32,
    size: f32,
) -> Option<(u32, f32)> {
    let (mut best, mut runner_up, mut icon) = (0.0_f32, 0.0_f32, None);
    let step = size / 52.;
    if size < 24.
        || x < size
        || y < size
        || x + size > frame.width as f32
        || y + size > frame.height as f32
    {
        return None;
    }
    for dy in [-step, 0., step] {
        for dx in [-step, 0., step] {
            if AREA && (dx != 0. || dy != 0.) {
                continue;
            }
            let mut pixels = [0.0; 256];
            for (i, value) in pixels.iter_mut().enumerate() {
                let sx = (x + dx + ((i % 16) as f32 - 7.5) * size / 16.) as usize;
                let sy = (y + dy + ((i / 16) as f32 - 7.5) * size / 16.) as usize;
                let luma = |x, y| {
                    let p = &frame.pixels[4 * (y * frame.width + x)..];
                    0.299 * p[2] as f32 + 0.587 * p[1] as f32 + 0.114 * p[0] as f32
                };
                *value = if AREA {
                    let mut sum = 0.;
                    for v in sy - 1..=sy + 1 {
                        sum += luma(sx - 1, v) + luma(sx, v) + luma(sx + 1, v);
                    }
                    sum / 9.
                } else {
                    luma(sx, sy)
                };
            }
            let mean = pixels.iter().sum::<f32>() / 256.;
            let norm = pixels
                .iter()
                .map(|v| (v - mean).powi(2))
                .sum::<f32>()
                .sqrt();
            if norm < 16. * 8. {
                continue;
            }
            let record = |t: &Template, dot: f32| {
                let score = dot / norm;
                if score > best {
                    if icon != Some(t.icon) {
                        runner_up = best;
                    }
                    best = score;
                    icon = Some(t.icon);
                } else if icon != Some(t.icon) {
                    runner_up = runner_up.max(score);
                }
            };
            score_templates(choices, &pixels, mean, record);
        }
    }
    icon.filter(|_| best - runner_up >= 0.10)
        .map(|id| (id, best))
}

fn observe_bar(frame: &RimFrame<'_>, class: &str, view: ViewKind) -> Bar {
    if view != ViewKind::Panel
        || frame.height < 720
        || frame.width < frame.height
        || frame.pixels.len() != frame.width * frame.height * 4
    {
        return Bar::default();
    }
    let Some(templates) = templates(class) else {
        return Bar::default();
    };
    let scale = frame.height as f32 / 1152.;
    let x = |i: usize| frame.width as f32 * 0.5 + (i as f32 - 2.5) * 67.35 * scale;
    let y = frame.height as f32 - 79.5 * scale;
    let mut retry = [None; 6];
    let measured: [Option<u32>; 6] = std::array::from_fn(|i| {
        let (icon, score) = icon_candidate::<false>(frame, templates, x(i), y, 52. * scale)?;
        if score < ICON_SCORE {
            retry[i] = Some(icon);
            return None;
        }
        Some(icon)
    });
    // A duplicated or solitary match is insufficient evidence for an action bar.
    let mut unique =
        measured.map(|id| id.filter(|&v| measured.iter().filter(|&&k| k == Some(v)).count() == 1));
    if unique.iter().flatten().count() < 3 {
        return Bar::default();
    }
    // Fine outlines in a greyed-out icon can alias a point sample. On an
    // already confirmed bar, accept only the same unique winner from a 3x3
    // area sample with the full confidence and runner-up thresholds.
    if (frame.width, frame.height) == (2560, 1440) {
        for (i, candidate) in retry.iter().enumerate() {
            let Some(icon) = *candidate else { continue };
            if measured.contains(candidate) || retry.iter().filter(|k| *k == candidate).count() != 1
            {
                continue;
            }
            if icon_candidate::<true>(frame, templates, x(i), y, 52. * scale)
                .is_some_and(|(id, score)| id == icon && score >= ICON_SCORE)
            {
                unique[i] = Some(icon);
            }
        }
    }
    Bar(unique)
}

// Native 1440p, normal zoom. These are the complete 13-row text masks
// from the small rank badge (not the tooltip and not the available counter).
// Unknown fonts, scales and numerators do not become zero.
const BADGES: [(u32, [u64; 13]); 9] = [
    (
        0,
        [
            0xfe0c303e, 0x7e0e3077, 0x20e3063, 0x2081043, 0x3a081843, 0x7e081843, 0xe6081c43,
            0xc0080c43, 0xc0080c43, 0xc0080643, 0xc3080663, 0xfe08067f, 0x7e08033e,
        ],
    ),
    (
        1,
        [
            0x7f0c180c, 0x3f0f180e, 0x30f180f, 0x30c080d, 0x1f0c0c0c, 0x3f0c0c0c, 0x630c0e0c,
            0x600c060c, 0x600c060c, 0x600c030c, 0x618c030c, 0x7f0c030c, 0x3e0c010c,
        ],
    ),
    (
        10,
        [
            0x7e0c313f0e,
            0x20e30630f,
            0x20b38630f,
            0x20918630d,
            0x3e0818630c,
            0x7e080c630c,
            0xe6080c630c,
            0xc0080c630c,
            0xc00804630c,
            0xc20806630c,
            0xe30806630c,
            0x7e08077f0c,
            0x3e08033e0c,
        ],
    ),
    (
        15,
        [
            0x7e0c307f4c,
            0x20e30030e,
            0x20a30030d,
            0x20818030c,
            0x3a08181b0c,
            0x7e08187f0c,
            0xc2080c620c,
            0xc0080c400c,
            0xc00804400c,
            0xc00806400c,
            0xc20806630c,
            0x7e08063e0c,
            0x3c00031c00,
        ],
    ),
    (
        19,
        [
            0x7e0c313f0e,
            0x20e30630f,
            0x20b38610d,
            0x20818610c,
            0x3e0818630c,
            0x66080c7f0c,
            0x40080c3e0c,
            0x40080c300c,
            0xc00806300c,
            0x400806180c,
            0x4208061c0c,
            0x7e08030c0c,
            0x1800030000,
        ],
    ),
    (
        6,
        [
            0x7e083018, 0x7e0e3018, 0x20f300c, 0x20b180e, 0x1a081806, 0x7e081802, 0xe6080c3f,
            0xc2080c63, 0xc0080c43, 0xc00806c3, 0xc3080643, 0xe6080663, 0x7e08033e,
        ],
    ),
    (
        23,
        [
            0xfc186c7c3e,
            0xfc1c60e677,
            0x41e70c263,
            0x41230c060,
            0x741030c060,
            0xfc10187860,
            0xcc10187830,
            0x801018c018,
            0x801018c018,
            0x80100cc00c,
            0xc6100cc306,
            0xfc100efe7f,
            0x7c10067e7f,
        ],
    ),
    (
        37,
        [
            0xf920d8fe3c,
            0xf830c0fe7e,
            0x83c6086c3,
            0x8246086c2,
            0x82060c0c0,
            0xf82060c060,
            0x982030c078,
            0x20306060,
            0x203860c0,
            0x201820c0,
            0x201830c3,
            0x8c200c30c3,
            0xf8200c307e,
        ],
    ),
    (
        41,
        [
            0xfc106f3030,
            0x418603830,
            0x414603c18,
            0x410203408,
            0x241030306c,
            0xfc1030306c,
            0x8c10383066,
            0x8010183066,
            0x8010183063,
            0x80101c30ff,
            0x84100c30ff,
            0xcc100c3060,
            0x7810043060,
        ],
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Badge {
    displayed: u32,
    bonus: bool,
}

fn badge(frame: &RimFrame<'_>, rim: IconRim) -> Option<Badge> {
    let (x, y) = (rim.x.round() as i32, rim.y.round() as i32);
    if rim.shape != RimShape::Square
        || frame.height != 1440
        || !(24.0..=38.0).contains(&rim.rx)
        || x < 44
        || y < 44
        || x + 44 >= frame.width as i32
        || y + 52 >= frame.height as i32
    {
        return None;
    }
    let pixel = |x: i32, y: i32| {
        let i = 4 * (y as usize * frame.width + x as usize);
        let p = &frame.pixels[i..];
        (p[2], p[1], p[0])
    };
    let mut rows = [0u64; 23];
    let mut blue = [0u64; 23];
    for (i, row) in rows.iter_mut().enumerate() {
        for col in 0..64 {
            let (r, g, b) = pixel(x - 26 + col, y + 27 + i as i32);
            let boosted = b.saturating_sub(r) > 45 && b > 100;
            if (g >= 76 && r.abs_diff(g) < 32 && b.abs_diff(g) < 40) || boosted {
                *row |= 1 << col;
            }
            if boosted {
                blue[i] |= 1 << col;
            }
        }
    }
    let mut result = None;
    let has_blue = blue.iter().map(|row| row.count_ones()).sum::<u32>() >= 20;
    for (rank, expected) in &BADGES {
        // A dormant skill granted entirely by items can have a thinner
        // inner trim. Only the observed blue 6/15 is verified at this size.
        let boosted = *rank == 6 || *rank > 15;
        if (rim.rx < 25. && *rank != 6) || (boosted && !has_blue) {
            continue;
        }
        let width = if *rank >= 10 { 40 } else { 32 };
        let numerator = if *rank >= 10 { 0xffff } else { 0xff };
        let mask = (1u64 << width) - 1;
        let max_numerator = match rank {
            0 => 13,
            1 => 7,
            6 => 5,
            16.. => 8,
            _ => 22,
        };
        for dx in 51 - width..=61 - width {
            for top in 0..=10 {
                let mut wrong = 0;
                let mut wrong_n = 0;
                let mut prefix = 0;
                let mut boost = 0;
                for (i, template) in expected.iter().enumerate() {
                    let line = rows[top + i];
                    let diff = ((line >> dx) & mask) ^ template;
                    wrong += diff.count_ones();
                    wrong_n += (diff & numerator).count_ones();
                    prefix += u32::from((line >> (dx - 9)) & 0x1ff != 0);
                    boost += ((blue[top + i] >> dx) & numerator).count_ones();
                    if wrong > 47 || wrong_n > max_numerator || prefix > 8 {
                        break;
                    }
                }
                if wrong > 47 || wrong_n > max_numerator || prefix > 8 {
                    continue;
                }
                // Guard against reading only the last digit of a partially
                // covered 10/15 or boosted 41/15 on an active, red-bordered
                // skill. A blue 1/15 on a dormant skill remains valid.
                if (*rank == 0 || (*rank == 1 && boost > 8))
                    && (-33..=33).any(|d| {
                        let (r, g, b) = pixel(x + d, y - 28);
                        r > 100 && r > g.saturating_add(55) && r > b.saturating_add(50)
                    })
                {
                    continue;
                }
                // Each observed boosted badge needs blue numerator digits,
                // a slash and both denominator digits. A missing thin "1"
                // can pass a whole-badge error budget.
                if boosted
                    && (0..width / 8).any(|glyph| {
                        let mask = 0xff << (8 * glyph);
                        let source = if mask & numerator != 0 { &blue } else { &rows };
                        let mut ink = 0;
                        let mut matched = 0;
                        for (i, template) in expected.iter().enumerate() {
                            let want = template & mask;
                            ink += want.count_ones();
                            matched += (want & (source[top + i] >> dx)).count_ones();
                        }
                        matched * 4 < ink * 3
                    })
                {
                    continue;
                }
                let next = Badge {
                    displayed: *rank,
                    bonus: boost > 8,
                };
                if result.is_some_and(|previous| previous != next) {
                    return None;
                }
                result = Some(next);
            }
        }
    }
    result
}

// A lit rim is evidence for this exact branch only. It does not prove
// how many points have been invested in the attached active skill.
fn lit_branch(frame: &RimFrame<'_>, rim: IconRim) -> bool {
    if rim.shape == RimShape::Square || rim.rx < 10. || rim.ry < 10. {
        return false;
    }
    let (x, y) = (rim.x.round() as i32, rim.y.round() as i32);
    let r = rim.rx.max(rim.ry).ceil() as i32 + 4;
    if x < r || y < r || x + r >= frame.width as i32 || y + r >= frame.height as i32 {
        return false;
    }
    let mut sectors = [0; 4];
    for v in -r..=r {
        for u in -r..=r {
            let (sx, sy) = (u.abs() as f32 / rim.rx, v.abs() as f32 / rim.ry);
            let at = if rim.shape == RimShape::Circle {
                sx * sx + sy * sy
            } else {
                sx + sy
            };
            if !(0.75..=1.25).contains(&at) {
                continue;
            }
            let i = 4 * ((y + v) as usize * frame.width + (x + u) as usize);
            let p = &frame.pixels[i..];
            if p[2] >= 90 && p[2] > p[1].saturating_add(58) && p[2] > p[0].saturating_add(50) {
                sectors[usize::from(u > 0) + 2 * usize::from(v > 0)] += 1;
            }
        }
    }
    sectors.iter().all(|&n| n >= 4)
}

pub(crate) struct SkillFeedback<'a> {
    plan: &'a Plan,
    bar: Bar,
    focus: Option<String>,
}

impl<'a> SkillFeedback<'a> {
    pub(crate) fn read(
        build: &'a BuildData,
        index: usize,
        class: Option<&str>,
        frame: &RimFrame<'_>,
        view: ViewKind,
    ) -> Option<Self> {
        if class != Some(build.class_name.as_str()) {
            return None;
        }
        let plan = build.variants.get(index)?.skill_plan.as_deref()?;
        let bar = if plan.slots.iter().any(Option::is_some) {
            observe_bar(frame, &plan.class, view)
        } else {
            Bar::default()
        };
        Some(Self {
            plan,
            bar,
            focus: None,
        })
    }

    pub(crate) fn summary(&self) -> Option<String> {
        self.focus.clone().or_else(|| self.bar.summary(self.plan))
    }

    /// Only called after the regular fit failed on a visible node. A
    /// one-pixel shift of the search origin can restore a dim inner trim.
    /// Require the actual icon, not just a nearby square, before retrying.
    pub(crate) fn recover_square(
        &self,
        frame: &RimFrame<'_>,
        node: &SkillNode,
        x: f32,
        y: f32,
        scale: f32,
    ) -> Option<(IconRim, f32)> {
        if node.kind != "skill" || frame.height != 1440 || !(0.85..=0.92).contains(&scale) {
            return None;
        }
        let target = self.plan.reward(node)?;
        if self.bar.binding(target.icon) != Binding::Absent
            || !self
                .plan
                .slots
                .iter()
                .flatten()
                .any(|s| s.icon == target.icon)
            || !supported(&self.plan.class, target.icon)
            || icon_at(frame, templates(&self.plan.class)?, x, y, 50. * scale) != Some(target.icon)
        {
            return None;
        }
        [-1., 1.].into_iter().find_map(|dx| {
            let (rim, score) = frame.locate_skill(RimShape::Square, x + dx, y, scale)?;
            let trim = RimShape::Square.nominal_rim(x, y, 0.84 * scale);
            ((rim.x - x).abs().max((rim.y - y).abs()) <= 3.
                && (rim.rx - trim.rx).abs().max((rim.ry - trim.ry).abs()) <= 2.)
                .then_some((rim, score))
        })
    }

    pub(crate) fn inspect(
        &mut self,
        frame: &RimFrame<'_>,
        node: &SkillNode,
        rim: IconRim,
        cursor: Option<(i32, i32)>,
    ) -> Option<String> {
        let source = self.plan.reward(node)?;
        let hover = cursor.is_some_and(|(x, y)| {
            let dx = (x as f32 - rim.x).abs() / rim.rx;
            let dy = (y as f32 - rim.y).abs() / rim.ry;
            match rim.shape {
                RimShape::Square => dx.max(dy) <= 1.,
                RimShape::Diamond => dx + dy <= 1.,
                RimShape::Circle => dx * dx + dy * dy <= 1.,
            }
        });
        if source.branch {
            if hover {
                let state = if lit_branch(frame, rim) {
                    "已点亮"
                } else {
                    "状态待确认"
                };
                self.focus = Some(format!(
                    "{} · 攻略分支 {} · {state}",
                    node.name, source.name
                ));
            }
            return None;
        }
        let rank = (node.max_ranks == 15).then(|| badge(frame, rim)).flatten();
        if hover {
            let binding = if supported(&self.plan.class, source.icon) {
                self.bar.binding(source.icon)
            } else {
                Binding::Unknown
            };
            let slot = match binding {
                Binding::Equipped(i) => format!("已装第 {i} 栏"),
                Binding::Absent => "未装入技能栏".to_owned(),
                Binding::Unknown => "栏位待确认".to_owned(),
            };
            self.focus = Some(format!("{} · 目标 {} · {slot}", node.name, node.points));
        }
        rank.map(|level| {
            let qualifier = if level.bonus { "含加成" } else { "" };
            format!(
                "{} 目标{} · 现{}{qualifier}",
                node.name, node.points, level.displayed
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn synthetic() -> Value {
        json!({
            "bd":"test","class":"Barbarian","title":"test","source":{"version":1,"catalogs":{},"revision":"r","issues":[]},
            "classCatalog":{"char":"Barbarian","skills":[
                {"char":"Barbarian","key":"a","name":"甲","id":10,"icon":11,"node":2,
                 "mods":[{"id":20,"name":"变化","engName":"Other","icon":12,"node":3}]}
            ]},
            "variants":[{"name":"第一套","totalPoints":5,"source":{"number":1,"skill":{"10":4,"10_20":1},
                "equipSkills":[{"key":"a","icon":12,"mods":["Other"],"rank":2},{},{},{},{},{}]},
                "nodes":[
                    {"id":2,"name":"甲","kind":"skill","points":4,"maxRanks":15,"x":1,"y":2},
                    {"id":3,"name":"甲","kind":"major","points":1,"maxRanks":3,"x":3,"y":2}]}]
        })
    }

    #[test]
    fn never_infer_investment_from_an_action_slot_or_a_branch_from_its_parent() {
        let mut raw = synthetic();
        let b: BuildData = serde_json::from_value(raw.clone()).unwrap();
        let plan = Plan::read(&b, 0).unwrap();
        assert_eq!(plan.slots[0].as_ref().unwrap().icon, 11);
        assert_eq!(plan.reward(&b.variants[0].nodes[0]).unwrap().points, 4);
        assert_eq!(plan.reward(&b.variants[0].nodes[1]).unwrap().name, "变化");
        raw["variants"][0]["source"]["equipSkills"][0]["mods"] = json!([]);
        raw["variants"][0]["source"]["skill"]["10_20"] = json!(0);
        let b: BuildData = serde_json::from_value(raw.clone()).unwrap();
        let plan = Plan::read(&b, 0).unwrap();
        assert!(plan.slots[0].is_none());
        assert!(plan.reward(&b.variants[0].nodes[1]).is_none());
        assert!(plan.reward(&b.variants[0].nodes[0]).is_some());
        raw["variants"][0]["source"]["number"] = json!(2);
        let b: BuildData = serde_json::from_value(raw).unwrap();
        assert!(Plan::read(&b, 0).is_none());
    }

    #[test]
    fn feedback_borrows_the_prepared_snapshot_and_only_rereads_live_state() {
        let mut b = serde_json::from_value::<BuildData>(synthetic())
            .unwrap()
            .with_skill_plans();
        let f = RimFrame {
            pixels: &[],
            width: 0,
            height: 0,
        };
        let read = |b: &BuildData| {
            let feedback =
                SkillFeedback::read(b, 0, Some("Barbarian"), &f, ViewKind::Fullscreen).unwrap();
            assert!(std::ptr::eq(
                feedback.plan,
                b.variants[0].skill_plan.as_deref().unwrap()
            ));
            assert_eq!(feedback.summary(), None);
        };
        read(&b);
        read(&b);
        assert!(SkillFeedback::read(&b, 1, Some("Barbarian"), &f, ViewKind::Fullscreen).is_none());
        assert!(SkillFeedback::read(&b, 0, None, &f, ViewKind::Fullscreen).is_none());
        b.variants[0].source = None;
        let b = b.with_skill_plans();
        assert!(SkillFeedback::read(&b, 0, Some("Barbarian"), &f, ViewKind::Fullscreen).is_none());
    }

    #[test]
    fn score_order_and_floats_are_identical_for_all_catalog_sizes() {
        let pixels = std::array::from_fn(|i| (i * 173 % 241) as f32);
        let mean = pixels.iter().sum::<f32>() / 256.;
        for class in [
            "Barbarian",
            "Druid",
            "Necromancer",
            "Sorcerer",
            "Rogue",
            "Paladin",
            "Warlock",
            "Spiritborn",
        ] {
            let rows = templates(class).unwrap();
            let mut seen = 0;
            score_templates(rows, &pixels, mean, |item, dot| {
                let row = &rows[seen];
                let expected: f32 = row
                    .pixels
                    .iter()
                    .zip(&pixels)
                    .map(|(t, p)| t * (p - mean))
                    .sum();
                assert_eq!(item.icon, row.icon);
                assert_eq!(dot.to_bits(), expected.to_bits());
                seen += 1;
            });
            assert_eq!(seen, rows.len());
        }
    }

    #[test]
    fn only_a_complete_bar_proves_absence() {
        let mut bar = Bar([Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)]);
        assert_eq!(bar.binding(4), Binding::Equipped(4));
        assert_eq!(bar.binding(10), Binding::Absent);
        bar.0[4] = None;
        assert_eq!(bar.binding(10), Binding::Unknown);
        assert_eq!(bar.binding(4), Binding::Equipped(4));
        bar.0[4] = Some(4);
        assert_eq!(bar.binding(4), Binding::Unknown);
    }

    // The normal desktop export and the standalone replay generator use
    // different zero-based keys. Reject missing or conflicting selections.
    fn selected_index(session: &Value) -> usize {
        let index = match (session.get("variant"), session.get("selected")) {
            (Some(i), None) | (None, Some(i)) => i,
            (Some(i), Some(j)) if i == j => i,
            _ => panic!("missing or conflicting skill variant index"),
        };
        usize::try_from(index.as_u64().expect("skill variant index")).unwrap()
    }

    #[test]
    #[ignore = "requires D4_SKILL_EXPORT with 55 offline sessions"]
    fn all_exported_primary_and_branch_keys() {
        let mut count = [0usize; 5];
        for file in std::fs::read_dir(std::env::var("D4_SKILL_EXPORT").unwrap()).unwrap() {
            let file = file.unwrap().path();
            if file.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let value: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
            let b = serde_json::from_value::<BuildData>(value["build"].clone())
                .unwrap()
                .with_skill_plans();
            let idx = selected_index(&value);
            let plan = b.variants[idx].skill_plan.as_deref().unwrap();
            count[0] += 1;
            for node in &b.variants[idx].nodes {
                let reward = plan
                    .reward(node)
                    .unwrap_or_else(|| panic!("{file:?} {:?}", node));
                count[if reward.branch { 2 } else { 1 }] += 1;
            }
            for goal in plan.slots.iter().flatten() {
                count[3] += 1;
                if templates(&plan.class)
                    .unwrap()
                    .iter()
                    .any(|t| t.icon == goal.icon)
                {
                    count[4] += 1;
                }
            }
        }
        println!("skill identities {count:?}");
        assert_eq!(count, [55, 419, 1225, 320, 312]);
    }

    fn read_image(name: &str) -> image::RgbaImage {
        let folder = if matches!(
            name,
            "eternal-tree-start"
                | "eternal-tree-pan"
                | "eternal-warlock-tree"
                | "warlock-claws"
                | "warlock-fortyone"
                | "warlock-sixth"
        ) {
            std::path::PathBuf::from("../../test/fixtures/class")
        } else {
            std::path::PathBuf::from(std::env::var("D4_SKILL_FRAMES").unwrap())
        };
        let path = folder.join(format!("{name}.png"));
        let mut img = image::open(path).unwrap().into_rgba8();
        for p in img.pixels_mut() {
            p.0.swap(0, 2);
        }
        img
    }

    fn frame(img: &image::RgbaImage) -> RimFrame<'_> {
        RimFrame {
            pixels: img.as_raw(),
            width: img.width() as usize,
            height: img.height() as usize,
        }
    }

    #[test]
    #[ignore = "requires D4_SKILL_FRAMES and D4_SKILL_EXPORT"]
    fn live_action_slots_and_visible_rank_badges() {
        let path =
            std::path::PathBuf::from(std::env::var("D4_SKILL_EXPORT").unwrap()).join("25BM-5.json");
        let data: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let b = serde_json::from_value::<BuildData>(data["build"].clone())
            .unwrap()
            .with_skill_plans();
        for name in [
            "tree-side",
            "tree-rally",
            "tree-defense",
            "assign",
            "assign-kick",
        ] {
            let img = read_image(name);
            let f = frame(&img);
            let result =
                SkillFeedback::read(&b, 4, Some("Barbarian"), &f, ViewKind::Panel).unwrap();
            println!("{name} {:?} {:?}", result.bar, result.summary());
            assert_eq!(
                result.bar.0,
                [3371846932, 342940147, 122135420, 185366533, 3162284554, 3374508764].map(Some)
            );
            assert_eq!(
                result.summary().unwrap(),
                "技能栏 4/6 同位 · 战吼 3→2 · 挑战怒吼 2→3"
            );
            assert_eq!(result.bar.binding(2306423942), Binding::Absent);
            assert!(SkillFeedback::read(&b, 4, Some("Rogue"), &f, ViewKind::Panel).is_none());
            if name.starts_with("tree-") {
                let rim = RimShape::Square.nominal_rim(2342., 626., 0.89);
                println!("rally {name} {:?}", badge(&f, rim));
                assert_eq!(
                    badge(&f, rim),
                    Some(Badge {
                        displayed: 15,
                        bonus: false
                    })
                );
                assert_eq!(
                    badge(&f, RimShape::Square.nominal_rim(2342., 815., 0.89)),
                    None
                );
            }
        }
        let mut img = read_image("tree-side");
        for y in 1300..1380 {
            for x in 1366..1446 {
                img.put_pixel(x, y, image::Rgba([0; 4]));
            }
        }
        let bar = observe_bar(&frame(&img), "Barbarian", ViewKind::Panel);
        assert_eq!(bar.binding(3162284554), Binding::Unknown);
        assert_eq!(bar.binding(3374508764), Binding::Equipped(6));
        let img = read_image("tree-unlearned");
        let f = frame(&img);
        assert_eq!(
            observe_bar(&f, "Barbarian", ViewKind::Fullscreen),
            Bar::default()
        );
        for (x, y, level, bonus) in [
            (1299., 520., 0, false),
            (1299., 917., 10, false),
            (1526., 625., 15, false),
            (976., 1173., 1, true),
        ] {
            let actual = badge(&f, RimShape::Square.nominal_rim(x, y, 0.89));
            println!("expected {x} {y} {level} {bonus}, actual {actual:?}");
            assert_eq!(
                actual,
                Some(Badge {
                    displayed: level,
                    bonus
                })
            );
        }
    }

    #[test]
    #[ignore = "requires D4_SKILL_FRAMES and D4_SKILL_EXPORT"]
    fn follow_visible_rims_and_revoke_ambiguous_badges() {
        let path =
            std::path::PathBuf::from(std::env::var("D4_SKILL_EXPORT").unwrap()).join("25BM-5.json");
        let data: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let b = serde_json::from_value::<BuildData>(data["build"].clone())
            .unwrap()
            .with_skill_plans();
        let img = read_image("tree-side");
        let f = frame(&img);
        let mut progress =
            SkillFeedback::read(&b, 4, Some("Barbarian"), &f, ViewKind::Panel).unwrap();
        let changed = SkillFeedback::read(&b, 0, Some("Barbarian"), &f, ViewKind::Panel).unwrap();
        assert!(changed.summary().unwrap().contains("钢铁之肤 未装"));
        assert_eq!(progress.bar.binding(3502666833), Binding::Absent);
        for (id, x, y, why) in [
            (484, 2342, 626, "现15"),
            (482, 2114, 918, "现10"),
            (734, 2446, 493, "持续时间加成"),
            (737, 2484, 683, "强效"),
        ] {
            let n = b.variants[4].nodes.iter().find(|n| n.id == id).unwrap();
            let shape = RimShape::for_node(n);
            let (rim, quality) = f
                .locate_skill(shape, x as f32, y as f32, 0.89)
                .expect("verified rim");
            let label = progress.inspect(&f, n, rim, Some((x, y)));
            let hint = progress.summary().unwrap();
            println!("node={id} rim={rim:?} quality={quality} label={label:?} hint={hint}");
            if shape == RimShape::Square {
                assert!(label.unwrap().contains(why));
            } else {
                assert!(hint.contains(why) && hint.contains("已点亮"));
            }
        }
        assert!(!lit_branch(
            &f,
            RimShape::Circle.nominal_rim(2436., 683., 0.89)
        ));
        let img = read_image("tree-unlearned");
        let normal = RimShape::Square.nominal_rim(1299., 917., 0.89);
        for (x1, x2) in [(1287, 1297), (1287, 1306), (1305, 1329)] {
            let mut covered = img.clone();
            for y in 948..965 {
                for x in x1..x2 {
                    covered.put_pixel(x, y, image::Rgba([0; 4]));
                }
            }
            assert_eq!(badge(&frame(&covered), normal), None, "partial: {x1}..{x2}");
        }
        assert_eq!(
            badge(&frame(&img), RimShape::Square.nominal_rim(1299., 917., 1.5)),
            None
        );
        let img = read_image("tree-full");
        let f = frame(&img);
        assert_eq!(
            observe_bar(&f, "Barbarian", ViewKind::Fullscreen),
            Bar::default()
        );
        for (x, y, level) in [(1299., 917., 10), (1526., 625., 15)] {
            let (rim, _) = f.locate_skill(RimShape::Square, x, y, 0.89).unwrap();
            assert_eq!(
                badge(&f, rim),
                Some(Badge {
                    displayed: level,
                    bonus: false
                })
            );
        }
    }

    #[test]
    #[ignore = "requires D4_SKILL_EXPORT and D4_SKILL_HUBS"]
    fn warlock_active_and_dormant_targets() {
        let img = read_image("eternal-warlock-tree");
        let f = frame(&img);
        let path =
            std::path::PathBuf::from(std::env::var("D4_SKILL_EXPORT").unwrap()).join("25xA-1.json");
        let data: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let b = serde_json::from_value::<BuildData>(data["build"].clone())
            .unwrap()
            .with_skill_plans();
        let cache = std::path::PathBuf::from(std::env::var("D4_SKILL_HUBS").unwrap());
        let mut matcher = crate::matcher::SkillTreeMatcher::for_build(
            std::path::Path::new("../../data/assets"),
            &cache,
            &b,
        )
        .unwrap();
        matcher.set_skill_view(Some(ViewKind::Panel), true);
        let pose = matcher.acquire_bgra(f.pixels, f.width, f.height, (800., 800.));
        println!("Warlock pose {pose:?}");
        assert!(pose.locked);
        for level in [37, 6] {
            let (variant, name, label) = if level == 37 {
                (4, "恶鬼轰击", "恶鬼轰击 目标4 · 现37含加成")
            } else {
                (0, "魔指利爪", "魔指利爪 目标15 · 现6含加成")
            };
            let mut feedback =
                SkillFeedback::read(&b, variant, Some("Warlock"), &f, ViewKind::Panel).unwrap();
            let node = b.variants[variant]
                .nodes
                .iter()
                .find(|n| n.name == name && n.kind == "skill")
                .unwrap();
            let (sx, sy) = pose.canvas_to_screen(node.x, node.y);
            let (observed, _) = f
                .locate_skill(RimShape::for_node(node), sx, sy, pose.scale)
                .unwrap();
            println!("Warlock {name} {sx} {sy} {observed:?}");
            assert_eq!(
                feedback.inspect(&f, node, observed, None).as_deref(),
                Some(label)
            );
        }
    }

    #[test]
    fn warlock_bar_recovers_fine_lines_but_keeps_unknown_slots() {
        let img = read_image("eternal-warlock-tree");
        let f = frame(&img);
        let icons = templates("Warlock").unwrap();
        let x = 1280. + 2.5 * 67.35 * 1.25;
        assert_eq!(icon_at(&f, icons, x, 1340.625, 65.), None);
        let observe = |img: &image::RgbaImage| observe_bar(&frame(img), "Warlock", ViewKind::Panel);
        let bar = observe(&img);
        assert_eq!(
            bar.0,
            [
                Some(333689995),
                None,
                Some(3723320970),
                Some(2615849514),
                Some(3666030594),
                Some(19873807)
            ]
        );
        assert_eq!(bar.binding(4019329760), Binding::Unknown);
        assert_eq!(
            observe(&read_image("warlock-sixth")).binding(19873807),
            Binding::Unknown
        );
        let mut masked = img.clone();
        for y in 1306..1376 {
            for x in 1198..1360 {
                masked.put_pixel(x, y, image::Rgba([0; 4]));
            }
        }
        // Two strict matches cannot enlist a retry to make a third.
        assert_eq!(observe(&masked), Bar::default());
        let mut duplicate = img.clone();
        for y in 1306..1376 {
            for x in 1119..1189 {
                duplicate.put_pixel(x, y, *img.get_pixel(x + 337, y));
            }
        }
        let bar = observe(&duplicate);
        assert_eq!(bar.binding(19873807), Binding::Unknown);
        assert_eq!(bar.binding(333689995), Binding::Equipped(1));
    }

    #[test]
    fn warlock_real_badges_and_occluded_digits() {
        let img = read_image("eternal-warlock-tree");
        let f = frame(&img);
        let mut masked = img.clone();
        for (x, y, level, left, top) in [
            (1906., 625., 37, 1896, 657),
            (2304., 757., 41, 2294, 790),
            (1906., 757., 23, 1897, 790),
            (2304., 625., 6, 2303, 658),
        ] {
            let (rim, _) = f.locate_skill(RimShape::Square, x, y, 0.89).unwrap();
            let expected = Some(Badge {
                displayed: level,
                bonus: true,
            });
            assert_eq!(badge(&f, rim), expected, "{level} {rim:?}");
            let digits = if level < 10 { 1 } else { 2 };
            for glyph in 0..digits + 3 {
                let start = left + glyph * 8;
                for yy in top..top + 14 {
                    for xx in start..start + 8 {
                        masked.put_pixel(xx, yy, image::Rgba([0; 4]));
                    }
                }
                assert_eq!(badge(&frame(&masked), rim), None, "{level} glyph {glyph}");
                masked.clone_from(&img);
            }
            for yy in top..top + 14 {
                for xx in left..left + 8 * digits {
                    let p = masked.get_pixel_mut(xx, yy);
                    if p[0].saturating_sub(p[2]) > 45 && p[0] > 100 {
                        p[1] = p[0];
                        p[2] = p[0];
                    }
                }
            }
            assert_eq!(badge(&frame(&masked), rim), None, "{level} white");
            masked.clone_from(&img);
        }
        // Hovering claws covers only the denominator of the 37/15 badge.
        let claws = read_image("warlock-claws");
        let forty_one = read_image("warlock-fortyone");
        let six = read_image("warlock-sixth");
        for (image, x, y, displayed) in [
            (&claws, 1906., 625., None),
            (&claws, 2304., 625., Some(6)),
            (&forty_one, 2304., 757., Some(41)),
            (&six, 1906., 625., None),
        ] {
            let actual = badge(&frame(image), RimShape::Square.nominal_rim(x, y, 0.89));
            assert_eq!(
                actual,
                displayed.map(|displayed| Badge {
                    displayed,
                    bonus: true
                })
            );
        }
        // Losing the tens digit on a hovered 41/15 must not turn it into 1/15.
        let mut partial = forty_one.clone();
        for yy in 789..805 {
            for xx in 2294..2302 {
                partial.put_pixel(xx, yy, image::Rgba([0; 4]));
            }
        }
        let rim = RimShape::Square.nominal_rim(2304., 757., 0.89);
        assert_eq!(badge(&frame(&partial), rim), None);
    }

    #[test]
    #[ignore = "requires D4_SKILL_EXPORT and D4_SKILL_HUBS"]
    fn eternal_displayed_rank_is_not_an_investment() {
        use crate::matcher::SkillTreeMatcher;
        let folder = |key| std::path::PathBuf::from(std::env::var(key).unwrap());
        let data: Value = serde_json::from_slice(
            &std::fs::read(folder("D4_SKILL_EXPORT").join("25BM-5.json")).unwrap(),
        )
        .unwrap();
        let b = serde_json::from_value::<BuildData>(data["build"].clone())
            .unwrap()
            .with_skill_plans();
        let mut matcher = SkillTreeMatcher::for_build(
            std::path::Path::new("../../data/assets"),
            &folder("D4_SKILL_HUBS"),
            &b,
        )
        .unwrap();
        for name in ["eternal-tree-start", "eternal-tree-pan"] {
            let img = read_image(name);
            let f = frame(&img);
            matcher.set_skill_view(Some(ViewKind::Panel), true);
            let m = matcher.acquire_bgra(f.pixels, f.width, f.height, (800., 800.));
            println!("{name}: {m:?}");
            assert!(m.locked);
            let mut feedback = SkillFeedback::read(&b, 4, Some("Barbarian"), &f, m.view).unwrap();
            println!("bar {:?} {:?}", feedback.bar, feedback.summary());
            assert_eq!(
                feedback.summary().unwrap(),
                "技能栏 5/6 同位 · 突刺打击 未装·目标5"
            );
            let n = b.variants[4].nodes.iter().find(|n| n.id == 396).unwrap();
            let (x, y) = m.canvas_to_screen(n.x, n.y);
            let (rim, _) = f
                .locate_skill(RimShape::for_node(n), x, y, m.scale)
                .unwrap();
            let cursor = Some((x.round() as i32, y.round() as i32));
            let label = feedback.inspect(&f, n, rim, cursor);
            println!("rank at {rim:?}: {label:?} {:?}", feedback.summary());
            assert_eq!(label.as_deref(), Some("旋风斩 目标15 · 现19含加成"));
            assert_eq!(
                feedback.summary().unwrap(),
                "旋风斩 · 目标 15 · 已装第 6 栏"
            );
            // A missing digit (including the narrow denominator "1")
            // or a plain white numerator must invalidate the reading.
            let (left, top) = if name == "eternal-tree-pan" {
                (2109, 1004)
            } else {
                (2030, 1263)
            };
            let mut masked = img.clone();
            for glyph in 0..5 {
                for y in top..top + 14 {
                    for x in left + 8 * glyph..left + 8 * (glyph + 1) {
                        masked.put_pixel(x, y, image::Rgba([0; 4]));
                    }
                }
                assert_eq!(badge(&frame(&masked), rim), None, "{name} glyph {glyph}");
                masked.clone_from(&img);
            }
            for y in top..top + 14 {
                for x in left..left + 16 {
                    let p = masked.get_pixel_mut(x, y);
                    if p[0].saturating_sub(p[2]) > 45 && p[0] > 100 {
                        p[1] = p[0];
                        p[2] = p[0];
                    }
                }
            }
            assert_eq!(badge(&frame(&masked), rim), None);
            if name == "eternal-tree-pan" {
                let lunge = b.variants[4].nodes.iter().find(|n| n.id == 487).unwrap();
                let (x, y) = m.canvas_to_screen(lunge.x, lunge.y);
                assert!(f.locate_skill(RimShape::Square, x, y, m.scale).is_none());
                let (rim, score) = feedback.recover_square(&f, lunge, x, y, m.scale).unwrap();
                println!(
                    "lunge ({x:.2}, {y:.2}) -> ({:.2}, {:.2}) {score:.1}",
                    rim.x, rim.y
                );
                assert!((rim.x - 2024.).abs() < 1. && (rim.y - 461.).abs() < 1.);
                assert_eq!(feedback.inspect(&f, lunge, rim, Some((2024, 461))), None);
                assert_eq!(
                    feedback.summary().unwrap(),
                    "突刺打击 · 目标 1 · 未装入技能栏"
                );
                // Occluded icon, covered upper rail, and a different
                // unobscured square in the same tree must all stay blank.
                for (x1, y1, w, h) in [(2005, 442, 38, 38), (1990, 423, 68, 24)] {
                    let mut covered = img.clone();
                    for y in y1..y1 + h {
                        for x in x1..x1 + w {
                            covered.put_pixel(x, y, image::Rgba([0; 4]));
                        }
                    }
                    assert!(feedback
                        .recover_square(&frame(&covered), lunge, x, y, m.scale)
                        .is_none());
                }
                assert!(feedback
                    .recover_square(&f, lunge, 2118., 839., m.scale)
                    .is_none());
                feedback.bar.0[4] = None;
                assert!(feedback.recover_square(&f, lunge, x, y, m.scale).is_none());
            }
        }
    }

    #[test]
    #[ignore = "requires D4_SKILL_FRAMES, D4_SKILL_EXPORT, D4_SKILL_HUBS"]
    fn full_route_classifies_then_follows_the_trees_actual_node_centres() {
        use crate::{
            character_class::ClassFrame,
            matcher::SkillTreeMatcher,
            paragon::Frame,
            scene::{classify, Scene},
        };
        let folder = |key| std::path::PathBuf::from(std::env::var(key).unwrap());
        let data: Value = serde_json::from_slice(
            &std::fs::read(folder("D4_SKILL_EXPORT").join("25BM-5.json")).unwrap(),
        )
        .unwrap();
        let b = serde_json::from_value::<BuildData>(data["build"].clone())
            .unwrap()
            .with_skill_plans();
        let mut matcher = SkillTreeMatcher::for_build(
            std::path::Path::new("../../data/assets"),
            &folder("D4_SKILL_HUBS"),
            &b,
        )
        .unwrap();
        for (name, expected) in [
            ("pad-paragon-34", None),
            ("tree-side", Some(ViewKind::Panel)),
            ("tree-full", Some(ViewKind::Fullscreen)),
        ] {
            let img = read_image(name);
            let f = frame(&img);
            let scene = classify(
                &Frame {
                    pixels: f.pixels,
                    width: f.width,
                    height: f.height,
                },
                ClassFrame::new(f.pixels, f.width, f.height).unwrap(),
            );
            println!("scene {name} {scene:?}");
            let Some(view) = expected else {
                assert!(!matches!(scene, Scene::SkillTree(_)));
                continue;
            };
            assert_eq!(scene, Scene::SkillTree(view));
            matcher.set_skill_view(Some(view), true);
            let m = matcher.acquire_bgra(f.pixels, f.width, f.height, (800., 800.));
            println!("matched {name} {m:?}");
            assert!(m.locked);
            let mut progress = SkillFeedback::read(&b, 4, Some("Barbarian"), &f, m.view).unwrap();
            for (id, rank) in [(484, "现15"), (482, "现10")] {
                let n = b.variants[4].nodes.iter().find(|n| n.id == id).unwrap();
                let (x, y) = m.canvas_to_screen(n.x, n.y);
                let (rim, _) = f
                    .locate_skill(RimShape::for_node(n), x, y, m.scale)
                    .expect("visible skill");
                let label = progress.inspect(&f, n, rim, None).unwrap();
                println!("{name} {id} at {:.1},{:.1}: {label}", rim.x, rim.y);
                assert!(label.contains(rank));
            }
        }
    }

    // Keep the same real inputs and validation on both versions. Measure the
    // CPU work separately from image decoding, tree locking and drawing.
    #[test]
    #[ignore = "release timing with D4_SKILL_EXPORT and D4_SKILL_FRAMES"]
    fn feedback_cost() {
        use std::{hint::black_box, time::Instant};
        let mut files = std::fs::read_dir(std::env::var("D4_SKILL_EXPORT").unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect::<Vec<_>>();
        files.sort();
        let mut builds = Vec::new();
        let mut selected = None;
        let mut cold = Vec::new();
        let mut variants = 0;
        for file in files {
            let mut v: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
            let b: BuildData = serde_json::from_value(v["build"].take()).unwrap();
            let i = selected_index(&v);
            if file.ends_with("25BM-5.json") {
                selected = Some(builds.len());
            }
            variants += b.variants.len();
            let start = Instant::now();
            let b = black_box(b).with_class_hints().with_skill_plans();
            cold.push(start.elapsed().as_secs_f64() * 1e6);
            builds.push((b, i));
        }
        assert_eq!(builds.len(), 55);
        println!("sessions={} allVariants={variants}", builds.len());
        let (b, i) = &builds[selected.unwrap()];
        let a = read_image("tree-side");
        let f = frame(&a);
        let c = read_image("tree-full");
        let g = frame(&c);
        let sample = |b: &BuildData, i: usize, f: &RimFrame<'_>, v: ViewKind| {
            let r = SkillFeedback::read(
                black_box(b),
                black_box(i),
                Some(black_box(b.class_name.as_str())),
                black_box(f),
                black_box(v),
            )
            .unwrap();
            black_box(&r);
            r.summary()
        };
        assert_eq!(
            sample(b, *i, &f, ViewKind::Panel).unwrap(),
            "技能栏 4/6 同位 · 战吼 3→2 · 挑战怒吼 2→3"
        );
        assert_eq!(sample(b, *i, &g, ViewKind::Fullscreen), None);
        let mut full = Vec::new();
        let mut panel = Vec::new();
        let mut all = Vec::new();
        for _ in 0..64 {
            let now = Instant::now();
            for _ in 0..12 {
                black_box(sample(b, *i, &f, ViewKind::Panel));
            }
            panel.push(now.elapsed().as_secs_f64() * 1e6 / 12.);
            let now = Instant::now();
            for _ in 0..48 {
                black_box(sample(b, *i, &g, ViewKind::Fullscreen));
            }
            full.push(now.elapsed().as_secs_f64() * 1e6 / 48.);
            let now = Instant::now();
            for (build, item) in &builds {
                black_box(sample(build, *item, &g, ViewKind::Fullscreen));
            }
            all.push(now.elapsed().as_secs_f64() * 1e6 / builds.len() as f64);
        }
        for (label, mut data) in [
            ("prepare", cold),
            ("panel", panel),
            ("full", full),
            ("all", all),
        ] {
            data.sort_by(|a, b| a.total_cmp(b));
            let rank = |percent| data[(data.len() * percent + 99usize) / 100 - 1];
            println!("{label} us p50={:.3} p95={:.3}", rank(50), rank(95));
        }
    }
}
