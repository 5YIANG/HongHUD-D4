//! Match the runeword printed on one equipment card. An offering ratio,
//! a printed repeat count, and a cooldown have different sources.
use super::{gear_sockets::Rune, BuildData};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RuneKind {
    Pair,
    Condition,
    Effect,
    Overflow,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct RuneEvidence {
    pub rows: Vec<(usize, RuneKind)>,
    pub matched: [bool; 2],
    pub details: Vec<String>,
}

#[derive(Debug)]
struct Part {
    id: u32,
    name: String,
    word: String,
    offering: u32,
    condition: Option<String>,
}

#[derive(Debug)]
pub(crate) struct RuneTarget {
    conditions: Vec<Part>,
    effects: Vec<Part>,
    wanted: [u32; 2],
    names: [String; 2],
    effect: Option<String>,
    overflow: Option<String>,
    cooldown: Option<String>,
}

fn compact(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && *c != '。')
        .map(|c| match c {
            '（' => '(',
            '）' => ')',
            '／' => '/',
            '：' => ':',
            '，' => ',',
            '％' => '%',
            '＋' => '+',
            '－' | '–' | '—' => '-',
            c => c,
        })
        .collect()
}

fn plain(mut s: &str) -> Option<String> {
    let mut body = String::new();
    while let Some((before, rest)) = s.split_once('{') {
        let (tag, tail) = rest.split_once('}')?;
        if !tag.starts_with("c_") && !matches!(tag, "/c" | "u" | "/u") {
            return None;
        }
        body.push_str(before);
        s = tail;
    }
    body.push_str(s);
    let text = compact(&body);
    (!text.is_empty() && !text.contains('}')).then_some(text)
}

fn section(rune: &Rune, kind: &str) -> Option<String> {
    let mut rows = rune.affixes_desc.iter().filter(|a| a.kind == kind);
    let row = rows.next()?;
    if rows.next().is_some() {
        return None;
    }
    plain(&row.line)
}

fn positive(s: &str) -> Option<u32> {
    if s.starts_with('0') || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

impl BuildData {
    // Cache once per selected equipment target, never reparse source JSON
    // or the rune descriptions on the capture path.
    pub(crate) fn rune_target(&self, variant: usize, target: usize) -> Option<RuneTarget> {
        let pair = self.gear_sockets(variant, target)?.pair?;
        let mut conditions = Vec::new();
        let mut effects = Vec::new();
        for rune in self.rune_catalog() {
            let is_condition = rune.kind == "ConditionRune";
            let part = Part {
                id: rune.id,
                name: compact(&rune.name),
                word: compact(if is_condition { &rune.prefix } else { &rune.suffix }),
                offering: rune.value,
                condition: if is_condition { section(rune, "condition") } else { None },
            };
            if is_condition {
                conditions.push(part);
            } else {
                effects.push(part);
            }
        }
        let mut effect = section(pair.effect, "effect");
        let overflow = effect.as_mut().and_then(|body| {
            let at = body.find("(溢出:")?;
            Some(body.split_off(at))
        });
        let mut cooldowns = pair
            .effect
            .affixes_desc
            .iter()
            .filter(|a| a.kind == "affix")
            .filter_map(|a| plain(&a.line))
            .filter_map(|s| positive(s.strip_prefix("冷却时间:")?.strip_suffix('秒')?));
        let cooldown = cooldowns.next().filter(|_| cooldowns.next().is_none()).map(|n| format!("冷却{n}秒"));
        Some(RuneTarget {
            conditions,
            effects,
            wanted: [pair.condition.id, pair.effect.id],
            names: [pair.condition.name.clone(), pair.effect.name.clone()],
            effect,
            overflow,
            cooldown,
        })
    }
}

// Look for a complete, contiguous section, with no jumping over prose.
// Only concatenation of body lines is allowed. Never join title fragments.
fn span<T>(lines: &[String], start: usize, read: impl Fn(&str) -> Option<T>) -> Option<(usize, T)> {
    let mut body = String::new();
    for (i, line) in lines.iter().enumerate().skip(start).take(8) {
        if line.is_empty() {
            break;
        }
        body.push_str(line);
        if let Some(t) = read(&body) {
            return Some((i + 1, t));
        }
    }
    None
}

fn repeats(s: &str) -> Option<u32> {
    // A colon can separate the complete count from the next clause.
    let count = s.strip_suffix(':').unwrap_or(s);
    positive(count.strip_prefix('(')?.strip_suffix("次)")?)
}

// A multi-stack tooltip can display a different percentage from the
// uncombined catalog. Require its complete surrounding clause, duration,
// maximum and overflow explanation. Do not derive a value from offerings.
fn variable_percent<'a>(base: &'a str, observed: &str) -> Option<&'a str> {
    let (prefix, after) = base.split_once("提高")?;
    let (value, suffix) = after.split_once('%')?;
    if suffix.is_empty() {
        return None;
    }
    let actual =
        observed.strip_prefix(prefix)?.strip_prefix("提高")?.strip_suffix(suffix)?.strip_suffix('%')?;
    positive(value)?;
    positive(actual)?;
    Some(value)
}

// An extended duration changes only the positive seconds. The complete
// increase and cap must still be present, and the caller checks overflow.
fn extended_duration(base: &str, observed: &str) -> Option<u32> {
    let (prefix, rest) = base.split_once(",持续")?;
    let (seconds, suffix) = rest.split_once("秒,最多可提高")?;
    let original = positive(seconds)?;
    let actual = observed
        .strip_prefix(prefix)?
        .strip_prefix(",持续")?
        .strip_suffix(suffix)?
        .strip_suffix("秒,最多可提高")?;
    (prefix.ends_with('%') && suffix.ends_with('%') && positive(actual)? > original)
        .then_some(original)
}

impl RuneTarget {
    fn identify(&self, text: &str) -> Option<(&Part, &Part)> {
        let (names, rest) = text.split_once('(')?;
        let (offerings, words) = rest.split_once(")-")?;
        let (gives, costs) = offerings.split_once('/')?;
        let (gives, costs) = (positive(gives)?, positive(costs)?);
        let mut found = None;
        for a in &self.conditions {
            if a.offering != gives {
                continue;
            }
            let (Some(name), Some(word)) = (names.strip_prefix(&a.name), words.strip_prefix(&a.word)) else {
                continue;
            };
            for b in &self.effects {
                if b.offering == costs && b.name == name && b.word == word {
                    if found.is_some() {
                        return None;
                    }
                    found = Some((a, b));
                }
            }
        }
        found
    }

    pub(crate) fn goal(&self) -> String {
        format!("目标符文 {} + {}", self.names[0], self.names[1])
    }

    pub(crate) fn inspect(&self, observed: &[&str]) -> RuneEvidence {
        self.read(observed).unwrap_or_default()
    }

    fn read(&self, observed: &[&str]) -> Option<RuneEvidence> {
        let title_like = |s: &str| s.contains(['/', '／']) && s.contains(['(', '（']);
        if !observed.iter().any(|s| title_like(s)) {
            return None;
        }
        let before_footer = observed
            .iter()
            .position(|s| {
                let joined;
                let s = if s.chars().any(char::is_whitespace) {
                    joined = compact(s);
                    joined.as_str()
                } else {
                    *s
                };
                ["装备时损失", "装备时失去", "需要等级", "空插槽", "出售价格", "账号绑定", "耐久度"]
                    .iter()
                    .any(|end| s.contains(end))
            })
            .unwrap_or(observed.len());
        let text = &observed[..before_footer];
        let mut headings = text.iter().enumerate().filter(|(_, s)| title_like(s));
        let (i, title) = headings.next()?;
        if headings.next().is_some() {
            return None;
        }
        let (condition, effect) = self.identify(&compact(title))?;
        let matched = [condition.id == self.wanted[0], effect.id == self.wanted[1]];
        let mut out = RuneEvidence { matched, ..Default::default() };
        let names = format!("{} + {}", condition.name, effect.name);
        if matched == [true, true] {
            out.rows.push((i, RuneKind::Pair));
            out.details.push(format!("符文 {names} · 供品 {}/{}", condition.offering, effect.offering));
        } else {
            out.details.push(self.goal());
            out.details.push(format!("实读 {names} · 命中 {}/2", matched.iter().filter(|&&b| b).count()));
        }
        if matched == [false, false] {
            return Some(out);
        }
        let lines: Vec<_> = text[i + 1..].iter().take(16).map(|s| compact(s)).collect();
        let Some(trigger) = &condition.condition else { return Some(out) };
        let Some((mut end, mut times)) = span(&lines, 0, |body| {
            let suffix = body.strip_prefix(trigger)?;
            if suffix.is_empty() {
                Some(None)
            } else {
                repeats(suffix).map(Some)
            }
        }) else {
            return Some(out);
        };
        if times.is_none() {
            times = lines.get(end).and_then(|s| repeats(s));
            if times.is_some() {
                end += 1;
            }
        }
        if matched[0] {
            out.rows.extend((0..end).map(|n| (i + 1 + n, RuneKind::Condition)));
            let count = times.map(|n| format!("（{n}次）")).unwrap_or_default();
            out.details.push(format!("条件 {}{count}", trigger.replace(',', "，")));
        }
        if !matched[1] {
            return Some(out);
        }
        let Some(base) = self.effect.as_deref() else { return Some(out) };
        let overflow = self.overflow.as_deref();
        let Some((body_end, (reading, amount))) = span(&lines, end, |body| {
            if body == base {
                return Some((body.to_owned(), None));
            }
            let note = match overflow? {
                "(溢出:获得多层效果)" => format!("基础 {}%", variable_percent(base, body)?),
                "(溢出:增加持续时间)" => format!("基础持续{}秒", extended_duration(base, body)?),
                _ => return None,
            };
            Some((body.to_owned(), Some(note)))
        }) else {
            return Some(out);
        };
        let spill = overflow.and_then(|tail| span(&lines, body_end, |s| (s == tail).then_some(tail)));
        if amount.is_some() && spill.is_none() {
            return Some(out);
        }
        out.rows.extend((end..body_end).map(|n| (i + 1 + n, RuneKind::Effect)));
        out.details.push(format!("实读 {}", reading.replace(',', "，")));
        let mut note = amount.into_iter().collect::<Vec<_>>();
        if let Some(cooldown) = &self.cooldown {
            note.push(cooldown.clone());
        }
        if !note.is_empty() {
            out.details.push(format!("目录{}", note.join(" · ")));
        }
        if let Some((last, tail)) = spill {
            out.rows.extend((body_end..last).map(|n| (i + 1 + n, RuneKind::Overflow)));
            out.details.push(tail.trim_matches(['(', ')']).replace(':', " "));
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use RuneKind::*;
    // CPU OCR transcripts. These are two positions of the same WGC item.
    const LEFT: [&str; 8] = [
        "间增加100%。",
        "策尔加尔(300/25)- 倦怠精准",
        "施放 5个技能后会陷入3秒的疲惫",
        "状态。(1次)",
        "暴击几率提高24%,持续5秒,最",
        "多可提高10%。",
        "(溢出:获得多层效果)",
        "需要等级:65",
    ];
    const SINGLE: [&str; 7] = [
        "策尔加尔(300/25) -倦怠精准",
        "施放5个技能后会陷入3秒的疲惫",
        "状态。(1次)",
        "暴击几率提高24%,持续5秒,最",
        "多可提高10%。",
        "(溢出:获得多层效果)",
        "需要等级:65",
    ];
    // equipped-socket-sword-panel, original contiguous OCR rows.
    const SWORD: [&str; 6] = [
        "莫尼夸(100/50)-轻盈疾行如风",
        "施放 2个机动或骇术技能。(1",
        "次):",
        "移动速度提高10%,持续10 秒,最",
        "多可提高50%。",
        "(溢出:增加持续时间)",
    ];
    const KINDS: [RuneKind; 6] = [Pair, Condition, Condition, Effect, Effect, Overflow];

    fn helm() -> RuneTarget {
        RuneTarget {
            conditions: vec![Part {
                id: 2060618,
                name: "策尔".into(),
                word: "倦怠".into(),
                offering: 300,
                condition: Some("施放5个技能后会陷入3秒的疲惫状态".into()),
            }],
            effects: vec![Part {
                id: 1969099,
                name: "加尔".into(),
                word: "精准".into(),
                offering: 25,
                condition: None,
            }],
            wanted: [2060618, 1969099],
            names: ["策尔".into(), "加尔".into()],
            effect: Some("暴击几率提高2%,持续5秒,最多可提高10%".into()),
            overflow: Some("(溢出:获得多层效果)".into()),
            cooldown: Some("冷却1秒".into()),
        }
    }

    #[test]
    fn separate_catalog_and_visible_values_on_the_two_helmet_views() {
        let target = helm();
        for (input, offset) in [(&LEFT[..], 1), (&SINGLE[..], 0)] {
            let evidence = target.inspect(input);
            assert_eq!(evidence.rows, (offset..).zip(KINDS).collect::<Vec<_>>());
            assert_eq!(evidence.matched, [true, true]);
            assert_eq!(
                evidence.details,
                [
                    "符文 策尔 + 加尔 · 供品 300/25",
                    "条件 施放5个技能后会陷入3秒的疲惫状态（1次）",
                    "实读 暴击几率提高24%，持续5秒，最多可提高10%",
                    "目录基础 2% · 冷却1秒",
                    "溢出 获得多层效果",
                ]
            );
        }
    }

    #[test]
    fn extended_time_needs_a_complete_trigger_unchanged_amount_cap_and_matching_overflow() {
        let target = RuneTarget {
            conditions: vec![Part {
                id: 2063887,
                name: "莫尼".into(),
                word: "轻盈".into(),
                offering: 100,
                condition: Some("施放2个机动或骇术技能".into()),
            }],
            effects: vec![Part {
                id: 2043182,
                name: "夸".into(),
                word: "疾行如风".into(),
                offering: 50,
                condition: None,
            }],
            wanted: [2063887, 2043182],
            names: ["莫尼".into(), "夸".into()],
            effect: Some("移动速度提高10%,持续5秒,最多可提高50%".into()),
            overflow: Some("(溢出:增加持续时间)".into()),
            cooldown: Some("冷却1秒".into()),
        };
        let reading = target.inspect(&SWORD);
        assert_eq!(reading.rows, (0..).zip(KINDS).collect::<Vec<_>>());
        assert_eq!(reading.details, [
            "符文 莫尼 + 夸 · 供品 100/50",
            "条件 施放2个机动或骇术技能（1次）",
            "实读 移动速度提高10%，持续10秒，最多可提高50%",
            "目录基础持续5秒 · 冷却1秒",
            "溢出 增加持续时间",
        ]);
        for bad in ["次:", "次)::", "次):其他", "", "次)（2次）:"] {
            let mut rows = SWORD;
            rows[2] = bad;
            assert_eq!(target.inspect(&rows).rows, [(0, Pair)], "{bad}");
        }
        for (i, bad) in [
            (3, "移动速度提高20%,持续10秒,最"),
            (3, "移动速度提高10%,持续4秒,最"),
            (3, "移动速度提高10%,持续01秒,最"),
            (3, "移动速度提高10%,持续10,最"),
            (4, "多可提高60%。"),
            (5, "(溢出:获得多层效果)"),
            (5, ""),
        ] {
            let mut rows = SWORD;
            rows[i] = bad;
            let reading = target.inspect(&rows);
            assert_eq!(reading.rows, [(0, Pair), (1, Condition), (2, Condition)], "{bad}");
            assert_eq!(reading.details.len(), 2);
        }
    }

    #[test]
    fn no_pair_across_a_gap_reversed_title_or_loss_section() {
        let mut target = helm();
        for bad in [
            &SINGLE[1..],
            &["无惧威压符文小帽", "装备时损失属性:", "插槽(2)"],
            &["空插槽", SINGLE[0]],
            &["装 备 时 损 失 属 性", SINGLE[0]],
            &["需要等级:65", SINGLE[0]],
            &["装备时损失属性:", SINGLE[0]],
            &[SINGLE[0], SINGLE[0]],
            &["策尔加尔(300/25)", "-倦怠精准"],
            &["加尔策尔(25/300)-精准倦怠"],
            &["策尔加尔(300/26)-倦怠精准"],
            &["策尔加尔(300/25)-倦怠"],
        ] {
            assert_eq!(target.inspect(bad), RuneEvidence::default(), "{bad:?}");
        }
        for bad in ["暴击几率提高24%,持续6秒,最", "暴击几率提高24,持续5秒,最", "暴击几率提高%,持续5秒,最"]
        {
            let mut lines = SINGLE;
            lines[3] = bad;
            assert_eq!(target.inspect(&lines).rows, [(0, Pair), (1, Condition), (2, Condition)]);
        }
        // Without its overflow text the changed amount has insufficient evidence.
        assert_eq!(target.inspect(&SINGLE[..5]).rows, [(0, Pair), (1, Condition), (2, Condition)]);
        let mut gap = SINGLE;
        gap[1] = "";
        assert_eq!(target.inspect(&gap).rows, [(0, Pair)]);
        target.effects.push(Part {
            id: 9,
            name: "加尔".into(),
            word: "精准".into(),
            offering: 25,
            condition: None,
        });
        assert_eq!(target.inspect(&SINGLE), RuneEvidence::default());
    }

    #[test]
    #[ignore = "requires public session exports in D4_IMPORT_EXPORT"]
    fn all_selected_rune_pairs_and_partial_matches() {
        let root = std::env::var_os("D4_IMPORT_EXPORT").unwrap();
        let mut counts = [0usize; 6];
        let mut sword = [0usize; 4];
        let mut unique = std::collections::HashSet::new();
        for entry in std::fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let mut raw: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            let i = raw["variant"].as_u64().unwrap() as usize;
            let b = serde_json::from_value::<BuildData>(raw["build"].take()).unwrap().with_item_power();
            let variant = &b.variants[i];
            counts[0] += 1;
            for j in 0..variant.gear_affixes.len() {
                let (slot, _) = variant.gear_source(j).unwrap();
                let target = b.rune_target(i, j);
                counts[1] += 1;
                if slot == "0" && b.bd == "25I3" && matches!(i + 1, 7 | 8 | 10) {
                    assert!(target.is_none()); // Same runeword belongs to the pants.
                    counts[5] += 1;
                }
                let Some(pair) = b.gear_sockets(i, j).and_then(|s| s.pair) else {
                    assert!(target.is_none());
                    continue;
                };
                let target = target.unwrap();
                let (a, z) = (pair.condition, pair.effect);
                let synthetic =
                    format!("{}{}({}/{})-{}{}", a.name, z.name, a.value, z.value, a.prefix, z.suffix);
                assert_eq!(target.inspect(&[&synthetic]).rows, [(0, Pair)]);
                unique.insert((a.key.clone(), z.key.clone()));
                counts[2] += 1;
                // Decoder replay only. Hosts differ, so this tests the resolver
                // for each pair without claiming the sword occupies those slots.
                let reading = target.inspect(&SWORD);
                let moni = a.key == "Rune_Condition_OnStutterStep";
                let qua = z.key == "Rune_Effect_MobilityBuff";
                sword[2 * usize::from(moni) + usize::from(qua)] += 1;
                match (moni, qua) {
                    (true, true) => {
                        assert_eq!(reading.rows, (0..).zip(KINDS).collect::<Vec<_>>());
                        assert_eq!(reading.details[3], "目录基础持续5秒 · 冷却1秒");
                    }
                    (true, false) => assert_eq!(reading.rows, [(1, Condition), (2, Condition)]),
                    (false, true) => assert_eq!(reading.rows, [(3, Effect), (4, Effect), (5, Overflow)]),
                    (false, false) => assert!(reading.rows.is_empty()),
                }
                if slot != "0" {
                    continue;
                }
                let observed = target.inspect(&SINGLE);
                match (b.bd.as_str(), i + 1) {
                    ("25BM", 5 | 6) => {
                        assert_eq!(observed.rows, (0..).zip(KINDS).collect::<Vec<_>>());
                        assert_eq!(observed.details, helm().inspect(&SINGLE).details);
                        counts[3] += 1;
                    }
                    ("25BM", 3 | 4) => {
                        assert_eq!(observed.matched, [true, false]);
                        assert_eq!(observed.rows, [(1, Condition), (2, Condition)]);
                        counts[4] += 1;
                    }
                    ("25Cq", 5) => {
                        assert_eq!(observed.matched, [false, true]);
                        assert_eq!(observed.rows, [(3, Effect), (4, Effect), (5, Overflow)]);
                        counts[4] += 1;
                    }
                    ("25Cq", 4) => {
                        assert_eq!(observed.matched, [false, false]);
                        assert!(observed.rows.is_empty());
                    }
                    _ => {}
                }
            }
        }
        println!(
            "sessions, hosts, pairs, confirmed, partial, wrong host {counts:?}, unique {}",
            unique.len()
        );
        assert_eq!(counts, [55, 530, 93, 2, 3, 3]);
        assert_eq!(unique.len(), 41);
        assert_eq!(sword, [73, 8, 10, 2]);
    }
}
