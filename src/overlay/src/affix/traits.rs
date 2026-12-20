//! G3. Keep base attributes, requested modifiers and observed rolls separate.
//! A recipe group is a candidate, not proof of unlocks, costs or an applied temper.
use super::{affix_name, AffixView, BuildData, Line, RectI, ScanJob};
use crate::build_data::{equipment::item_type, BuildVariant};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Observed {
    base: Option<(&'static str, u32)>,
    quality: Option<u32>,
    pub(super) quality_bonus: Option<u32>,
    transmuted: bool,
    marks: Vec<String>,
    pub(super) uncertain_temper: bool,
    pub(super) indestructible: Option<RectI>,
}

// Reject decimal points, signs, damaged thousands groups, range endpoints,
// and labels from the game's gain/loss footer.
fn amount(raw: &str) -> Option<u32> {
    let mut parts = raw.split(',');
    let head = parts.next()?;
    if head.is_empty() || (raw.contains(',') && head.len() > 3) || !head.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    for part in parts {
        if part.len() != 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    raw.replace(',', "").parse::<u32>().ok()
}

// A quality line may contain the masterworking icon OCR'd as ×. The game
// displays the leading value and its parenthesized contribution separately.
fn quality(s: &str) -> Option<(u32, Option<u32>)> {
    let Some(open) = s.find(['[', '(', '（']) else {
        return Some((amount(s)?, None));
    };
    let (total, rest) = s.split_at(open);
    let bonus = rest
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .or_else(|| rest.strip_prefix('（')?.strip_suffix('）'))
        .or_else(|| rest.strip_prefix('[')?.strip_suffix(']'))?;
    let bonus = bonus.strip_prefix(['×', 'x', 'X']).unwrap_or(bonus);
    let bonus = amount(bonus.strip_prefix('+')?)?;
    let total = amount(total)?;
    (bonus <= total).then_some((total, Some(bonus)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Badge {
    Greater,
    Defense,
}

// WGC 1440p. Sample the actual gutter, never the title stars, the numeric
// range or the legendary bullet. The two star treatments share a contour
// but have different centers. Require the silhouette AND the color pattern.
fn badge(job: &ScanJob, left: i32, row: RectI) -> Option<Badge> {
    let crop = job.crop;
    let mid = row.y + row.h / 2;
    let rgb = |x: i32, y: i32| {
        let k = ((y - crop.y) * crop.w + x - crop.x) as usize * 4;
        let p = &job.pixels[k..];
        (p[2], p[1], p[0])
    };
    for y in mid - 2..=mid + 5 {
        for x in left + 7..=left + 14 {
            if x - 7 < crop.x
                || x + 7 >= crop.x + crop.w
                || y - 7 < crop.y
                || y + 7 >= crop.y + crop.h
                || rgb(x, y).0 < 175
                || rgb(x - 1, y - 1).0 < 180
                || rgb(x + 1, y + 1).0 < 180
            {
                continue;
            }
            let (mut lit, mut red, mut silver) = (0u64, 0u64, 0u64);
            for j in 0..8 {
                for i in 0..8 {
                    let (r, g, b) = rgb(x - 7 + 2 * i, y - 7 + 2 * j);
                    let bit = 1u64 << (8 * j + i);
                    if r.max(g).max(b) >= 116 {
                        lit |= bit;
                    }
                    if r >= 110 && r.saturating_sub(g.max(b)) >= 38 {
                        red |= bit;
                    }
                    if r.min(g).min(b) >= 110 && r.max(g).max(b) - r.min(g).min(b) < 55 {
                        silver |= bit;
                    }
                }
            }
            let near = |a: u64, b: u64| (a ^ b).count_ones() <= 2;
            if (near(lit, 0x00041c7e3c7e1c00) && near(red, 0x0000084c10540800))
                || (near(lit, 0x003c007a3e7f1c04) && near(red, 0x001400583e1d1004))
            {
                return Some(Badge::Greater);
            }
            if near(lit, 0x0010383c3c3c1c08) && near(silver, 0x0010383c3c3c1c08) {
                return Some(Badge::Defense);
            }
        }
    }
    None
}

// A colored number does not disclose its exact critLevel. In particular
// distinguish orange from the yellow +141 and from the tempering icon.
fn orange_number(job: &ScanJob, row: RectI) -> bool {
    let crop = job.crop;
    let mut ink = 0;
    for y in (row.y + 3..row.y + row.h - 3).step_by(2) {
        for x in (row.x + 8..row.x + 55).step_by(2) {
            let k = ((y - crop.y) * crop.w + x - crop.x) as usize * 4;
            let p = &job.pixels[k..];
            if p[2] >= 200
                && p[1] >= 90
                && p[0] <= 70
                && p[2].saturating_sub(p[1]) >= 57
                && p[1].saturating_sub(p[0]) >= 67
            {
                ink += 1;
                if ink >= 16 {
                    return true;
                }
            }
        }
    }
    false
}

// Only these complete name/range pairs are unambiguous in the 74415
// catalog. Both S04 and transfigured cooldown differ from the 3–6% recipe.
// This rules out a conflicting target, never proves the icon on its own.
fn temper_range(name: &str, text: &str) -> Option<bool> {
    if !matches!(name, "护甲值" | "生命上限" | "冷却时间缩减") {
        return None;
    }
    let (label, range) = text.trim().split_once('[')?;
    let value = label.trim_end().strip_suffix(name)?.trim_end();
    if value.ends_with('%') != (name == "冷却时间缩减") || value.chars().any(char::is_alphabetic) {
        return None;
    }
    match (name, range.replace(' ', "").as_str()) {
        ("冷却时间缩减", "5.0-8.0]%" | "6.0-8.0]%") => Some(false),
        ("护甲值", "780-980]") | ("生命上限", "1,016-1,225]") => Some(false),
        ("护甲值", "1,250-2,000]") | ("生命上限", "1,000-1,500]") => Some(true),
        _ => None,
    }
}

pub(super) fn excludes_prism(job: &ScanJob, left: i32, line: &Line, name: &str, raw: &str) -> bool {
    let crop = job.crop;
    // OCR may put a decorative plus before the range or a comparison delta after it.
    let is_temper = || {
        if !matches!(name, "护甲值" | "生命上限") { return false; }
        if temper_range(name, raw) == Some(true) { return true; }
        let Some((prefix, tail)) = raw.split_once(['[', '［', '【']) else { return false };
        let Some((range, _)) = tail.split_once([']', '］', '】']) else { return false };
        let prefix = prefix.trim_end().trim_end_matches(['★', '✦', '◆', '◇', '▲', '▶', '。', '+']);
        let range = range.replace(['−', '–'], "-").replace('，', ",");
        temper_range(name, &format!("{prefix}[{range}]")) == Some(true)
    };
    temper_label(&line.text) || is_temper()
        || (job.height == 1440 && crop.w > 0 && crop.h > 0
            && job.pixels.len() == crop.w as usize * crop.h as usize * 4
            && badge(job, left, line.rect) == Some(Badge::Defense))
}

impl Observed {
    // Bind this number to this exact resolved name. Neither a loose OCR
    // match nor the upper bound of a range is an observed roll.
    fn read_roll(&mut self, job: &ScanJob, left: i32, line: &Line, name: &str) -> Option<Badge> {
        let r = line.rect;
        let c = job.crop;
        if job.height != 1440
            || line.number_x.is_none()
            || !(18..=46).contains(&(r.x - left))
            || !(20..=40).contains(&r.h)
            || r.w < 65
            || c.w <= 0
            || c.h <= 0
            || r.x < c.x
            || r.x + r.w > c.x + c.w
            || r.y < c.y
            || r.y + r.h > c.y + c.h
            || job.pixels.len() != c.w as usize * c.h as usize * 4
        {
            return None;
        }
        let body = line.text.trim().strip_prefix('+')?;
        let icon = badge(job, left, r);
        let orange = self.quality.is_some() && orange_number(job, r);
        if icon.is_none() && !orange {
            return None;
        }
        let short = body.split(['[', '［', '【', '(', '（']).next()?.trim();
        let prefix = short.strip_suffix(name)?.trim();
        let n = prefix.strip_suffix('%').unwrap_or(prefix);
        if let Some((whole, fraction)) = n.split_once('.') {
            if !(1..=2).contains(&fraction.len()) || !fraction.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            amount(whole)?;
        } else {
            amount(n)?;
        }
        let value = prefix.replace(',', "");
        if icon == Some(Badge::Greater) {
            self.marks.push(format!("本件强效 · {name} +{value}"));
        }
        if orange {
            self.marks.push(format!("强化待核 · {name} +{value}（橙字）"));
        }
        if icon == Some(Badge::Defense) {
            if prefix.ends_with('%') || n.contains('.') || temper_range(name, body) != Some(true) {
                return None;
            }
            self.marks.push(format!("本件回火 · {name} +{value}"));
        }
        icon
    }
}

pub(super) fn read_header(header: RectI, lines: &[Line], height: usize) -> Observed {
    let mut result = Observed::default();
    let bottom = header.y + header.h;
    let px = |n: i32| (n * height as i32 + 576) / 1152;
    let mut base_seen = false;
    let mut quality_seen = false;
    for line in lines {
        if !(bottom..bottom + px(145)).contains(&line.rect.y)
            || (line.rect.x - header.x).abs() > px(9)
        {
            continue;
        }
        if line.text.trim() == "已嬗变" && !base_seen && line.rect.y < bottom + px(85) {
            result.transmuted = true;
        }
        if line.number_x.is_none_or(|x| (x - header.x).abs() > px(9)) {
            continue;
        }
        let text: String = line.text.chars().filter(|c| !c.is_whitespace()).collect();
        if let Some(s) = text.strip_suffix("品质") {
            if let Some((total, bonus)) = quality(s) {
                result.quality = (!quality_seen).then_some(total);
                result.quality_bonus = if quality_seen { None } else { bonus };
                quality_seen = true;
            }
            continue;
        }
        let label = match text.split_once(['(', '（']) {
            Some((part, extra)) if extra.starts_with(['+', '-', '−']) => part,
            Some(_) => continue,
            None => text.as_str(),
        };
        for (name, prefix) in [("护甲值", "基础护甲"), ("每秒伤害", "基础每秒伤害"), ("所有抗性", "基础全抗")]
        {
            let Some(n) = label.strip_suffix(name).and_then(amount).filter(|v| *v > 0) else { continue };
            result.base = (!base_seen).then_some((prefix, n));
            base_seen = true;
        }
    }
    result
}

fn temper_name(text: &str) -> Option<&str> {
    let text = text.trim_end();
    text.strip_suffix("（回火）").or_else(|| text.strip_suffix("(回火)"))
}

fn temper_label(text: &str) -> bool {
    temper_name(text).is_some()
}

// Keep the request category used by pick(). A base value, an implicit
// or an already matched temper cannot fill the ordinary request.
fn missing_text(label: &str) -> String {
    if let Some(name) = temper_name(label) {
        format!("回火词条 · {name}待确认")
    } else {
        format!("普通词条 · {label}未读到")
    }
}

// 25Cq, 1600p. Ordinary rows carry a small grey, hollow diamond immediately
// to the left of their values. Require a ring, a dark centre and dark corners.
// Unobserved scales or an obscured diamond return no evidence either way.
fn ordinary_diamond(job: &ScanJob, left: i32, row: RectI) -> bool {
    if !(1152..=1600).contains(&job.height) || job.pixels.is_empty() {
        return false;
    }
    let pixel = |x: i32, y: i32| -> Option<(u8, u8)> {
        let (x, y) = (x - job.crop.x, y - job.crop.y);
        if x < 0 || y < 0 || x >= job.crop.w || y >= job.crop.h {
            return None;
        }
        let ix = ((y * job.crop.w + x) * 4) as usize;
        let c = job.pixels.get(ix..ix + 3)?;
        Some((*c.iter().min()?, *c.iter().max()?))
    };
    let scale = job.height as f32 / 1600.;
    let p = |n: i32| (n as f32 * scale).round() as i32;
    let cx = left + p(14);
    let cy = row.y + row.h / 2;
    for y in cy - 5..=cy + 5 {
        for x in cx - 3..=cx + 3 {
            let Some((_, center)) = pixel(x, y) else { continue };
            if center > 70 {
                continue;
            }
            let bright = [(0, 3), (3, 0), (0, -3), (-3, 0), (2, 2), (-2, 2), (2, -2), (-2, -2)]
                .into_iter()
                .filter(|(a, b)| {
                    pixel(x + p(*a), y + p(*b))
                        .is_some_and(|(min, max)| min >= 85 && min >= center + 30 && max - min <= 24)
                })
                .count();
            if bright >= 7
                && [(4, 4), (-4, 4), (4, -4), (-4, -4)]
                    .into_iter()
                    .all(|(a, b)| pixel(x + p(a), y + p(b)).is_some_and(|(_, max)| max < 80))
            {
                return true;
            }
        }
    }
    false
}

impl Observed {
    // Match ordinary names first regardless of planner order. An observed
    // ordinary bullet must never fill a tempered-only request. An unidentified
    // icon can still mark the name, with the type explicitly left pending.
    pub(super) fn pick(
        &mut self,
        job: &ScanJob,
        left: i32,
        line: &Line,
        name: &str,
        labels: &[String],
        normalized: &[String],
        found: &[bool],
    ) -> Option<usize> {
        let mut candidates = normalized.iter().enumerate().filter(|(i, v)| !found[*i] && *v == name);
        let ordinary = candidates.clone().find(|(i, _)| !temper_label(&labels[*i])).map(|(i, _)| i);
        let temper = candidates.find(|(i, _)| temper_label(&labels[*i])).map(|(i, _)| i);
        let icon = self.read_roll(job, left, line, name);
        if temper_label(&line.text) || icon == Some(Badge::Defense) {
            return temper;
        }
        // A rerolled regular affix and an orange masterwork can lose
        // their hollow diamond. Neither satisfies a temper-only request.
        match temper_range(name, &line.text) {
            Some(false) => return ordinary,
            Some(true) => {
                self.uncertain_temper |= temper.is_some();
                return temper;
            }
            None => {}
        }
        if ordinary.is_some() {
            return ordinary;
        }
        let index = temper?;
        if ordinary_diamond(job, left, line.rect) {
            return None;
        }
        self.uncertain_temper = true;
        Some(index)
    }
}

fn guide_number(entry: &Value, raw: &Value) -> Option<String> {
    let n = raw.as_f64()?;
    if !(0.0..1_000_000.0).contains(&n) {
        return None;
    }
    let format = entry["descTpl"].as_str()?;
    if format.matches("{VALUE").count() != 1 {
        return None;
    }
    let percent = format.contains("*100|") && format.contains('%');
    if !percent && (format.contains('*') || format.contains('%') || n.fract() != 0.0) {
        return None;
    }
    let mut v = if percent { n * 100.0 } else { n };
    if (v * 100.0 - (v * 100.0).round()).abs() > 1e-6 {
        return None;
    }
    v = (v * 100.0).round() / 100.0;
    Some(if percent { format!("{v}%") } else { v.to_string() })
}

fn accepts(list: &Value, name: &str) -> bool {
    list.as_array().is_some_and(|values| values.iter().any(|v| v.as_str() == Some(name)))
}

impl AffixView {
    fn implicit_target(&self, build: &BuildData, variant: &BuildVariant) -> Option<bool> {
        let (_, item) = variant.gear_source(self.target_index)?;
        if item["type"] != "uniqueItem" {
            return None;
        }
        let row = build.unique_item(item["key"].as_str()?)?;
        let name = row["name"].as_str()?;
        let kind = row["equipTypeName"].as_str()?;
        // Both the catalog's original "implict" spelling and its parallel
        // stable key must agree. An explicit modifier is a separate choice.
        let keys = row["implicits"].as_array()?;
        let labels = row["implict"].as_array()?;
        if item["name"] != name
            || variant.equipment(self.target_index)?.sno_item? != u32::try_from(row["id"].as_u64()?).ok()?
            || keys.len() != labels.len()
            || !keys.iter().zip(labels).any(|(k, v)| k == "Indestructible" && v == "不可摧毁")
        {
            return None;
        }
        Some(
            self.title == name
                && self.weapon_type.as_ref().is_some_and(|w| w.matched() && w.actual == kind)
                && self.traits.indestructible.is_some(),
        )
    }

    pub(crate) fn implicit_marker(
        &self,
        build: &BuildData,
        variant: &BuildVariant,
        scale: f32,
    ) -> Option<RectI> {
        let row = self.traits.indestructible?;
        let w = (3.0 * scale).round() as i32;
        let x = row.x - w - (4.0 * scale).ceil() as i32;
        (self.implicit_target(build, variant)? && x >= 0 && row.h > 4).then_some(RectI {
            x,
            y: row.y + 2,
            w,
            h: row.h - 4,
        })
    }

    pub(crate) fn missing_lines(&self) -> impl Iterator<Item = String> + '_ {
        self.missing.iter().filter(|_| self.missing_is_known()).map(|label| missing_text(label))
    }

    pub(crate) fn trait_lines(&self, build: &BuildData, variant: &BuildVariant) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some((label, n)) = self.traits.base {
            lines.push(format!("{label} {n}"));
        }
        if let Some(n) = self.traits.quality {
            let bonus = self.traits.quality_bonus.map(|v| format!("（+{v}）")).unwrap_or_default();
            let extra = if self.traits.transmuted { " · 已嬗变" } else { "" };
            lines.push(format!("本件品质 {n}{bonus}{extra}"));
        } else if self.traits.transmuted {
            lines.push("本件已嬗变".into());
        }
        lines.extend(self.traits.marks.iter().cloned());
        // Complete cards already name each unread temper in the detail panel.
        if self.traits.uncertain_temper
            || (!self.missing_is_known() && self.missing.iter().any(|s| temper_label(s)))
        {
            lines.push("回火标记待确认".into());
        }
        if let Some(hit) = self.implicit_target(build, variant) {
            lines.push(if hit { "固有命中 · 不可摧毁" } else { "攻略固有 · 不可摧毁待核" }.into());
        }
        lines.extend(planned(build, variant, self.target_index));
        lines
    }
}

fn planned(build: &BuildData, variant: &BuildVariant, index: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let Some((_, item)) = variant.gear_source(index) else { return lines };
    let Some(mods) = item["mods"].as_array() else { return lines };
    let Some(target) = variant.gear_affixes.get(index) else { return lines };
    let mut greater = Vec::new();
    // A plan designates at most one final masterworked affix per item.
    let single = mods.iter().filter(|m| !m["critLevel"].is_null() && m["critLevel"] != 0).count() == 1;
    for m in mods {
        let Some(key) = m["name"].as_str() else { continue };
        let Some(entry) = build.gear_mods.get(key) else { continue };
        let Some(label) =
            entry["label"].as_str().filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
        else {
            continue;
        };
        let Some(tempered) = entry["tempered"].as_bool() else { continue };
        if !target.labels.iter().any(|t| temper_label(t) == tempered && affix_name(t) == affix_name(label)) {
            continue;
        }
        let term = if tempered { format!("回火{label}") } else { label.to_owned() };
        if tempered {
            let v = guide_number(entry, &m["value"]).map(|s| format!(" {s}")).unwrap_or_default();
            lines.push(format!("攻略回火 · {label}{v}"));
            let recipe = entry["groupName"]
                .as_str()
                .filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
                .filter(|_| {
                    let Some(sno) = variant.equipment(index).and_then(|i| i.sno_item_type) else { return false };
                    entry["itemType"].as_array().is_some_and(|types| types.iter()
                        .filter_map(|v| item_type(v.as_str()?)).any(|t| t.sno == sno))
                })
                .filter(|_| {
                    accepts(&entry["charType"], &build.class_name) || accepts(&entry["charType"], "Generic")
                });
            lines.push(recipe.map_or_else(|| "制作配方待确认".to_owned(), |r| format!("制作候选 · {r}")));
        }
        if m["greater"] == true {
            greater.push(term.clone());
        }
        if single && m["critLevel"] == 1 {
            lines.push(format!("攻略精造 · {term}"));
        }
    }
    if !greater.is_empty() {
        lines.push(format!("攻略强效 · {}", greater.join("、")));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::affix::{AffixScanner, AffixVocabulary};
    use std::path::Path;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    #[test]
    fn only_the_base_column_above_the_modifier_list_counts() {
        let header = RectI { x: 1320, y: 449, w: 174, h: 71 };
        let at = |x, y, text: &str| Line {
            text: text.into(),
            rect: RectI { x, y, w: 175, h: 35 },
            number_x: Some(x),
        };
        let lines = [at(1321, 558, "1,594护甲值"), at(1352, 598, "+98点智力"), at(1353, 637, "+1,760护甲值")];
        assert_eq!(read_header(header, &lines, 1600).base, Some(("基础护甲", 1594)));
        for text in [
            "1,59 护甲值",
            "+1,760护甲值",
            "1.5护甲值",
            "1,594–1,760护甲值",
            "护甲值上限",
            "1,275护甲值（回火）",
        ] {
            assert_eq!(read_header(header, &[at(1321, 558, text)], 1600).base, None, "{text}");
        }
        assert_eq!(read_header(header, &[at(1353, 637, "1760护甲值")], 1600).base, None);
        assert_eq!(read_header(header, &[at(1321, 899, "1760护甲值")], 1600).base, None);
        assert_eq!(
            read_header(header, &[at(1321, 555, "25 [+25] 品质"), at(1321, 657, "+5 物品品质")], 1600)
                .quality,
            Some(25)
        );
    }

    #[test]
    fn known_regular_diamond_never_satisfies_a_temper_only_target() {
        for (file, y, h, name) in
            [("25cq-helm.png", 449, 31, "生命上限"), ("25cq-pants.png", 637, 31, "护甲值")]
        {
            let mut img = image::open(Path::new("../../test/fixtures").join(file)).unwrap().into_rgba8();
            for pixel in img.pixels_mut() {
                pixel.0.swap(0, 2);
            }
            let mut job = ScanJob {
                core: vec![],
                card: 0,
                generation: 0,
                crop: RectI { x: 0, y: 0, w: 2560, h: 1600 },
                height: 1600,
                pixels: img.into_raw(),
                targets: vec![],
                vocabulary: Arc::new(AffixVocabulary::default()),
                timing: None,
            };
            let row = Line {
                text: format!("+1080 {name}"),
                rect: RectI { x: 1328, y, w: 237, h },
                number_x: Some(1328),
            };
            let labels = [format!("{name}（回火）"), name.into()];
            let norms = [name.to_owned(), name.to_owned()];
            let mut seen = Observed::default();
            assert!(ordinary_diamond(&job, 1320, row.rect), "{file}");
            assert_eq!(seen.pick(&job, 1320, &row, name, &labels, &norms, &[false, false]), Some(1));
            assert_eq!(seen.pick(&job, 1320, &row, name, &labels, &norms, &[false, true]), None);
            job.pixels.clear();
            assert_eq!(seen.pick(&job, 1320, &row, name, &labels, &norms, &[false, true]), Some(0));
            assert!(seen.uncertain_temper);
        }
    }

    #[test]
    fn value_formatting_depends_on_the_catalog_not_value_magnitude() {
        let display =
            |tpl: &str, n: f64| guide_number(&serde_json::json!({"descTpl":tpl}), &serde_json::json!(n));
        assert_eq!(display("+[{VALUE}] 护甲值", 2000.0).as_deref(), Some("2000"));
        assert_eq!(display("[{VALUE1}*100|1%|] 冷却时间缩减", 0.06).as_deref(), Some("6%"));
        assert_eq!(display("+[{VALUE}] 生命上限", 0.07), None);
        assert_eq!(display("[{VALUE}] 与 [{VALUE2}]", 5.0), None);
    }

    #[test]
    #[ignore = "requires release ORT and D4_IMPORT_EXPORT 25Cq/4"]
    fn source_and_actual_25cq_cards_stay_separate() {
        let source = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let session: Value =
            serde_json::from_slice(&std::fs::read(source.join("25Cq-4.json")).unwrap()).unwrap();
        let build: BuildData = serde_json::from_value(session["build"].clone()).unwrap();
        let build = build.with_item_power();
        let variant = &build.variants[3];
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        scanner.set_build(&build, vec![]);
        for (file, base, expected, stat_count) in
            [("25cq-helm.png", 1275, "生命上限", 3), ("25cq-pants.png", 1594, "护甲值", 2)]
        {
            let mut image = image::open(Path::new("../../test/fixtures").join(file)).unwrap().into_rgba8();
            for p in image.pixels_mut() {
                p.0.swap(0, 2);
            }
            let now = Instant::now();
            scanner.clear();
            loop {
                scanner.update(image.as_raw(), (2560, 1600), &variant.gear_affixes, true, 1930, true, None);
                if let Some(view) = scanner.views()[0] {
                    let lines = view.trait_lines(&build, variant);
                    println!("{file} {lines:?} {:?}", view.stats);
                    assert_eq!(view.traits.base, Some(("基础护甲", base)));
                    assert_eq!(view.stats.len(), stat_count);
                    if file == "25cq-helm.png" {
                        assert!(view.effect_details[0].contains("路西昂之冠 6.0%"), "{:?}", view.effect_details);
                        assert_eq!(view.rows.len(), stat_count + 4);
                        for y in [582, 617, 651, 686] {
                            assert_eq!(view.rows.iter().filter(|r| r.y <= y && y < r.y+r.h).count(), 1);
                        }
                        assert!(view.rows.iter().all(|r| r.x < 1340 && r.w > 100));
                    } else {
                        assert_eq!(view.rows.len(), stat_count);
                        assert!(!view.effect_details.iter().any(|line| line.contains("已读")));
                    }
                    assert_eq!(view.stats.iter().filter(|(_, name, _)| name == expected).count(), 1);
                    assert!(lines.contains(&"制作候选 · 老练持久".to_string()));
                    assert!(lines.contains(&"攻略回火 · 生命上限 1500".to_string()));
                    assert!(view.missing.contains(&"生命上限（回火）".to_string()));
                    break;
                }
                assert!(now.elapsed() < Duration::from_millis(1200), "{:?}", scanner.issue());
                std::thread::sleep(Duration::from_millis(30));
            }
        }
    }

    #[test]
    #[ignore = "requires D4_IMPORT_EXPORT with the 55 exported 01 selections"]
    fn recipes_are_candidates_only_for_the_current_class_and_item() {
        let root = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let (mut variants, mut items, mut recipes, mut crit) = (0, 0, 0, 0);
        for entry in std::fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let session: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            let build: BuildData = serde_json::from_value(session["build"].clone()).unwrap();
            let mut build = build.with_item_power();
            let idx = session["variant"].as_u64().unwrap() as usize;
            let variant = &build.variants[idx];
            variants += 1;
            for i in 0..variant.gear_affixes.len() {
                let Some((_, raw)) = variant.gear_source(i) else { continue };
                items += 1;
                let lines = planned(&build, variant, i);
                let typed = raw["mods"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|m| m["name"].as_str().unwrap().starts_with("Tempered_"))
                    .count();
                assert_eq!(lines.iter().filter(|l| l.starts_with("制作候选")).count(), typed, "{path:?} {i}");
                recipes += typed;
                crit += lines.iter().filter(|l| l.starts_with("攻略精造")).count();
            }
            if build.bd == "25BM" && idx == 4 {
                let index = variant.gear_affixes.iter().position(|g| g.slot == "头盔").unwrap();
                let guide = planned(&build, variant, index);
                assert!(guide.contains(&"攻略回火 · 护甲值 2000".to_owned()));
                assert!(guide.contains(&"攻略精造 · 点全元素抗性".to_owned()));
                assert!(guide.contains(&"制作候选 · 老练持久".to_owned()));
                build.class_name = "Unknown".into();
                let changed = planned(&build, &build.variants[idx], index);
                assert!(!changed.iter().any(|l| l.starts_with("制作候选")));
                build.gear_mods = Value::Null;
                assert!(planned(&build, &build.variants[idx], index).is_empty());
            }
        }
        println!("traits variants={variants} items={items} recipes={recipes} crit={crit}");
        assert_eq!((variants, items, recipes, crit), (55, 530, 480, 356));
    }

    #[test]
    #[ignore = "requires D4_IMPORT_EXPORT and the original 1440p cards in D4_EQUIPMENT_WGC"]
    fn actual_25bm_bases_do_not_fill_either_armor_request() {
        let exported = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let photos = std::path::PathBuf::from(std::env::var_os("D4_EQUIPMENT_WGC").unwrap());
        let session: Value =
            serde_json::from_slice(&std::fs::read(exported.join("25BM-5.json")).unwrap()).unwrap();
        let build: BuildData = serde_json::from_value(session["build"].clone()).unwrap();
        let build = build.with_item_power();
        let variant = &build.variants[4];
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        scanner.set_build(&build, vec![]);
        for (file, cursor, rows) in [
            ("chest-leg.png", 1945, [2, 2]),
            ("chest-rare.png", 2018, [0, 2]),
            ("helm-combo.png", 1850, [2, 1]),
        ] {
            let mut image = image::open(photos.join(file)).unwrap().into_rgba8();
            for p in image.pixels_mut() {
                p.0.swap(0, 2);
            }
            let now = Instant::now();
            loop {
                scanner.update(image.as_raw(), (2560, 1440), &variant.gear_affixes, true, cursor, true, None);
                if let [Some(a), Some(b)] = scanner.views() {
                    for (i, view) in [a, b].into_iter().enumerate() {
                        let lines = view.trait_lines(&build, variant);
                        println!("{file} side={i} {lines:?} {:?}", view.stats);
                        let base = if file == "helm-combo.png" {
                            if view.tooltip_header().x < 1100 {
                                1184
                            } else {
                                1275
                            }
                        } else {
                            2231
                        };
                        assert_eq!(view.traits.base, Some(("基础护甲", base)));
                        let missing: Vec<_> = view.missing_lines().collect();
                        assert!(missing.contains(&"普通词条 · 护甲值未读到".to_owned()));
                        assert!(missing.contains(&"回火词条 · 护甲值待确认".to_owned()));
                        assert_eq!(missing.len(), view.missing.len());
                        assert!(!lines.contains(&"回火标记待确认".to_owned()));
                        if file == "helm-combo.png" {
                            assert_eq!(view.stats.len(), if base == 1184 { 1 } else { 2 });
                            assert_eq!(view.item_power(), Some((if base == 1184 { 789 } else { 850 }, 900)));
                        } else {
                            assert_eq!(view.stats.len(), rows[i]);
                        }
                        assert!(view.missing.contains(&"护甲值".to_owned()));
                        assert!(view.missing.contains(&"护甲值（回火）".to_owned()));
                        assert!(lines.contains(&"制作候选 · 老练持久".to_owned()));
                        assert!(lines.contains(&"攻略回火 · 护甲值 2000".to_owned()));
                    }
                    break;
                }
                assert!(now.elapsed() < Duration::from_millis(1200), "{:?}", scanner.card_status());
                std::thread::sleep(Duration::from_millis(35));
            }
            std::thread::sleep(Duration::from_millis(35));
        }
    }
    #[test]
    fn f8_distinguishes_missing_modifiers_without_changing_the_target_count() {
        for name in ["生命上限", "移动速度", "冷却时间缩减", "暴击几率", "护甲值"] {
            assert_eq!(missing_text(name), format!("普通词条 · {name}未读到"));
            for suffix in ["（回火）", "(回火) "] {
                assert_eq!(missing_text(&format!("{name}{suffix}")), format!("回火词条 · {name}待确认"));
            }
        }
    }

    #[test]
    fn indestructible_needs_the_catalog_and_a_standalone_row_on_the_same_weapon() {
        // Actual 25BM/1 catalog fragment, synthetic OCR coordinates. No live
        // screenshot of this unique weapon was available.
        let key = "S14_2HSword_Unique_Generic_001";
        let mut raw = serde_json::json!({
            "bd":"25BM","title":"样例","source":{"version":1,"catalogs":{},"revision":"test","issues":[]},
            "gearEffects":{"uniqueItem":{(key):{"key":key,"name":"祖父","id":2646279,
              "equipType":"Sword2H","equipTypeName":"双手剑","implicits":["Indestructible"],"implict":["不可摧毁"],
              "affixesDesc":["{c_mythic}你的暴击伤害提高 {c_number}120%[x]{/c}。{/c}"]}}},
            "variants":[{"name":"样例","totalPoints":0,"nodes":[],
              "gearAffixes":[{"slot":"双手剑","name":"祖父","labels":[],"unresolved":0}],
              "source":{"number":1,"gear":{"12":{"key":key,"type":"uniqueItem","name":"祖父","itemType":"Sword2H","itemPower":900,"mods":[]}}}}]
        });
        let parse = |v: Value| serde_json::from_value::<BuildData>(v).unwrap().with_item_power();
        let build = parse(raw.clone());
        assert!(build.gear_effects(0, 0).is_some());
        for kind in [Value::Null, " ".into(), "Sword".into()] {
            let mut broken = raw.clone();
            broken["gearEffects"]["uniqueItem"][key]["equipType"] = kind;
            assert!(parse(broken).gear_effects(0, 0).is_none());
        }
        let variant = &build.variants[0];
        let read = |name: &str, kind: &str, body: &[&str]| {
            let lines: Vec<_> = [name, kind, "900 物品强度"]
                .into_iter()
                .chain(body.iter().copied())
                .enumerate()
                .map(|(i, text)| Line {
                    text: text.to_string(),
                    number_x: (i == 2).then_some(50),
                    rect: RectI { x: 50, y: i as i32 * 26, w: 130, h: 20 },
                })
                .collect();
            let view = super::super::match_tooltip(&lines, &variant.gear_affixes, 1152).unwrap().unwrap();
            super::super::tests::match_rows(view, &variant.gear_affixes[0], &lines, 1152)
        };
        let body = ["不可摧毁", "需要等级 60"];
        let mut view = read("祖父", "神话双手剑", &body);
        assert!(view.trait_lines(&build, variant).contains(&"固有命中 · 不可摧毁".to_owned()));
        assert!(view.stats.is_empty() && view.total == 0);
        let mark = view.implicit_marker(&build, variant, 1.0).unwrap();
        assert!(mark.x + mark.w < 50 && mark.y >= 78 && mark.y + mark.h <= 98);
        view.translate((30, 10));
        assert_eq!(
            view.implicit_marker(&build, variant, 1.0),
            Some(super::super::translated(mark, (30, 10)))
        );
        for invalid in [
            read("另一把剑", "神话双手剑", &body),
            read("祖父", "神话双手斧", &body),
            read("祖父", "神话双手剑", &["不可摧毁"]),
            read("祖父", "神话双手剑", &["装备时损失属性", "不可摧毁"]),
            read("祖父", "神话双手剑", &["物品不可摧毁", "需要等级 60"]),
            read("祖父", "神话双手剑", &["不可摧毁", "不可摧毁", "需要等级 60"]),
        ] {
            assert!(invalid.implicit_marker(&build, variant, 1.0).is_none());
            assert!(invalid.trait_lines(&build, variant).contains(&"攻略固有 · 不可摧毁待核".into()));
            assert!(invalid.missing_lines().next().is_none());
        }
        raw["gearEffects"]["uniqueItem"][key]["implicits"] = serde_json::json!(["Other"]);
        let wrong = parse(raw);
        assert!(view.implicit_marker(&wrong, &wrong.variants[0], 1.0).is_none());
    }
}

#[cfg(test)]
mod eternal_tests {
    use super::*;
    use crate::affix::{AffixScanner, AffixVocabulary};
    use std::{
        path::Path,
        sync::Arc,
        time::{Duration, Instant},
    };

    fn line(text: &str, x: i32, y: i32, w: i32, h: i32) -> Line {
        Line {
            text: text.into(),
            number_x: text.chars().any(|c| c.is_ascii_digit()).then_some(x),
            rect: RectI { x, y, w, h },
        }
    }

    fn frame(file: &str) -> Vec<u8> {
        let mut img = image::open(Path::new("../../test/fixtures/equipment").join(file))
            .unwrap()
            .into_rgba8();
        assert_eq!(img.dimensions(), (2560, 1440));
        for p in img.pixels_mut() {
            p.0.swap(0, 2);
        }
        img.into_raw()
    }

    #[test]
    fn the_header_keeps_the_displayed_quality_and_bonus_separate() {
        let header = RectI {
            x: 1445,
            y: 179,
            w: 163,
            h: 62,
        };
        let mut lines = [
            line("31 (×+25) 品质", 1443, 244, 187, 33),
            line("已嬗变", 1444, 278, 105, 32),
            line("2,505护甲值", 1445, 343, 166, 33),
            line("+6物品品质[1-15]", 1478, 523, 228, 28),
        ];
        let actual = read_header(header, &lines, 1440);
        assert_eq!(
            (actual.quality, actual.quality_bonus, actual.transmuted),
            (Some(31), Some(25), true)
        );
        assert_eq!(actual.base, Some(("基础护甲", 2505)));
        for malformed in [
            "25(×+25]品质",
            "25(×25)品质",
            "25(+50)品质",
            "25(+2.5)品质",
            "25(+25)物品品质",
        ] {
            lines[0].text = malformed.into();
            assert_eq!(read_header(header, &lines, 1440).quality, None);
        }
        lines[0].text = "25(+25)品质".into();
        lines[1].rect.y = 366;
        assert!(!read_header(header, &lines, 1440).transmuted);
        lines[1] = line("31品质", 1444, 278, 88, 32);
        let ambiguous = read_header(header, &lines, 1440);
        assert_eq!((ambiguous.quality, ambiguous.quality_bonus), (None, None));
    }

    #[test]
    fn cooldown_range_excludes_ordinary_and_transmuted_rows_from_temper_targets() {
        let job = crate::affix::tests::empty_job(1440);
        let name = "冷却时间缩减";
        let labels = [name.to_owned(), format!("{name}（回火）")];
        let norm = [name.to_owned(), name.to_owned()];
        for row in [
            line("14.0%冷却时间缩减[5.0 -8.0]%", 1965, 492, 365, 26),
            line("8.0%冷却时间缩减[6.0-8.0]%", 1964, 596, 353, 26),
        ] {
            let mut seen = Observed::default();
            assert_eq!(seen.pick(&job, 1931, &row, name, &labels, &norm, &[false; 2]), Some(0));
            assert_eq!(seen.pick(&job, 1931, &row, name, &labels, &norm, &[true, false]), None);
            assert!(!seen.uncertain_temper);
        }
        for raw in [
            "8.0%冷却时间缩减[3.0-6.0]%", "8.0%冷却时间缩减[6.0-8.0]", "8.0%冷却时间缩减",
            "8.0%机动技能冷却时间缩减[5.0-8.0]%", "机动技能8.0%冷却时间缩减[5.0-8.0]%",
        ] {
            assert_eq!(temper_range(name, raw), None, "{raw}");
        }
    }

    #[test]
    fn life_temper_requires_the_defense_icon_and_its_own_range() {
        let mut job = crate::affix::tests::empty_job(1440);
        job.crop = RectI { x: 0, y: 0, w: 2560, h: 1440 };
        job.pixels = frame("../gems/we-leoric.png");
        let life = line("。+1,441生命上限[1,016- 1,225]", 1450, 469, 376, 28);
        let armor = line("+1,711护甲值[780-980]", 1476, 505, 289, 28);
        let mut temper = line("+1,833 生命上限[1,000 - 1,500]", 1474, 612, 353, 28);
        let pick = |job: &ScanJob, row: &Line, name: &str, found: [bool; 2]| {
            let mut seen = Observed::default();
            let labels = [name.to_string(), format!("{name}（回火）")];
            let norm = [name.to_string(), name.to_string()];
            let index = seen.pick(job, 1444, row, name, &labels, &norm, &found);
            (index, seen.marks)
        };
        for (ordinary, name) in [(&life, "生命上限"), (&armor, "护甲值")] {
            assert_eq!(pick(&job, ordinary, name, [false; 2]), (Some(0), vec![]));
            assert_eq!(pick(&job, ordinary, name, [true, false]), (None, vec![]));
        }
        let expected = "本件回火 · 生命上限 +1833".to_owned();
        assert_eq!(pick(&job, &temper, "生命上限", [false; 2]), (Some(1), vec![expected]));
        assert_eq!(pick(&job, &temper, "生命上限", [false, true]).0, None);
        for text in ["+1,833生命上限[1,250-2,000]", "+1,833生命上限[1,000-1,50]",
                     "+1,833%生命上限[1,000-1,500]", "+1,833生命上限"] {
            temper.text = text.into();
            assert!(pick(&job, &temper, "生命上限", [false; 2]).1.is_empty(), "{text}");
        }
        temper.text = "+1,833生命上限[1,000-1,500]".into();
        for y in 616..638 {
            job.pixels[4 * (y * 2560 + 1443)..4 * (y * 2560 + 1467)].fill(0);
        }
        assert!(pick(&job, &temper, "生命上限", [false; 2]).1.is_empty());
    }

    #[test]
    #[ignore = "requires packaged ORT and desktop 25xA/5, 25BM/1, 25Cq/4"]
    fn leoric_never_turns_ordinary_armor_into_a_temper() {
        let root = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let pixels = frame("../gems/we-leoric.png");
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        for (name, expected) in [
            ("25xA-5", &[448, 483, 626][..]),
            ("25BM-1", &[483]),
            ("25Cq-4", &[483, 519, 626]),
        ] {
            let s: crate::desktop_session::Selection = serde_json::from_slice(
                &std::fs::read(root.join(format!("{name}.json"))).unwrap(),
            ).unwrap();
            let build = s.build.with_item_power();
            scanner.clear();
            scanner.set_build(&build, vec![]);
            let variant = &build.variants[s.variant];
            let start = Instant::now();
            loop {
                scanner.update(&pixels, (2560, 1440), &variant.gear_affixes, true, 1992, true, None);
                if let [Some(view), None] = scanner.views() {
                    let lines = view.trait_lines(&build, variant);
                    println!("{name}: {lines:?} {:?} {:?}", view.rows, view.missing);
                    assert_eq!(view.title, "李奥瑞克的王冠");
                    assert_eq!(view.stats.len(), expected.len(), "{name}");
                    assert_eq!(view.rows.len(), expected.len());
                    for &y in expected {
                        assert_eq!(view.rows.iter().filter(|r| (r.y..r.y + r.h).contains(&y)).count(), 1);
                    }
                    assert!(lines.contains(&"本件回火 · 生命上限 +1833".into()));
                    assert!(lines.contains(&"强化待核 · 护甲值 +1711（橙字）".into()));
                    assert!(!lines.contains(&"回火标记待确认".into()));
                    assert_eq!(view.implicit_marker(&build, variant, 1.25), None);
                    if name == "25BM-1" {
                        assert!(view.missing.contains(&"护甲值（回火）".into()));
                    } else {
                        assert!(lines.contains(&"攻略回火 · 生命上限 1500".into()));
                    }
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(10), "{name} {:?}", scanner.card_status());
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    }

    #[test]
    fn the_temper_symbol_beats_an_ordinary_name_and_needs_the_matching_range() {
        let mut job = ScanJob {
            core: vec![],
            card: 0,
            generation: 0,
            crop: RectI {
                x: 0,
                y: 0,
                w: 2560,
                h: 1440,
            },
            height: 1440,
            pixels: frame("eternal-pants.png"),
            targets: vec![],
            vocabulary: Arc::new(AffixVocabulary::default()),
            timing: None,
        };
        let labels = ["护甲值".to_owned(), "护甲值（回火）".to_owned()];
        let normalized = ["护甲值".to_owned(), "护甲值".to_owned()];
        let mut row = line("+2,524护甲值[1,250-2,000]", 1476, 558, 326, 29);
        let pick = |job: &ScanJob, row: &Line, found: &[bool]| {
            let mut seen = Observed::default();
            let hit = seen.pick(job, 1445, row, "护甲值", &labels, &normalized, found);
            (hit, seen.marks)
        };
        assert_eq!(
            pick(&job, &row, &[false, false]),
            (Some(1), vec!["本件回火 · 护甲值 +2524".to_owned()])
        );
        assert!(pick(&job, &row, &[false, true]).0.is_none());
        row.text = "+2,524护甲值[1,963-2,500]".into();
        assert!(pick(&job, &row, &[false, false]).1.is_empty());
        // The badge is still present even if OCR supplied an ordinary range.
        assert!(crate::affix::prisms::for_roll(&row.text, &job, 1445, &row).is_none());
        row.text = "+2,524护甲值[1,250-2,000]".into();
        for y in 565..582 {
            job.pixels[(y * 2560 + 1444) * 4..(y * 2560 + 1464) * 4].fill(0);
        }
        assert!(pick(&job, &row, &[false, false]).1.is_empty());
        job.pixels = frame("eternal-hammer.png");
        let mut seen = Observed {
            quality: Some(25),
            ..Default::default()
        };
        assert_eq!(
            seen.read_roll(&job, 1445, &line("+720点力量", 1477, 659, 140, 30), "点力量"),
            Some(Badge::Greater)
        );
        assert_eq!(
            seen.read_roll(&job, 1445, &line("+7.5%暴击几率", 1477, 803, 180, 28), "暴击几率"),
            Some(Badge::Greater)
        );
        let before = seen.marks.clone();
        // The legendary bullet, the blue circular icon and the property dice
        // do not indicate a greater affix or an armor temper.
        for y in [734, 767, 838] {
            assert_eq!(badge(&job, 1445, line("", 1477, y, 180, 28).rect), None);
        }
        job.height = 1152;
        assert_eq!(
            seen.read_roll(&job, 1445, &line("+720点力量", 1477, 659, 140, 30), "点力量"),
            None
        );
        assert_eq!(seen.marks, before);
    }

    #[test]
    #[ignore = "requires packaged ORT and 55 D4_IMPORT_EXPORT selections"]
    fn tibaults_will_needs_the_complete_effect_and_its_slot() {
        use crate::affix::{finish_scan, tests::empty_job, CardLocator, OcrLine, OcrResponse, OcrWorker};
        use crate::desktop_session::Selection;
        let root = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let image = frame("eternal-pants.png");
        let size = (2560, 1440);
        let crop = CardLocator::default().find::<false>(&image, size, 1992).unwrap().hovered;
        let mut job = empty_job(size.1);
        job.crop = crop;
        for y in crop.y..crop.y + crop.h {
            let i = (y as usize * size.0 + crop.x as usize) * 4;
            job.pixels.extend_from_slice(&image[i..i + 4 * crop.w as usize]);
        }
        let mut ocr = OcrWorker::start(Path::new("../../data/assets/ocr")).unwrap();
        let input = ocr.read_crop(crop, size.1, &job.pixels, true).unwrap().unwrap();
        let rows = serde_json::to_value(&input.lines).unwrap();
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        let mut counts = [0; 3];
        let title = "迪博特的意志";
        let detail = "迪博特的意志 16%  目录 15–20%";
        let key = "Pants_Unique_Generic_102";
        for entry in std::fs::read_dir(&root).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|s| s != "json") { continue; }
            let name = path.file_stem().unwrap().to_str().unwrap();
            let session = std::fs::read(&path).unwrap();
            let s: Selection = serde_json::from_slice(&session).unwrap();
            let build = s.build.with_item_power();
            scanner.set_build(&build, vec![]);
            job.vocabulary = scanner.vocabulary.clone();
            let variant = &build.variants[s.variant];
            job.targets = variant.gear_affixes.clone();
            let replay = |job: &ScanJob, change: Option<(i32, &str)>| {
                let mut lines: Vec<OcrLine> = serde_json::from_value(rows.clone()).unwrap();
                if let Some((y, text)) = change {
                    let idx = lines.iter().position(|l| {
                        l.w > 30 && (crop.y + l.y..crop.y + l.y + l.h).contains(&y)
                    }).unwrap();
                    if text.is_empty() { lines.remove(idx); } else { lines[idx].text = text.into(); }
                }
                finish_scan(job, Some(OcrResponse { lines, timing: None })).unwrap().unwrap()
            };
            let out = replay(&job, None);
            let Some(v) = out.views.first() else {
                assert!(matches!(name, "25At-6" | "25xz-6"));
                assert_eq!(out.issue, Some(crate::affix::AffixIssue::NoTarget));
                counts[2] += 1;
                continue;
            };
            let (slot, raw) = variant.gear_source(v.target_index).unwrap();
            assert_eq!((slot, v.title.as_str()), ("3", title));
            let same = matches!(name, "25BM-1" | "25BM-2" | "25BM-4" | "25BM-6" | "25At-7");
            assert_eq!(raw["key"] == key, same);
            assert_eq!(v.rows.len(), v.stats.len() + if same { 4 } else { 0 }, "{name}");
            assert!(v.rows.iter().all(|r| r.y + r.h <= 717));
            assert_eq!(v.effect_details.iter().any(|s| s == detail), same);
            counts[usize::from(!same)] += 1;
            if !same { continue; }
            for y in [607, 637, 667, 697] {
                assert_eq!(v.rows.iter().filter(|r| (r.y..r.y + r.h).contains(&y)).count(), 1);
            }
            assert!(v.stats.iter().all(|(i, ..)| v.rows[*i].y < 590));
            println!("{name} {detail} stats={} missing={:?}", v.stats.len(), v.missing);
            if name != "25BM-2" { continue; }
            assert_eq!(v.missing, ["护甲值"]);
            assert!(out.stamp.matches(&image, size, (0, 0)));
            for (x, y, w, h) in [(1442, 130, 216, 38), (1820, 593, 50, 28), (1745, 623, 54, 28),
                                (1690, 653, 40, 28), (1478, 683, 92, 29)] {
                let mut hidden = image.clone();
                for yy in y..y + h {
                    let i = (yy * size.0 + x) * 4;
                    hidden[i..i + 4 * w].fill(0);
                }
                assert!(!out.stamp.matches(&hidden, size, (0, 0)), "{x},{y}");
            }
            for change in [
                (149, "迪博特的意志力"),
                (607, "在不可阻挡状态下以及之后的6秒"),
                (637, "内,你造成的伤害提高16%[+][15"),
                (637, "内,你造成的伤害提高21%[x][15"),
                (667, "-21]%,并且获得25点主要资源回"),
                (667, "-20]%,并且获得24点主要资源回"),
                (697, ""),
            ] {
                let altered = replay(&job, Some(change));
                let other = &altered.views[0];
                assert_eq!(other.rows.len(), other.stats.len(), "{change:?}");
                assert_eq!(other.stats.len(), v.stats.len());
                assert!(other.effect_details.iter().all(|s| s != detail));
            }
            let mut raw: Value = serde_json::from_slice(&session).unwrap();
            raw["build"]["gearEffects"]["uniqueItem"][key]["equipType"] = "Helm".into();
            let wrong: Selection = serde_json::from_value(raw).unwrap();
            let build = wrong.build.with_item_power();
            job.targets = build.variants[s.variant].gear_affixes.clone();
            let altered = replay(&job, None);
            let other = &altered.views[0];
            println!("wrong type details={:?} stats={} rows={}", other.effect_details, other.stats.len(), other.rows.len());
            assert_eq!(other.rows.len(), other.stats.len());
            assert_eq!(other.stats.len(), v.stats.len());
        }
        println!("same={}, different={}, absent={}", counts[0], counts[1], counts[2]);
        assert_eq!(counts, [5, 48, 2]);
    }

    #[test]
    #[ignore = "requires ORT and D4_IMPORT_EXPORT 25BM/5"]
    fn actual_eternal_traits_remain_bound_to_the_current_equipment_card() {
        let root = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let selection: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(root.join("25BM-5.json")).unwrap()).unwrap();
        let build = selection.build.with_item_power();
        let variant = &build.variants[selection.variant];
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        scanner.set_build(&build, vec![]);
        for (file, base, quality, marks) in [
            (
                "eternal-helm.png",
                2004,
                25,
                &["强化待核 · 点全元素抗性 +800（橙字）", "本件强效 · 护甲值 +3000"][..],
            ),
            ("eternal-pants.png", 2505, 31, &["本件回火 · 护甲值 +2524"]),
            (
                "eternal-hammer.png",
                4446,
                25,
                &[
                    "本件强效 · 点力量 +720",
                    "强化待核 · 点力量 +720（橙字）",
                    "本件强效 · 暴击几率 +7.5%",
                ],
            ),
        ] {
            scanner.clear();
            let pixels = frame(file);
            let start = Instant::now();
            loop {
                scanner.update(
                    &pixels,
                    (2560, 1440),
                    &variant.gear_affixes,
                    true,
                    1992,
                    true,
                    None,
                );
                if let [Some(view), None] = scanner.views() {
                    let lines = view.trait_lines(&build, variant);
                    println!("{file} {lines:?} missing={:?}", view.missing);
                    assert_eq!(view.traits.base.unwrap().1, base);
                    assert_eq!(view.traits.marks, marks);
                    assert_eq!(view.stats.len(), 4);
                    assert!(lines.contains(&format!("本件品质 {quality}（+25） · 已嬗变")));
                    assert!(lines.iter().any(|s| s.starts_with("攻略精造 · ")));
                    let pants = base == 2505;
                    let missing: Vec<_> = view.missing_lines().collect();
                    println!("{file} F8 missing={missing:?}");
                    assert_eq!(view.total, 5);
                    assert_eq!(view.total - view.unresolved - view.missing.len(), 4);
                    assert_eq!(missing.len(), 1);
                    if pants {
                        assert_eq!(missing, ["普通词条 · 护甲值未读到"]);
                        assert!(!lines.contains(&"回火标记待确认".into()));
                        assert!(view.missing.contains(&"护甲值".into()));
                        assert!(!view.missing.contains(&"护甲值（回火）".into()));
                        assert!(lines.contains(&"攻略回火 · 护甲值 2000".into()));
                    }
                    break;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(6),
                    "{file} {:?}",
                    scanner.card_status()
                );
                std::thread::sleep(Duration::from_millis(32));
            }
        }
    }
}
