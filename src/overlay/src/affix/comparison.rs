//! F8 compares verified rolls and explicit game changes separately.
//! The loss footer never contributes ordinary affix matches.
use super::{affix_name, label, letters, translated, AffixView, Line, ScanJob};

#[cfg(test)]
mod loss_replay;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Roll {
    stat: usize,
    hundredths: i64,
    percent: bool,
    ranged: bool,
    multiplier: bool,
    above_base: bool,
    red_delta: bool,
    reported_change: Option<i64>,
}

// Accept a decimal with at most two fractional digits and well-formed
// thousands separators. Keep integer hundredths for signed subtraction.
pub(super) fn amount(text: &str) -> Option<i64> {
    let (whole, fraction) = match text.split_once('.') {
        Some((whole, fraction)) if (1..=2).contains(&fraction.len()) => (whole, fraction),
        Some(_) => return None,
        None => (text, ""),
    };
    let mut groups = whole.split(',');
    let head = groups.next()?;
    if head.is_empty()
        || (whole.contains(',') && head.len() > 3)
        || groups.any(|g| g.len() != 3)
        || !whole.bytes().all(|c| c.is_ascii_digit() || c == b',')
        || !fraction.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let value: u32 = whole.replace(',', "").parse().ok()?;
    let cents = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<i64>().ok()? * 10,
        _ => fraction.parse::<i64>().ok()?,
    };
    Some(i64::from(value) * 100 + cents)
}

impl Roll {
    pub(super) fn valid_prism_value(raw: &str, percent: bool) -> bool {
        Self::parse(raw, 0, true).is_some_and(|r| r.hundredths > 0 && r.percent == percent)
    }

    fn read(raw: &str, stat: usize) -> Option<Self> {
        Self::parse(raw, stat, false)
    }

    fn parse(raw: &str, stat: usize, upgraded: bool) -> Option<Self> {
        let multiplier = raw.starts_with(['x', 'X', '×']);
        let text: String = raw
            .strip_prefix(['+', 'x', 'X', '×'])?
            .chars()
            .filter(|c| !c.is_whitespace())
            .map(|c| match c {
                '［' | '【' => '[',
                '］' | '】' => ']',
                '（' | '{' => '(',
                '）' | '}' => ')',
                '％' => '%',
                '−' | '–' => '-',
                '，' => ',',
                other => other,
            })
            .collect();
        let split = text.find(|c: char| !c.is_ascii_digit() && !matches!(c, ',' | '.'))?;
        let hundredths = amount(&text[..split])?;
        let rest = &text[split..];
        let percent = rest.starts_with('%');
        let rest = rest.strip_prefix('%').unwrap_or(rest);
        let split = rest.find(['[', '(']).unwrap_or(rest.len());
        let mut tail = &rest[split..];
        let ranged = tail.starts_with('[');
        // A single decorative glyph between the name and its range can be
        // recognized as a plus. Do not consume another number or a unit.
        let mut name = &rest[..split];
        if ranged {
            name = name
                .strip_suffix(['★', '✦', '◆', '◇', '▲', '▶', '。', '+'])
                .unwrap_or(name);
        }
        if name.is_empty() || !name.chars().all(char::is_alphabetic)
            || multiplier != name.ends_with("增倍") || (multiplier && !(percent && ranged))
        {
            return None;
        }
        let mut above_base = false;
        if ranged {
            let (range, rest) = tail[1..].split_once(']')?;
            let (lo, hi) = range.split_once('-')?;
            let endpoint = |s: &str| {
                amount(if percent {
                    s.strip_suffix('%').unwrap_or(s)
                } else {
                    s
                })
            };
            let (lo, hi) = (endpoint(lo)?, endpoint(hi)?);
            above_base = hundredths > hi;
            if lo > hi || hundredths < lo || (above_base && !upgraded)
                || ((above_base || multiplier) && percent && !rest.starts_with('%'))
            {
                return None;
            }
            tail = if percent {
                rest.strip_prefix('%').unwrap_or(rest)
            } else {
                rest
            };
        }
        let reported_change = if tail.is_empty() {
            None
        } else {
            let delta = tail.strip_prefix('(')?.strip_suffix(')')?;
            let sign = if delta.starts_with('-') { -1 } else { 1 };
            let n = delta.strip_prefix(['+', '-'])?;
            if multiplier && !n.ends_with('%') {
                return None;
            }
            Some(
                sign * amount(if percent {
                    n.strip_suffix('%').unwrap_or(n)
                } else {
                    n
                })?,
            )
        };
        Some(Self {
            stat,
            hundredths,
            percent,
            ranged,
            multiplier,
            above_base,
            red_delta: false,
            reported_change,
        })
    }

    fn difference(&self, equipped: &Self) -> Option<String> {
        let diff = self.hundredths - equipped.hundredths;
        // A game-supplied delta must agree. Without it, both actual values
        // have to lie within independently read ranges on their own cards.
        // The displayed base range can be lower than the actual equipped
        // value. For those or a multiplier insist on a printed red delta
        // as well as both rolls. Never infer the size of a quality bonus.
        if self.percent != equipped.percent
            || self.multiplier != equipped.multiplier
            || self.above_base
            || ((equipped.above_base || self.multiplier) && !(self.ranged && self.red_delta))
            || equipped.reported_change.is_some()
            || self
                .reported_change
                .map_or(!self.ranged || !equipped.ranged, |n| n != diff)
        {
            return None;
        }
        Some(describe(diff, self.percent))
    }
}

fn describe(diff: i64, percent: bool) -> String {
    if diff == 0 {
        return "持平".into();
    }
    let direction = if diff > 0 { "增加" } else { "减少" };
    let value = diff.abs();
    let decimal = format!("{}.{:02}", value / 100, value % 100);
    let number = decimal.trim_end_matches('0').trim_end_matches('.');
    let unit = if percent { " 个百分点" } else { "" };
    format!("{direction} {number}{unit}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Change {
    pub(super) line: usize,
    name: String,
    signed: i64,
    percent: bool,
}

impl Change {
    fn confirmed(&self, focus: &AffixView, equipped: &AffixView) -> bool {
        if focus.changes.iter().filter(|c| c.name == self.name).count() != 1 {
            return false;
        }
        let (present, absent) = if self.signed > 0 {
            (focus, equipped)
        } else {
            (equipped, focus)
        };
        // No change is derived from a missing stat. A game-supplied change
        // still needs both cards, the same target and one unambiguous roll.
        if !absent.missing.iter().any(|s| affix_name(s) == self.name)
            || absent.stats.iter().any(|s| s.1 == self.name)
            || present.stats.iter().filter(|s| s.1 == self.name).count() != 1
        {
            return false;
        }
        self.signed > 0
            || equipped.rolls.iter().any(|r| {
                equipped.stats[r.stat].1 == self.name
                    && r.ranged
                    && !r.multiplier
                    && r.reported_change.is_none()
                    && r.percent == self.percent
                    && r.hundredths == -self.signed
            })
    }
}

// JPEG and antialiasing can leave just a few bright points in
// small red type. Require saturated ink across the number and label,
// away from the adjacent lines, with at least one bright stroke.
fn compact_red_row(pixels: &[u8], pitch: usize, r: crate::matcher::RectI) -> bool {
    if !(8..=16).contains(&r.h) || r.w < 3 * r.h || r.x < 0 || r.y < 0
        || pitch == 0 || (r.x + r.w) as usize > pitch || (r.y + r.h) as usize > pixels.len() / 4 / pitch
    {
        return false;
    }
    let mut bright = false;
    let mut bands = [0; 3];
    let mut rows = 0;
    for y in r.y + 1..r.y + r.h - 1 {
        let start = (y as usize * pitch + r.x as usize) * 4;
        let mut ink = false;
        for (x, p) in pixels[start..start + r.w as usize * 4].chunks_exact(4).enumerate() {
            if p[2] >= 100 && p[0].max(p[1]) < p[2] / 2 {
                bright |= p[2] >= 120;
                bands[x * 3 / r.w as usize] += 1;
                ink = true;
            }
        }
        rows += i32::from(ink);
    }
    bright && rows >= r.h / 3 && bands.iter().all(|&n| n >= r.h / 3)
        && bands.iter().sum::<i32>() >= 2 * r.h
}

impl AffixView {
    pub(super) fn collect_changes(
        &mut self,
        job: &ScanJob,
        lines: &[Line],
        targets: &[String],
        stop: i32,
    ) {
        if job.pixels.is_empty() {
            return;
        }
        let colored = |line: &Line, gain| {
            let local = translated(line.rect, (-job.crop.x, -job.crop.y));
            crate::native_ocr::change_ink(&job.pixels, job.crop.w as usize, local, gain)
        };
        let mut losses = None;
        let start = self.header.y + self.header.h;
        let inset = (58.0 * job.height as f32 / 1152.0).round() as i32;
        for (i, line) in lines.iter().enumerate() {
            let r = line.rect;
            if r.y < start || (r.x - self.header.x).abs() > inset {
                continue;
            }
            if line.text.contains("装备时损失属性") && letters(&line.text) == "装备时损失属性"
            {
                losses = Some(r);
                continue;
            }
            let loss = if let Some(prev) = losses {
                // A detached gray bullet can be read after its red text.
                // It cannot establish a loss or extend the row sequence.
                if r.x < prev.x && r.x + r.w <= prev.x + prev.h / 2
                    && r.y >= prev.y && r.y + r.h <= prev.y + prev.h
                    && r.w <= prev.h && r.h < prev.h && line.number_x.is_none()
                    && line.text.chars().count() == 1 && !colored(line, false)
                {
                    continue;
                }
                if r.y <= prev.y || r.y > prev.y + 2 * prev.h {
                    break;
                }
                // Only a continuation of a verified red row can use the
                // small-type fallback. Never use it to start a loss list.
                if !colored(line, false) {
                    let prior = self.changes.last().is_some_and(|c| {
                        c.signed < 0 && lines[c.line].rect == prev && colored(&lines[c.line], false)
                    });
                    let local = translated(r, (-job.crop.x, -job.crop.y));
                    if !prior || (r.x - prev.x).abs() > r.h
                        || !compact_red_row(&job.pixels, job.crop.w as usize, local)
                    {
                        break;
                    }
                }
                losses = Some(r);
                true
            } else {
                if r.y >= stop {
                    continue;
                }
                false
            };
            let raw = line.text.trim().trim_start_matches(['。', '·', '•']);
            if !raw.starts_with('+') {
                continue;
            }
            let name = label(raw);
            if targets.iter().filter(|s| **s == name).count() != 1 {
                continue;
            }
            let roll = if loss {
                let Some(roll) = Roll::read(raw, 0) else {
                    continue;
                };
                if roll.ranged || roll.reported_change.is_some() {
                    continue;
                }
                roll
            } else {
                // A wrapped delta must close the previous row's opening
                // parenthesis. Do not join another label or a new stat.
                let joined;
                let (text, ink) = if raw.ends_with(['(', '（', '{']) {
                    let Some(next) = lines.get(i + 1) else {
                        continue;
                    };
                    let n = next.rect;
                    if n.y < r.y + r.h / 2
                        || n.y > r.y + 2 * r.h
                        || n.y >= stop
                        || (n.x - r.x).abs() > r.h
                        || !next.text.trim_start().starts_with('+')
                    {
                        continue;
                    }
                    joined = format!("{}{}", raw, next.text);
                    (joined.as_str(), next)
                } else {
                    (raw, line)
                };
                let Some(roll) = Roll::read(text, 0) else {
                    continue;
                };
                if !roll.ranged
                    || roll.reported_change != Some(roll.hundredths)
                    || !colored(ink, true)
                {
                    continue;
                }
                roll
            };
            if roll.hundredths > 0 {
                self.changes.push(Change {
                    line: i,
                    name,
                    percent: roll.percent,
                    signed: if loss {
                        -roll.hundredths
                    } else {
                        roll.hundredths
                    },
                });
            }
        }
    }

    pub(super) fn observe_roll(
        &mut self,
        raw: &str,
        name: &str,
        marked: bool,
        job: &ScanJob,
        line: &Line,
        next: Option<&Line>,
    ) {
        // Count even a second unmarked occurrence. One normal and one
        // tempered roll must not be paired by order or silently summed.
        if let Some(index) = self.stats.iter().position(|(_, key, _)| key == name) {
            self.rolls.retain(|r| r.stat != index);
        } else if marked {
            let joined;
            let wrapped = raw.trim_end().ends_with(['(', '（', '{']);
            let (text, ink) = if wrapped {
                // Only consume a negative delta immediately below the same
                // line. The caller already bounded this by the affix area.
                let Some(next) = next else { return };
                let (r, n) = (line.rect, next.rect);
                if job.card != 0 || n.y < r.y + r.h / 2 || n.y > r.y + 2 * r.h
                    || (n.x - r.x).abs() > r.h || next.number_x.is_none()
                    || !next.text.trim_start().starts_with(['-', '−', '–'])
                {
                    return;
                }
                joined = format!("{raw}{}", next.text);
                (joined.as_str(), next)
            } else {
                (raw, line)
            };
            let upgraded = job.card == 1 && self.traits.quality_bonus.is_some_and(|n| n > 0);
            let Some(mut roll) = Roll::parse(text, self.stats.len(), upgraded) else { return };
            let loss = job.card == 0 && roll.reported_change.is_some_and(|n| n < 0);
            let strict = roll.above_base || roll.multiplier || wrapped;
            if strict && label(raw) != name {
                return;
            }
            if loss && (strict || label(raw) == name) {
                let local = translated(ink.rect, (-job.crop.x, -job.crop.y));
                roll.red_delta = crate::native_ocr::change_ink(
                    &job.pixels, job.crop.w as usize, local, false,
                );
            }
            if wrapped && (!roll.red_delta || !roll.ranged) {
                return;
            }
            self.rolls.push(roll);
        }
    }

    pub(crate) fn append_comparison(&self, equipped: &Self, lines: &mut Vec<String>) {
        let common = self
            .stats
            .iter()
            .filter(|(_, name, _)| equipped.stats.iter().any(|(_, other, _)| other == name))
            .count();
        let start = lines.len();
        let mut compared = 0;
        if self.target_index == equipped.target_index
            && self.slot == equipped.slot
            && self.complete
            && equipped.complete
        {
            for roll in &self.rolls {
                let name = &self.stats[roll.stat].1;
                let Some(other) = equipped
                    .rolls
                    .iter()
                    .find(|r| equipped.stats[r.stat].1 == *name)
                else {
                    continue;
                };
                if let Some(change) = roll.difference(other) {
                    lines.push(format!("{change}  {name}"));
                    compared += 1;
                }
            }
            if self.has_affix_body && equipped.has_affix_body {
                for change in &self.changes {
                    if change.confirmed(self, equipped) {
                        lines.push(format!(
                            "{}  {}",
                            describe(change.signed, change.percent),
                            change.name
                        ));
                    }
                }
            }
        }
        if lines.len() > start {
            let header = if lines.len() - start == compared {
                "同名词条 · 焦点相比已装"
            } else {
                "词条变化 · 焦点相比已装"
            };
            lines.insert(start, header.into());
            if compared < common {
                lines.push("其余同名词条差值待确认".into());
            }
        } else if common > 0 {
            lines.push("同名词条差值待确认".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::affix::{
        match_tooltip,
        tests::{match_rows, target},
        Line, RectI,
    };

    fn chest(body: &[&str]) -> AffixView {
        let targets = [target(
            "胸甲",
            "冷月",
            &["怒气回复", "护甲值", "生命上限", "暴击几率"],
        )];
        let lines: Vec<_> = ["冷月的回声", "先祖传奇胸甲", "820 物品强度"]
            .into_iter()
            .chain(body.iter().copied())
            .enumerate()
            .map(|(i, text)| Line {
                text: text.into(),
                rect: RectI {
                    x: 48,
                    y: 15 + i as i32 * 28,
                    w: 210,
                    h: 19,
                },
                number_x: (i > 1 && text.chars().any(|c| c.is_ascii_digit())).then_some(48),
            })
            .collect();
        let view = match_tooltip(&lines, &targets, 1152).unwrap().unwrap();
        match_rows(view, &targets[0], &lines, 1152)
    }

    fn compare(focus: &AffixView, equipped: &AffixView) -> Vec<String> {
        let mut out = Vec::new();
        focus.append_comparison(equipped, &mut out);
        out
    }

    #[test]
    fn compact_loss_requires_distributed_red_strokes() {
        let r = RectI { x: 0, y: 0, w: 60, h: 12 };
        let mut pixels = vec![0; 60 * 12 * 4];
        let paint = |buf: &mut [u8], x, y, red| {
            let i: usize = (y * 60usize + x) * 4usize;
            buf[i + 2] = red;
        };
        for x in [2usize, 4, 22, 24, 42, 44] {
            for y in 3usize..9 {
                paint(&mut pixels, x, y, 105);
            }
        }
        assert!(!compact_red_row(&pixels, 60, r));
        paint(&mut pixels, 2, 5, 130);
        assert!(compact_red_row(&pixels, 60, r));
        assert!(!compact_red_row(&pixels[..600], 60, r));
        let mut gray = pixels.clone();
        for p in gray.chunks_exact_mut(4) { p[1] = p[2]; }
        assert!(!compact_red_row(&gray, 60, r));
        for row in pixels.chunks_exact_mut(60 * 4) { row[40 * 4..].fill(0); }
        assert!(!compact_red_row(&pixels, 60, r));
        pixels.fill(0);
        for x in 0usize..60 { paint(&mut pixels, x, 1, 125); }
        assert!(!compact_red_row(&pixels, 60, r));
    }

    #[test]
    fn only_reported_target_changes_can_supplement_the_verified_pair() {
        let focus = chest(&[
            "+1,197 生命上限 [1,016-1,225](",
            "+1,197)",
            "+3 怒气回复 [3-4]",
            "装备时损失属性",
            "+277 护甲值",
        ]);
        let equipped = chest(&["+3 怒气回复 [3-4]", "+277 护甲值 [260-324]", "需要等级 60"]);
        let before = compare(&focus, &equipped);
        assert_eq!(before, ["同名词条 · 焦点相比已装", "持平  怒气回复"]);
        let mut job = ScanJob {
            crop: RectI {
                x: 16,
                y: 92,
                w: 300,
                h: 250,
            },
            card: 0,
            height: 1152,
            generation: 0,
            pixels: vec![0; 300 * 250 * 4],
            core: vec![],
            targets: vec![],
            vocabulary: Default::default(),
            timing: None,
        };
        let mut lines = [
            ("+1,197生命上限[1,016-1,225](", 120),
            ("+1,197)", 144),
            ("+3怒气回复 [3-4]", 168),
            ("装备时损失属性:", 194),
            ("+277护甲值", 218),
        ]
        .map(|(s, y)| Line {
            text: s.into(),
            number_x: Some(74),
            rect: RectI {
                x: 74,
                y,
                w: 180,
                h: 22,
            },
        });
        let read = |job: &ScanJob, lines: &[Line], labels: &[&str]| {
            let mut result = focus.clone();
            let targets = labels.iter().map(|s| s.to_string()).collect::<Vec<_>>();
            result.collect_changes(job, lines, &targets, 194);
            assert_eq!(result.stats, focus.stats);
            assert_eq!(result.rows, focus.rows);
            result
        };
        let labels = ["生命上限", "怒气回复", "护甲值"];
        assert_eq!(compare(&read(&job, &lines, &labels), &equipped), before);
        for (i, channel) in [(1, 1), (4, 2)] {
            let r = lines[i].rect;
            for x in r.x..r.x + 20 {
                let k = ((r.y - job.crop.y) * job.crop.w + x - job.crop.x) as usize;
                job.pixels[4 * k + channel] = 220;
            }
        }
        let readout = read(&job, &lines, &labels);
        assert_eq!(
            compare(&readout, &equipped),
            [
                "词条变化 · 焦点相比已装",
                "持平  怒气回复",
                "增加 1197  生命上限",
                "减少 277  护甲值",
            ]
        );
        // A repeated normal/tempered target is ambiguous. A core choice
        // with no corresponding planner target cannot add a delta either.
        assert_eq!(
            compare(&read(&job, &lines, &["护甲值", "护甲值"]), &equipped),
            before
        );
        let mut other = equipped.clone();
        other.target_index += 1;
        assert_eq!(compare(&readout, &other), ["同名词条差值待确认"]);
        lines[4].text = "+276护甲值".into();
        lines[1].text = "+1,198)".into();
        assert_eq!(compare(&read(&job, &lines, &labels), &equipped), before);
        lines[4].text = "+277%护甲值".into();
        lines[1].text = "+1,197)".into();
        lines[1].rect.x += 30;
        assert_eq!(compare(&read(&job, &lines, &labels), &equipped), before);
    }

    #[test]
    fn current_values_and_units_are_checked_against_each_card() {
        let focus = chest(&[
            "+4 怒气回复 [2 - 4] (+1)",
            "+924 护甲值 [830-960] (-101)",
            "+6.25% 暴击几率 [6 - 7]%",
            "装备时损失属性",
            "+275 生命上限 [240 - 310]",
        ]);
        let equipped = chest(&[
            "+3 怒气回复 [2 - 3]",
            "+1,025 护甲值 [950 - 1,110]",
            "+5.5% 暴击几率 [4%-6%]",
            "+275 生命上限 [240 - 310]",
            "需要等级 58",
        ]);
        assert_eq!(
            compare(&focus, &equipped),
            [
                "同名词条 · 焦点相比已装",
                "增加 1  怒气回复",
                "减少 101  护甲值",
                "增加 0.75 个百分点  暴击几率"
            ]
        );
        assert_eq!(
            compare(&equipped, &focus),
            [
                "同名词条 · 焦点相比已装",
                "减少 0.75 个百分点  暴击几率",
                "其余同名词条差值待确认"
            ]
        );
        let same = chest(&["+3 怒气回复 [2 - 3]", "需要等级 55"]);
        assert_eq!(compare(&same, &equipped)[1], "持平  怒气回复");
    }

    #[test]
    fn one_range_icon_cannot_introduce_a_second_number() {
        let equipped = chest(&["+2 怒气回复。 [1 - 3]", "需要等级 58"]);
        for icon in ['+', '★', '▲', '◆', '▶'] {
            let line = format!("+3 怒气回复{icon}[2-4](+1)");
            let focus = chest(&[&line, "需要等级 58"]);
            assert_eq!(compare(&focus, &equipped)[1], "增加 1  怒气回复");
        }
        for invalid in [
            "+3 怒气回复+2[2-4](+1)",
            "+3 怒气回复%[2-4](+1)",
            "+3 怒气回复++[2-4]",
        ] {
            assert!(Roll::read(invalid, 0).is_none());
        }
    }

    #[test]
    fn unknown_is_not_a_zero_and_duplicate_rolls_are_not_summed() {
        let equipped = chest(&["+175 护甲值 [120 - 220]", "需要等级 58"]);
        for body in [
            vec![
                "+190 护甲值 [170 - 205]",
                "+200 护甲值 [170 - 205]",
                "需要等级 58",
            ],
            vec!["+190 护甲值 [170 - 205]"],
            vec!["+190 护甲值 [170 - 205] (-15)", "需要等级 58"],
            vec!["+390 护甲值 [170 - 205] (+215)", "需要等级 58"],
            vec!["+190% 护甲值 [170 - 205]%", "需要等级 58"],
            vec!["+190 护甲值", "需要等级 58"],
            vec!["×19% 护甲值 [15-20]%", "需要等级 58"],
        ] {
            assert_eq!(
                compare(&chest(&body), &equipped),
                ["同名词条差值待确认"],
                "{body:?}"
            );
        }
        let losses = chest(&["装备时损失属性", "+175 护甲值 [170 - 205]"]);
        assert!(compare(&losses, &equipped).is_empty());
        let mut other = equipped.clone();
        other.target_index = 1;
        assert_eq!(compare(&other, &equipped), ["同名词条差值待确认"]);
        for bad in [
            "1,22",
            "1,,000",
            "0.12.1",
            "1234,567",
            "1a",
            "-",
            "1.000",
            "99999999999",
        ] {
            assert_eq!(amount(bad), None, "{bad}");
        }
    }

    #[test]
    #[ignore = "needs packaged onnxruntime.dll beside the test executable"]
    fn smith_comparison_from_two_live_ocr_crops() {
        use crate::affix::AffixScanner;
        use std::path::Path;
        use std::time::{Duration, Instant};
        let truth: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../../../test/baselines/equipment-baseline.json")).unwrap();
        let smith = truth.iter().find(|sample| sample["id"] == "smith").unwrap();
        let targets = [serde_json::from_value(smith["target"].clone()).unwrap()];
        let mut image = image::open("../../test/fixtures/blacksmith-compare.jpg")
            .unwrap()
            .into_rgba8();
        for pixel in image.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        let start = Instant::now();
        loop {
            scanner.update(image.as_raw(), (1024, 576), &targets, true, 925, true, None);
            if let [Some(focus), Some(equipped)] = scanner.views() {
                let changes = compare(focus, equipped);
                assert_eq!(
                    &changes[..3],
                    ["词条变化 · 焦点相比已装", "增加 1  怒气回复", "减少 382  护甲值"]
                );
                // Independent visual annotation of the two red rows. Keep
                // omissions visible without classifying them as zero rolls.
                let mut missing = vec!["减少 216  点全元素抗性", "减少 388  生命上限"];
                for change in &changes[3..] {
                    let i = missing.iter().position(|&known| known == change)
                        .expect("unexpected or duplicate loss");
                    missing.remove(i);
                }
                println!("smith missing loss rows={missing:?}");
                assert!(missing.is_empty(), "missing red losses: {missing:?}");
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    #[test]
    #[ignore = "requires ORT and the 25BM-5 D4_IMPORT_EXPORT selection"]
    fn item_changes_from_game_tooltips() {
        use crate::affix::AffixScanner;
        use std::{
            path::{Path, PathBuf},
            time::{Duration, Instant},
        };
        let root = std::env::var_os("D4_HOVER_IMAGES").map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("../../test/fixtures/equipment"));
        let plan = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap()).join("25BM-5.json");
        let selection: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(plan).unwrap()).unwrap();
        let build = selection.build.with_item_power();
        let targets = &build.variants[selection.variant].gear_affixes;
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        scanner.set_build(&build, build.core_affixes.clone());
        for (file, cursor) in [("chest-leg.png", 1945), ("chest-rare.png", 2018), ("window-gear.png", 1916)] {
            scanner.clear();
            let before = scanner.scans_started();
            let windowed = file == "window-gear.png";
            let path = if windowed { Path::new("../../test/fixtures/class").join(file) } else { root.join(file) };
            let mut image = image::open(path).unwrap().into_rgba8();
            for pixel in image.pixels_mut() {
                pixel.0.swap(0, 2);
            }
            let start = Instant::now();
            loop {
                scanner.update(
                    image.as_raw(),
                    (image.width() as usize, image.height() as usize),
                    targets,
                    true,
                    cursor,
                    true,
                    None,
                );
                if let [Some(focus), Some(equipped)] = scanner.views() {
                    let details = compare(focus, equipped);
                    println!(
                        "{file} focus={:?} equipped={:?} details={details:?} ms={:.2}",
                        focus.stats,
                        equipped.stats,
                        start.elapsed().as_secs_f64() * 1000.
                    );
                    if windowed {
                        assert_eq!(details, ["词条变化 · 焦点相比已装", "增加 1  怒气回复", "增加 83  点力量"]);
                        assert_eq!(scanner.scans_started() - before, 2);
                        break;
                    }
                    let expected: &[&str] = if file == "chest-leg.png" {
                        &[
                            "词条变化 · 焦点相比已装",
                            "持平  怒气回复",
                            "增加 1197  生命上限",
                            "减少 277  点全元素抗性",
                        ]
                    } else {
                        &[
                            "词条变化 · 焦点相比已装",
                            "减少 3  怒气回复",
                            "减少 277  点全元素抗性",
                        ]
                    };
                    assert_eq!(details, expected, "{file}");
                    assert_eq!(
                        focus.stats.len(),
                        if file == "chest-leg.png" { 2 } else { 0 }
                    );
                    assert_eq!(equipped.stats.len(), 2);
                    assert_eq!(scanner.scans_started() - before, 2);
                    break;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(3),
                    "{file} {:?}",
                    scanner.issue()
                );
                std::thread::sleep(Duration::from_millis(30));
            }
        }
    }

    #[test]
    fn above_base_and_multiplier_need_three_consistent_readings() {
        let upgraded = Roll::parse("+225点力量+[150 - 180]", 0, true).unwrap();
        assert!(Roll::read("+225点力量+[150 - 180]", 0).is_none());
        for row in ["+225点力量[180-150]", "+125点力量[150-180]", "+225点力量[150-180"] {
            assert!(Roll::parse(row, 0, true).is_none());
        }
        for row in ["+160点力量[150-180]", "+160点力量[150-180](-64)", "+160点力量(-65)"] {
            let mut roll = Roll::read(row, 0).unwrap();
            roll.red_delta = roll.reported_change.is_some();
            assert!(roll.difference(&upgraded).is_none());
        }
        let mut focus = Roll::read("+160点力量+[150-180](-65)", 0).unwrap();
        assert!(focus.difference(&upgraded).is_none());
        focus.red_delta = true;
        assert_eq!(focus.difference(&upgraded).as_deref(), Some("减少 65"));
        let multi = Roll::parse("x31%暴击伤害增倍[13-25]%", 0, true).unwrap();
        let mut percent = Roll::read("×18%暴击伤害增倍[13-25]%(-13%)", 0).unwrap();
        assert!(percent.difference(&multi).is_none());
        percent.red_delta = true;
        assert_eq!(percent.difference(&multi).as_deref(), Some("减少 13 个百分点"));
        let mut additive = Roll::read("+18%暴击伤害[13-25]%(-13%)", 0).unwrap();
        additive.red_delta = true;
        assert!(additive.difference(&multi).is_none());
        for row in [
            "×18%暴击伤害[13-25]%(-13%)", "+18%暴击伤害增倍[13-25]%(-13%)",
            "×18%暴击伤害增倍[13-25](-13%)", "×18%暴击伤害增倍[13-25]%(-13)",
            "×18%暴击伤害增倍[13-25]%(", "×18%暴击伤害增倍[13-25]%(13%)",
        ] {
            assert!(Roll::read(row, 0).is_none(), "{row}");
        }
    }

    #[test]
    fn only_a_red_adjacent_negative_line_can_finish_a_split_delta() {
        let mut job = crate::affix::tests::empty_job(1152);
        job.crop = RectI { x: 0, y: 0, w: 240, h: 180 };
        job.pixels = vec![0; 240 * 180 * 4];
        let head = Line {
            text: "×18%暴击伤害增倍[13-25]%(".into(),
            rect: RectI { x: 35, y: 55, w: 180, h: 25 },
            number_x: Some(35),
        };
        let mut tail = Line {
            text: "-13%)".into(),
            rect: RectI { x: 37, y: 84, w: 65, h: 25 },
            number_x: Some(37),
        };
        let read = |job: &ScanJob, tail: &Line| {
            let mut view = chest(&["需要等级 58"]);
            view.observe_roll(&head.text, "暴击伤害增倍", true, job, &head, Some(tail));
            view.rolls
        };
        assert!(read(&job, &tail).is_empty());
        for y in 84..124 {
            for x in 35..125 { job.pixels[4 * (240 * y + x) + 2] = 220; }
        }
        assert!(read(&job, &tail)[0].red_delta);
        tail.rect.x += 35;
        assert!(read(&job, &tail).is_empty());
        tail.rect.x -= 35;
        tail.rect.y += 25;
        assert!(read(&job, &tail).is_empty());
        tail.rect.y -= 25;
        for text in ["+13%)", "-13%", "-13%暴击伤害)", "-13%) +10"] {
            tail.text = text.into();
            assert!(read(&job, &tail).is_empty());
        }
    }

    #[test]
    #[ignore = "requires ORT and the 25BM-5 D4_IMPORT_EXPORT selection"]
    fn eternal_flail_keeps_the_multiplier_and_loss_distinct() {
        use crate::affix::AffixScanner;
        use std::{
            path::{Path, PathBuf},
            time::{Duration, Instant},
        };
        let plan = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap()).join("25BM-5.json");
        let selection: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(plan).unwrap()).unwrap();
        let build = selection.build.with_item_power();
        let targets = &build.variants[selection.variant].gear_affixes;
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        scanner.set_build(&build, build.core_affixes.clone());
        scanner.select_sockets(&build, selection.variant);
        let mut image = image::open("../../test/fixtures/equipment/eternal-flail.png").unwrap().into_rgba8();
        for pixel in image.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let start = Instant::now();
        loop {
            scanner.update(image.as_raw(), (2560, 1440), targets, true, 1783, true, None);
            if let [Some(focus), Some(equipped)] = scanner.views() {
                let details = compare(focus, equipped);
                println!("eternal-flail {details:?}");
                assert_eq!(focus.item_power(), Some((900, 900)));
                assert_eq!(equipped.item_power(), Some((900, 900)));
                assert_eq!(focus.title, "削骨裂肤者");
                assert_eq!(equipped.title, "拉玛兰迪的杰作");
                assert_eq!(focus.weapon_type.as_ref().unwrap().actual, "连枷");
                assert!(!focus.weapon_type.as_ref().unwrap().matched());
                assert!(equipped.weapon_type.as_ref().unwrap().matched());
                assert_eq!(focus.slot, "剑 · 重击威能");
                assert_eq!(equipped.traits.quality_bonus, Some(25));
                assert_eq!(
                    equipped.rolls.iter().map(|r| r.hundredths).collect::<Vec<_>>(),
                    [22_500, 3_100, 630]
                );
                assert_eq!(
                    focus.rolls.iter().map(|r| r.hundredths).collect::<Vec<_>>(),
                    [16_000, 1_800]
                );
                assert_eq!(focus.target_index, equipped.target_index);
                assert_eq!((focus.stats.len(), equipped.stats.len()), (2, 3));
                assert_eq!((focus.total, equipped.total), (5, 5));
                assert!(focus.rows.iter().all(|r| r.y + r.h < 665));
                assert_eq!(details, [
                    "词条变化 · 焦点相比已装", "减少 65  点力量",
                    "减少 13 个百分点  暴击伤害增倍", "减少 6.3 个百分点  暴击几率",
                ]);
                // Both one-handed plans target swords. These are card
                // readings, not evidence of which hand is equipped.
                for (slot, index) in [("6", focus.target_index), ("13", focus.choices[1])] {
                    let (source, item) = build.variants[selection.variant].gear_source(index).unwrap();
                    assert_eq!(source, slot);
                    assert_eq!(item["itemType"], "Sword");
                    for (key, value) in [
                        ("X2_CoreStat_Strength_Greater", 180.),
                        ("S04_CritDamage", 0.25),
                        ("Tempered_Generic_CritChance_BarbRogue_Tier3", 0.025),
                    ] {
                        let row = item["mods"].as_array().unwrap().iter().find(|m| m["name"] == key).unwrap();
                        assert_eq!(row["value"].as_f64(), Some(value));
                    }
                }
                assert!(scanner.cycle_comparison());
                let [Some(other), Some(peer)] = scanner.views() else { panic!("pair lost") };
                assert_eq!(other.slot, "剑 · 元素命运之威能");
                assert_eq!(compare(other, peer), details);
                assert_eq!(scanner.scans_started(), 2);
                // Revoke on the next frame even if just the delta line has changed.
                for y in 482..513 {
                    for x in 1292..1362 { image.get_pixel_mut(x, y).0 = [0, 0, 0, 255]; }
                }
                scanner.update(image.as_raw(), (2560, 1440), targets, true, 1783, true, None);
                assert!(scanner.views()[0].is_none());
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(8), "{:?}", scanner.issue());
            std::thread::sleep(Duration::from_millis(30));
        }
    }
}
