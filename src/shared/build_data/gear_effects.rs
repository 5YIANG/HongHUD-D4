//! Catalog effects are targets. Only a complete effect visible on this card
//! can supply a reading. A set requirement is never the player's active count.
use super::BuildData;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EffectKind {
    Primary,
    Transfigured,
    Seal,
    SetCount,
    Legacy,
}

#[derive(Debug, Clone)]
pub(crate) struct Effect {
    sno: u32,
    pub key: String,
    pub name: String,
    rule: Rule,
    cost: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct ItemSet {
    id: u32,
    pub name: String,
}

#[derive(Debug, Clone)]
pub(crate) struct Extra {
    pub kind: EffectKind,
    pub set_key: String,
    pub required: Option<u32>,
    label: String,
    rule: Rule,
}

#[derive(Default, Debug, Clone)]
pub(super) struct Catalog {
    aspect: HashMap<String, Effect>,
    unique: HashMap<String, (Effect, Value)>,
    extra: HashMap<String, Extra>,
    sets: HashMap<String, ItemSet>,
    legacy: HashMap<String, Effect>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Effects<'a> {
    upgraded: Option<(u32, u32)>,
    pub primary: Option<&'a Effect>,
    pub transfigured: Option<&'a Effect>,
    pub extra: Option<&'a Extra>,
    pub set: Option<&'a ItemSet>,
    pub legacy: Option<&'a Effect>,
}

#[derive(Debug, Clone)]
pub(crate) struct Plan {
    upgraded: Option<(u32, u32)>,
    primary: Option<Effect>,
    transfigured: Option<Effect>,
    extra: Option<Extra>,
    set: Option<ItemSet>,
    legacy: Option<Effect>,
}

impl From<Effects<'_>> for Plan {
    fn from(e: Effects<'_>) -> Self {
        Self {
            upgraded: e.upgraded,
            primary: e.primary.cloned(), transfigured: e.transfigured.cloned(),
            extra: e.extra.cloned(), set: e.set.cloned(), legacy: e.legacy.cloned(),
        }
    }
}

impl Plan {
    pub(crate) fn effects(&self) -> Effects<'_> {
        Effects {
            upgraded: self.upgraded,
            primary: self.primary.as_ref(), transfigured: self.transfigured.as_ref(),
            extra: self.extra.as_ref(), set: self.set.as_ref(), legacy: self.legacy.as_ref(),
        }
    }
}

impl Catalog {
    // The planner overloads "key" for two different SNO groups. Resolve the
    // reference once, and leave ambiguous legacy records unbound.
    pub(super) fn resolve_v1(&self, item: &mut super::equipment::Item, raw: &Value) {
        use super::equipment::{affix_sno, item_definition, item_type};
        let aspect = |key: &str| {
            let effect = self.aspect.get(key)?;
            let name = key.strip_prefix("Affix_").unwrap_or(key);
            affix_sno(name).is_none_or(|id| id == effect.sno).then_some(effect)
        };
        item.sno_transfigured_affix = raw["transfiguredAspect"].as_str()
            .and_then(aspect).map(|e| e.sno);
        let Some(key) = raw["key"].as_str() else { return };
        let kind = raw["type"].as_str();
        if kind == Some("legendary") || (kind.is_none() && !self.unique.contains_key(key)) {
            item.sno_affix = aspect(key)
                .filter(|e| e.key == key && e.name == item.name).map(|e| e.sno);
        } else if kind == Some("uniqueItem") || (kind.is_none() && !self.aspect.contains_key(key)) {
            let Some((effect, row)) = self.unique.get(key) else { return };
            let Some(ty) = item.sno_item_type.filter(|_| text(&raw["itemType"]).is_some()) else { return };
            let expected = text(&row["equipType"]).and_then(item_type);
            if effect.key == key && effect.name == item.name && expected.map(|t| t.sno) == Some(ty) {
                if let Some(def) = item_definition(key) {
                    if def.sno != effect.sno { return; }
                    // A planner may group several client subtypes under Focus.
                    item.sno_item_type = Some(def.sno_item_type);
                }
                item.sno_item = Some(effect.sno);
            }
        }
    }
}

impl BuildData {
    pub(crate) fn unique_item(&self, key: &str) -> Option<&Value> {
        self.gear_effects.unique.get(key).map(|(_, raw)| raw)
    }

    pub(crate) fn gear_effects(&self, variant: usize, target: usize) -> Option<Effects<'_>> {
        let v = self.variants.get(variant)?;
        let item = v.equipment(target)?;
        let (_, raw) = v.gear_source(target)?;
        let c = &self.gear_effects;
        let primary = raw["key"].as_str().and_then(|key| {
            if let Some(sno) = item.sno_item {
                c.unique.get(key).map(|(e, _)| e).filter(|e| e.sno == sno)
            } else {
                c.aspect.get(key).filter(|e| Some(e.sno) == item.sno_affix)
            }
        });
        // Only explicit conversions qualify, never native mythics.
        let upgraded = primary.filter(|_| raw["type"] == "uniqueItem" && raw["mythic"] == true)
            .and_then(|e| upgraded_bounds(&e.rule, self.unique_item(&e.key)?));
        let transfigured = raw["transfiguredAspect"].as_str().and_then(|key| c.aspect.get(key))
            .filter(|e| Some(e.sno) == item.sno_transfigured_affix);
        let key = raw["horadric"]["key"].as_str();
        let extra = key.and_then(|key| c.extra.get(key));
        let set = extra.and_then(|e| c.sets.get(&e.set_key));
        let legacy = key.and_then(|k| c.legacy.get(k)).filter(|_| extra.is_none());
        (primary.is_some() || transfigured.is_some() || extra.is_some() || legacy.is_some())
            .then_some(Effects { upgraded, primary, transfigured, extra, set, legacy })
    }
}

fn positive(value: &Value) -> Option<u32> {
    u32::try_from(value.as_u64()?).ok().filter(|&v| v != 0)
}

fn text(value: &Value) -> Option<&str> {
    value.as_str().map(str::trim).filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
}

fn records<T>(map: &Value, parse: impl Fn(&Value) -> Option<T>) -> HashMap<String, T> {
    map.as_object().into_iter().flatten().filter_map(|(key, row)| {
        if key.is_empty() || row["key"].as_str()? != key { return None; }
        positive(&row["id"])?;
        Some((key.clone(), parse(row)?))
    }).collect()
}

// Decode each catalog once. A malformed option or a legacy cache must not
// invalidate the whole plan, or the independent effects of another slot.
pub(super) fn read_catalog<'de, D: Deserializer<'de>>(de: D) -> Result<Catalog, D::Error> {
    let raw = Value::deserialize(de)?;
    let sets = raw["itemSets"].as_object().into_iter().flatten().filter_map(|(key, row)| {
        let bonuses = row["bonuses"].as_array()?;
        if bonuses.is_empty() || bonuses.iter().any(|b| {
            positive(&b["required"]).is_none() || text(&b["affix"]).is_none()
                || !b["affixesDesc"].as_array().is_some_and(|a| !a.is_empty() && a.iter().all(Value::is_string))
        }) { return None; }
        Some((key.clone(), ItemSet { id: positive(&row["id"])?, name: text(&row["name"])?.into() }))
    }).collect::<HashMap<_,_>>();
    let aspect = records(&raw["aspect"], |r| Effect::new(r, r["affixesDesc"].as_str()?));
    let unique = records(&raw["uniqueItem"], |r| {
        // Implicit stats such as resource cost are ordinary rows, not the unique effect.
        let descriptions = r["affixesDesc"].as_array()?;
        if !descriptions.iter().all(Value::is_string) { return None; }
        let body = descriptions.iter().filter_map(Value::as_str)
            .filter(|s| s.starts_with("{c_unique}") || s.starts_with("{c_mythic}"))
            .collect::<Vec<_>>().join(" ");
        Some((Effect::new(r, &body)?, r.clone()))
    });
    let extra = records(&raw["horadric"], |r| Extra::new(r, &sets));
    let legacy = records(&raw["horadricPower"], |r| {
        let lines = r["desc"].as_array().or_else(|| r["affixesDesc"].as_array())?;
        let body = lines.iter().map(Value::as_str).collect::<Option<Vec<_>>>()?.join(" ");
        Effect::new(r, &body)
    });
    Ok(Catalog { aspect, unique, extra, sets, legacy })
}

impl Effect {
    fn new(row: &Value, body: &str) -> Option<Self> {
        let plain = untag(body)?;
        // A short fixed drawback can be shown intact. Do not truncate a
        // longer condition, or turn a second variable roll into a constant.
        let cost = plain.split_once('但').map(|(_, s)| s.trim_end_matches('。'))
            .filter(|s| s.contains("冷却时间增加") && !s.contains('[') && s.chars().count() <= 17)
            .map(String::from);
        Some(Self {
            sno: positive(&row["id"])?,
            key: text(&row["key"])?.into(), name: text(&row["name"])?.into(),
            rule: Rule::compile(&plain)?, cost,
        })
    }
}

impl Extra {
    fn new(r: &Value, sets: &HashMap<String, ItemSet>) -> Option<Self> {
        let set_key = text(&r["setKey"])?;
        let set = sets.get(set_key)?;
        let plain = untag(r["descTpl"].as_str()?)?;
        let tail = plain.strip_prefix(&set.name)?;
        let attrs = r["attributes"].as_array()?;
        let slots = r["slots"].as_array()?;
        let attr = attrs.first()?;
        let (kind, required, label, rule) = match r["kind"].as_str()? {
            "seal" => {
                let cond = &r["condition"];
                if positive(&cond["id"])? != 829 || positive(&cond["param"])? != set.id
                    || text(&cond["setKey"])? != set_key || slots.len() != 1
                    || slots[0]["attribute"].as_u64()? != 0 || attrs.len() != 1 {
                    return None;
                }
                let suffix = slots[0]["suffix"].as_str()?;
                if !matches!(suffix, "%" | "%x" | "x%" | "") { return None; }
                // Only the on-screen value can fill the slot. In particular,
                // source rolls[0] is not a percentage.
                let (prefix, label) = tail.split_once('¤')?;
                if normalized(prefix) != "+" || label.trim().is_empty() || label.contains('¤') {
                    return None;
                }
                let unit = match suffix { "%x" => "%[x]", "x%" => "[x]%", s => s };
                let mut rule = Rule::compile(&plain.replace('¤', &format!("¤{unit}")))?;
                rule.seal_ranges = Some(seal_ranges(attr, &slots[0], unit));
                (EffectKind::Seal, Some(positive(&cond["value"])?), label.trim().to_owned(), rule)
            }
            "setCount" => {
                let value = positive(&attr["value"])?;
                if !slots.is_empty() || attrs.len() != 1 || positive(&attr["id"])? != 829
                    || positive(&attr["param"])? != set.id || normalized(tail) != format!("的套装计数+{value}") {
                    return None;
                }
                (EffectKind::SetCount, None, format!("计数 +{value}"), Rule::compile(&plain)?)
            }
            _ => return None,
        };
        Some(Self { kind, set_key: set_key.into(), required, label, rule })
    }
}

// Validate a displayed interval against an intact pair from one catalog
// tier. Never infer the roll, the active tier, or the player's set count.
fn seal_ranges(attr: &Value, slot: &Value, unit: &str) -> Vec<String> {
    let mut result = Vec::new();
    let Some(precision @ 0..=1) = slot["precision"].as_u64() else { return result };
    let precision = precision as usize;
    let (scale, suffix) = if unit.contains('%') { (100, "%") } else { (1, "") };
    if slot["multiplier"].as_u64() != Some(scale) { return result; }
    for row in attr["ranges"].as_array().into_iter().flatten() {
        let Some(tier) = row.as_array().filter(|a| a.len() == 5 && positive(&a[0]).is_some()) else { continue };
        for pair in tier[1..].chunks_exact(2) {
            let (Some(lo), Some(hi)) = (pair[0].as_f64(), pair[1].as_f64()) else { continue };
            if lo >= 0. && hi >= lo {
                let (lo, hi) = (lo * scale as f64, hi * scale as f64);
                result.push(format!("[{lo:.precision$}-{hi:.precision$}]{suffix}"));
            }
        }
    }
    result
}

// Preserve fixed numbers and signs. Only bracketed min/max spans from the
// catalog and an explicit seal placeholder may consume variable numbers.
fn untag(mut text: &str) -> Option<String> {
    let mut out = String::new();
    while let Some((before, rest)) = text.split_once('{') {
        let (tag, after) = rest.split_once('}')?;
        out.push_str(before);
        match tag {
            "h0" => out.push('¤'),
            "u" | "/u" | "b" | "/b" | "i" | "/i" | "/c" => (),
            _ if tag.starts_with("c_") || tag.starts_with("icon:") => (),
            _ => return None,
        }
        text = after;
    }
    out.push_str(text);
    Some(out)
}

fn normalized(text: &str) -> String {
    text.chars().filter_map(|c| match c {
        '％' => Some('%'), '＋' => Some('+'), '－' | '–' => Some('-'),
        '×' | 'X' => Some('x'), '【' | '［' => Some('['), '】' | '］' => Some(']'),
        '%' | '+' | '-' | '.' | '[' | ']' | '¤' => Some(c),
        _ if c.is_alphanumeric() => Some(c), _ => None,
    }).collect::<String>().replace("[+]", "⊕").replace("[x]", "⊗")
}

fn number(s: &str) -> bool {
    !s.is_empty() && s.as_bytes()[0].is_ascii_digit()
        && s.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && !s.ends_with('.') && s.parse::<f64>().is_ok_and(f64::is_finite)
}

fn interval(s: &str) -> Option<(&str, &str)> {
    let (a, b) = s.split_once('-')?;
    (number(a) && number(b)).then_some((a, b))
}

#[derive(Clone, Copy)]
enum RollContext { Normal, TwoHanded, Upgraded(u32, u32) }

// Validate the two printed endpoints at source precision. The planner
// scales a converted unique's upper bound by 1.3. For the observed
// hundredth-precision roll, both ends must independently agree with that
// ratio, rounded half up. Never use this result as an observed roll.
fn upgraded_bounds(rule: &Rule, row: &Value) -> Option<(u32, u32)> {
    fn scale(s: &str) -> Option<u32> {
        let (whole, fraction) = s.split_once('.')?;
        if fraction.len() != 2 { return None; }
        let units = whole.parse::<u32>().ok()?.checked_mul(100)?
            .checked_add(fraction.parse().ok()?)?;
        Some(units.checked_mul(13)?.checked_add(5)? / 10)
    }
    if row["isMythic"] != false || !row["affixesDesc"].as_array()?.iter()
        .filter_map(Value::as_str).any(|s| s.starts_with("{c_unique}") && s.contains("{c_random}"))
        || rule.intervals.len() != 1 || rule.parts.len() != 2 || !rule.parts[1].starts_with("%⊗") {
        return None;
    }
    let (lo, hi) = interval(rule.intervals[0].strip_prefix('[')?.strip_suffix("]%")?)?;
    let (lo, hi) = (scale(lo)?, scale(hi)?);
    (lo < hi).then_some((lo, hi))
}

#[derive(Clone, Debug)]
struct Rule {
    parts: Vec<String>,
    range: Option<String>,
    // Optional literal intervals shown in advanced tooltips, one per roll.
    intervals: Vec<String>,
    seal_ranges: Option<Vec<String>>,
}

struct Reading {
    rows: Vec<usize>,
    value: Option<String>,
}

// A tooltip can omit the planner's [+] and [x] annotations. Accept an
// absent marker, but never a different explicit marker at that position.
fn consume<'a>(mut body: &'a str, mut part: &str) -> Option<&'a str> {
    while let Some(i) = part.find(['⊕', '⊗']) {
        body = body.strip_prefix(&part[..i])?;
        let token = part[i..].chars().next()?;
        body = body.strip_prefix(token).unwrap_or(body);
        part = &part[i + token.len_utf8()..];
    }
    body.strip_prefix(part)
}

impl Rule {
    fn compile(text: &str) -> Option<Self> {
        let s = normalized(text);
        if s.is_empty() { return None; }
        let mut rest = s.as_str();
        let mut pattern = String::new();
        let mut range = None;
        let mut intervals = Vec::new();
        while let Some((prefix, after)) = rest.split_once('[') {
            let (inside, tail) = after.split_once(']')?;
            pattern.push_str(prefix);
            if let Some((lo, hi)) = interval(inside) {
                let unit = if tail.starts_with('%') { "%" } else { "" };
                range.get_or_insert_with(|| format!("{lo}–{hi}{unit}"));
                intervals.push(format!("[{lo}-{hi}]{unit}"));
                pattern.push('¤');
            } else {
                pattern.push_str(inside);
            }
            rest = tail;
        }
        pattern.push_str(rest);
        let parts = pattern.split('¤').map(String::from).collect();
        Some(Self { parts, range, intervals, seal_ranges: None })
    }

    fn matches(&self, body: &str, context: RollContext) -> Option<Option<String>> {
        let mut rest = consume(body, &self.parts[0])?;
        let mut reading = None;
        for (i, part) in self.parts[1..].iter().enumerate() {
            let n = rest.bytes().take_while(|c| c.is_ascii_digit() || *c == b'.').count();
            let digits = &rest[..n];
            if !number(digits) { return None; }
            // Consume the measured value and its own unit first. A visible
            // interval can never supply a missing value, sign or percentage.
            let unit = part.find(|c| !matches!(c, '%' | '⊕' | '⊗')).unwrap_or(part.len());
            let (suffix, literal) = part.split_at(unit);
            let upgraded = matches!(context, RollContext::Upgraded(..));
            if upgraded && (!rest[n..].starts_with("%⊗[")
                || !digits.split_once('.').is_some_and(|(_, s)| s.len() == 2)) {
                return None;
            }
            if self.seal_ranges.is_some() {
                // A seal's multiplicative suffix distinguishes it from
                // other stats bearing the very same set name.
                rest = rest[n..].strip_prefix(suffix)?;
                reading = Some(format!("{digits}{}", suffix.replace('⊗', "[x]")));
            } else {
                if reading.is_none() {
                    let unit = if suffix.contains('%') { "%" } else { "" };
                    reading = Some(format!("{digits}{unit}"));
                }
                rest = consume(&rest[n..], suffix)?;
            }
            if rest.starts_with('[') {
                let printed = match &self.seal_ranges {
                    Some(ranges) => ranges.iter().find(|s| rest.starts_with(s.as_str()))?.as_str(),
                    None => {
                        let base = self.intervals.get(i)?;
                        if rest.starts_with(base.as_str()) && !upgraded {
                            base.as_str()
                        } else {
                            // Require both printed endpoints. Never scale the
                            // roll or infer a missing interval from the weapon.
                            if self.intervals.len() != 1 || suffix != "%⊗" {
                                return None;
                            }
                            let (lo, hi) = interval(base.strip_prefix('[')?.strip_suffix("]%")?)?;
                            let scaled = match context {
                                RollContext::Normal => return None,
                                RollContext::TwoHanded => format!("[{}-{}]%",
                                    lo.parse::<f64>().ok()? * 2., hi.parse::<f64>().ok()? * 2.),
                                RollContext::Upgraded(a, b) => format!("[{}.{:02}-{}.{:02}]%",
                                    a / 100, a % 100, b / 100, b % 100),
                            };
                            let printed = rest.get(..scaled.len()).filter(|s| *s == scaled)?;
                            reading = Some(format!("{digits}%  卡面 {printed}"));
                            printed
                        }
                    }
                };
                rest = rest.strip_prefix(printed)?;
                let (lo, hi) = interval(printed.strip_prefix('[')?.split_once(']')?.0)?;
                let actual = digits.parse::<f64>().ok()?;
                if actual < lo.parse::<f64>().ok()? || actual > hi.parse::<f64>().ok()? { return None; }
            }
            rest = consume(rest, literal)?;
        }
        rest.is_empty().then_some(reading)
    }

    fn find(&self, lines: &[(usize, String)], context: RollContext) -> Option<Reading> {
        // Full literal evidence across consecutive OCR rows, not keywords
        // shared by a base stat, an implicit affix and a legendary effect.
        let prefix = self.parts[0].split(['⊕', '⊗']).next()?;
        if self.parts.iter().flat_map(|p| p.chars()).filter(|c| c.is_alphabetic()).take(6).count() < 6 {
            return None;
        }
        let mut found = None;
        for (i, (_, line)) in lines.iter().enumerate() {
            let first = line.strip_prefix("已刻印").unwrap_or(line);
            if first.is_empty() || !(first.starts_with(prefix) || prefix.starts_with(first)) {
                continue;
            }
            let mut body = first.to_owned();
            for (j, (_, next)) in lines.iter().enumerate().skip(i) {
                if j != i {
                    if next.is_empty() { break; }
                    // OCR sometimes drops the dash precisely at the wrap.
                    // Never split an unbroken number or invent an endpoint.
                    // matches() still requires both literal catalog bounds.
                    if next.starts_with(|c: char| c.is_ascii_digit())
                        && body.rsplit_once('[').is_some_and(|(_, lo)| number(lo)) {
                        body.push('-');
                    }
                    body.push_str(next);
                }
                if !body.starts_with(prefix) && !prefix.starts_with(&body) { break; }
                if let Some(value) = self.matches(&body, context) {
                    // A break before 减免 must not turn 伤害减免 into 伤害.
                    if self.seal_ranges.is_some() && body.ends_with("伤害")
                        && lines.get(j + 1).is_some_and(|(_, s)| s.starts_with("减免")) {
                        break;
                    }
                    if found.is_some() { return None; }
                    let rows = lines[i..=j].iter().map(|r| r.0).collect();
                    found = Some(Reading { rows, value });
                    break;
                }
            }
        }
        found
    }
}

impl Effects<'_> {
    pub(crate) fn requires_mythic_weapon(&self) -> bool {
        self.upgraded.is_some()
    }

    fn readings(&self, observed: &[&str], two_handed: bool) -> Vec<(EffectKind, Reading)> {
        // A detached star is a separate box inside a wrapped effect.
        // Keep original OCR indices and never paint the icon or skip prose.
        let lines: Vec<_> = observed.iter().enumerate()
            .filter(|(_, s)| s.trim() != "★")
            .map(|(i,s)| (i, normalized(s)))
            .take_while(|(_,s)| !["装备时损失", "装备时失去", "需要等级", "耐久度", "出售价格"]
                .iter().any(|w| s.contains(w))).collect();
        let mut hits = Vec::new();
        for (kind, effect) in [(EffectKind::Primary, self.primary),
            (EffectKind::Transfigured, self.transfigured), (EffectKind::Legacy, self.legacy)] {
            let context = match (kind, self.upgraded) {
                (EffectKind::Primary, Some((a, b))) => RollContext::Upgraded(a, b),
                (EffectKind::Primary, _) if two_handed => RollContext::TwoHanded,
                _ => RollContext::Normal,
            };
            if let Some(hit) = effect.and_then(|e| e.rule.find(&lines, context)) { hits.push((kind, hit)); }
        }
        if let Some(e) = self.extra {
            if let Some(hit) = e.rule.find(&lines, RollContext::Normal) { hits.push((e.kind, hit)); }
        }
        // Shared text cannot prove which of two requested effects is present.
        let mut used = vec![0; observed.len()];
        for (_, r) in &hits { for &i in &r.rows { used[i] += 1; } }
        hits.retain(|(_, r)| r.rows.iter().all(|&i| used[i] == 1));
        hits
    }

    #[cfg(test)]
    fn evidence(&self, observed: &[&str]) -> Vec<(usize, EffectKind)> {
        self.inspect(observed, true, false).0
    }

    #[cfg(test)]
    fn detail_lines(&self, observed: &[&str]) -> Vec<String> {
        self.inspect(observed, true, false).1
    }

    pub(crate) fn inspect(&self, observed: &[&str], title_matches: bool, two_handed: bool)
        -> (Vec<(usize, EffectKind)>, Vec<String>)
    {
        let mut hits = self.readings(observed, two_handed);
        // A seal can match on a different item of the same slot, even
        // when the guide's main aspect or unique item does not match.
        hits.retain(|(kind, _)| *kind != EffectKind::Primary || title_matches);
        let mut rows: Vec<_> = hits.iter().flat_map(|&(kind, ref reading)| {
            reading.rows.iter().map(move |&i| (i, kind))
        }).collect();
        rows.sort_unstable_by_key(|r| r.0);
        (rows, self.details(&hits))
    }

    // Same component order and conditions as inspect, without OCR evidence.
    pub(crate) fn guide_details(&self) -> Vec<String> {
        self.details(&[])
    }

    fn details(&self, hits: &[(EffectKind, Reading)]) -> Vec<String> {
        let read = |kind| hits.iter().find(|h| h.0 == kind).map(|h| &h.1);
        let mut out = Vec::new();
        for (kind, effect, label) in [(EffectKind::Primary, self.primary, "目标"),
            (EffectKind::Transfigured, self.transfigured, "嬗变"), (EffectKind::Legacy, self.legacy, "附加")] {
            let Some(e) = effect else { continue };
            let range = e.rule.range.as_deref().unwrap_or_default();
            let prefix = if kind == EffectKind::Transfigured { "嬗变 " } else { "" };
            let line = match read(kind) {
                Some(Reading { value: Some(v), .. }) if !range.is_empty() =>
                    format!("{prefix}{} {v}  目录 {range}", e.name),
                Some(_) => format!("{prefix}已读 {}", e.name),
                None => format!("{label} {} {range}", e.name).trim_end().into(),
            };
            out.push(line);
            if kind == EffectKind::Primary && self.transfigured.is_none() {
                if let Some(cost) = &e.cost { out.push(format!("目录代价 {cost}")); }
            }
        }
        if let (Some(extra), Some(set)) = (self.extra, self.set) {
            let actual = read(extra.kind);
            if let Some(needed) = extra.required {
                out.push(format!("{} · 计数≥{needed} · 激活未知", set.name));
                out.push(match actual.and_then(|r| r.value.as_deref()) {
                    Some(v) => format!("实读 +{v} {}", extra.label),
                    None => format!("附加目标 {}", extra.label),
                });
            } else {
                let prefix = if actual.is_some() { "实读" } else { "目标" };
                out.push(format!("{prefix} {} {} · 激活未知", set.name, extra.label));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        json!({
            "bd":"demo","title":"demo","class":"Barbarian",
            "source":{"version":1,"revision":"1","catalogs":{},"issues":[]},
            "variants":[{"name":"a","totalPoints":0,"nodes":[],
                "gearAffixes":[{"slot":"头盔","name":"主宰的威能","labels":[],"unresolved":0}],
                "source":{"number":1,"gear":{"0":{
                    "type":"legendary","key":"A","name":"主宰的威能","mods":[],
                    "transfiguredAspect":"B","horadric":{"key":"seal","rolls":[1]}
                }}}
            }],
            "gearEffects":{
                "aspect":{
                    "A":{"id":1,"key":"A","name":"主宰的威能","affixesDesc":"你获得 {c_random}[100 - 150]%[+]{/c} 总护甲值，但{c_important}闪避{/c}的冷却时间增加 {c_number}100%{/c}。"},
                    "B":{"id":2,"key":"B","name":"引导之威能","affixesDesc":"引导技能期间，造成的伤害提高 {c_random}[50 - 70]%[x]{/c}。"}
                },
                "horadric":{"seal":{"id":3,"key":"seal","setKey":"S","kind":"seal",
                    "descTpl":"{c_set}赛斯切隆怒火{/c}: \r\n+{c_number}{h0}{/c} 怒气上限",
                    "condition":{"id":829,"param":4,"setKey":"S","value":2},
                    "attributes":[{"id":164,"ranges":[[800,0.054,0.11,0.108,0.22]]}],
                    "slots":[{"attribute":0,"suffix":"%"}]}},
                "itemSets":{"S":{"id":4,"name":"赛斯切隆怒火","bonuses":[{"required":2,"affix":"z","affixesDesc":["样例"]}]}}
            }
        })
    }

    fn build(raw: Value) -> BuildData {
        serde_json::from_value::<BuildData>(raw).unwrap().with_item_power()
    }

    #[test]
    fn effects_need_full_visible_text_including_cost_and_condition() {
        use EffectKind::*;
        let b = build(sample());
        let effects = b.gear_effects(0, 0).unwrap();
        let lines = ["主宰重盔", "已刻印：你获得 124% 总护甲值，但闪避", "的冷却时间增加 100%。",
            "赛斯切隆怒火：", "+11% 怒气上限", "引导技能期间，造成的伤害提高 63%[x]。"];
        assert_eq!(effects.evidence(&lines), [
            (1, Primary), (2, Primary), (3, Seal), (4, Seal), (5, Transfigured)
        ]);
        assert_eq!(effects.detail_lines(&lines), [
            "主宰的威能 124%  目录 100–150%", "嬗变 引导之威能 63%  目录 50–70%",
            "赛斯切隆怒火 · 计数≥2 · 激活未知", "实读 +11% 怒气上限"
        ]);
        for invalid in [
            &lines[..2], &lines[4..5], &["主宰重盔", "+100% 总护甲值", "怒气上限"][..],
            &["你获得 124% 总护甲值，但闪避的冷却时间增加 90%。"],
            &["你获得 [100 - 150]% 总护甲值，但闪避的冷却时间增加 100%。"],
            &["装备时损失属性", lines[1], lines[2]], &["需要等级 60",lines[5]],
            &[lines[5], lines[5]], &[lines[3], "+11 怒气上限"],
            &["引导技能期间，造成的伤害提高 63%[+]。"],
        ] {
            assert!(effects.evidence(invalid).is_empty(), "{invalid:?}");
        }
        assert!(effects.detail_lines(&[]).iter().all(|s| !s.contains("实读") && !s.contains("1%")));
    }

    #[test]
    fn doubled_imprint_requires_primary_title_weapon_and_both_endpoints() {
        let b = build(sample());
        let mut effects = b.gear_effects(0, 0).unwrap();
        let text = ["已刻印:引导技能期间,造成的伤", "害提高138%[x][100-140]%。"];
        assert!(effects.inspect(&text, true, true).0.is_empty()); // transfigured
        effects.primary = effects.transfigured.take();
        assert!(effects.inspect(&text, false, true).0.is_empty());
        assert!(effects.inspect(&text, true, false).0.is_empty());
        let (rows, details) = effects.inspect(&text, true, true);
        assert_eq!(rows, [(0, EffectKind::Primary), (1, EffectKind::Primary)]);
        assert_eq!(details[0], "引导之威能 138%  卡面 [100-140]%  目录 50–70%");
        for bad in ["138%[x][100-141]%", "138%[x][90-140]%", "141%[x][100-140]%",
            "138%[+][100-140]%", "138%[x][100-140]", "138%[x][100140]%"] {
            let body = format!("引导技能期间，造成的伤害提高{bad}。");
            assert!(effects.inspect(&[&body], true, true).0.is_empty(), "{bad}");
        }
    }

    #[test]
    fn converted_unique_checks_source_precision_bounds_unit_and_full_text() {
        let rule = Rule::compile("施放技能时，伤害提高 [0.15-0.40]%[x]，但每秒损失 3% 怒气。").unwrap();
        let mut row = json!({"isMythic":false,
            "affixesDesc":["{c_unique}施放技能时，伤害提高 {c_random}[0.15-0.40]%[x]{/c}，但每秒损失 3% 怒气。{/c}"]});
        let (a, b) = upgraded_bounds(&rule, &row).unwrap();
        assert_eq!((a, b), (20, 52));
        let check = |s: &str| rule.matches(&normalized(s), RollContext::Upgraded(a, b));
        let good = "施放技能时，伤害提高 0.39%[x][0.20-0.52]%，但每秒损失 3% 怒气。";
        assert_eq!(check(good).unwrap().unwrap(), "0.39%  卡面 [0.20-0.52]%");
        assert!(rule.matches(&normalized(good), RollContext::Normal).is_none());
        for bad in ["0.39%[x]", "0.39%[x][0.15-0.40]%", "0.39%[x][0.19-0.52]%",
            "0.39%[x][0.20-0.53]%", "0.53%[x][0.20-0.52]%", "0.19%[x][0.20-0.52]%",
            "0.39%[+][0.20-0.52]%", "0.39%[0.20-0.52]%", "[0.20-0.52]%"] {
            assert!(check(&good.replace("0.39%[x][0.20-0.52]%", bad)).is_none(), "{bad}");
        }
        assert!(check(&good.replace("损失 3%", "损失 2%")).is_none());
        assert!(check(good.split_once('但').unwrap().0).is_none());
        row["isMythic"] = json!(true);
        assert!(upgraded_bounds(&rule, &row).is_none());
    }

    #[test]
    fn imprinted_helm_keeps_the_roll_separate_from_its_wrapped_interval() {
        let b = build(sample());
        let effects = b.gear_effects(0, 0).unwrap();
        // Original PP-OCR output on the two masked WGC captures. The
        // indices below refer to the original lines in each excerpt.
        let equipped = ["+2至蛮力投掷[2- 3]", "已刻印:你获得100%[+][100", "★",
            "150]%总护甲值,但闪避的冷却时", "间增加100%。", "策尔加尔(300/25) -倦怠精准"];
        let combo = ["+2至蛮力投掷[2-3]", "已刻印:你获得 100%[+][100",
            "150]%总护甲值,但闪避的冷却时", "间增加100%。", "策尔加尔(300/25)- 倦怠精准"];
        let other = ["施放武器精通技能会强固相当于你", "★",
            "生命上限5%的数值。你的生命上", "限提高 38%[+][30- 40]%。"];
        let primary = EffectKind::Primary;
        assert_eq!(effects.evidence(&equipped), [(1, primary), (3, primary), (4, primary)]);
        assert_eq!(effects.evidence(&combo), [(1, primary), (2, primary), (3, primary)]);
        for lines in [&equipped[..], &combo[..]] {
            assert_eq!(effects.detail_lines(lines)[0], "主宰的威能 100%  目录 100–150%");
        }
        assert!(effects.evidence(&other).is_empty());
        let tail = "总护甲值,但闪避的冷却时间增加100%。";
        let exact = format!("你获得 128%［＋］[100 - 150]%{tail}");
        assert_eq!(effects.evidence(&[&exact]), [(0, primary)]);
        assert!(effects.detail_lines(&[&exact])[0].contains("128%"));
        for bad in ["128%[+][100150]%", "128%[+][100-160]%", "128%[x][100-150]%",
            "999%[+][100-150]%", "10%[+][100-150]%",
            "[100-150]%", "128[+][100-150]%", "128%[+][100-150]"] {
            let raw = format!("你获得 {bad}{tail}");
            assert!(effects.evidence(&[&raw]).is_empty(), "{raw}");
        }
        let mut interrupted = equipped;
        interrupted[2] = "其他说明";
        assert!(effects.evidence(&interrupted).is_empty());
        assert!(effects.evidence(&["你获得128%[+][110", "150]%总护甲值,但闪避的冷却时间增加100%"]).is_empty());
    }

    // Original CPU OCR excerpts from the two sides of set-damage.png.
    const HAMMER: [&str; 9] = [
        "x20%物理伤害增倍[14 - 20]%(", "+20%)", "赛斯切隆怒火:", "+18%[x][12-20]%伤害",
        "你有激活的屏障时,你造成的伤害提", "高80%[x]。", "装备时损失属性:",
        "x28%暴击伤害增倍", "×18%全伤害增倍",
    ];
    const EQUIPPED: [&str; 4] = [
        "×18%全伤害增倍[12-20]%", "x28%暴击伤害增倍[26-50]%", "×18%物理伤害增倍", "a",
    ];

    #[test]
    fn same_set_requires_its_specific_seal_and_never_implies_activation() {
        let b = build(sample());
        assert!(b.gear_effects(0, 0).unwrap().evidence(&HAMMER).is_empty());
        let mut raw = sample();
        let seal = &mut raw["gearEffects"]["horadric"]["seal"];
        seal["descTpl"] = json!("{c_set}赛斯切隆怒火{/c}:\r\n+{c_number}{h0}{/c} 伤害");
        seal["attributes"] = json!([{"id":253,"ranges":[[760,0.06,0.1,0.12,0.2]]}]);
        seal["slots"] = json!([{"attribute":0,"multiplier":100,"precision":0,"suffix":"%x"}]);
        let b = build(raw);
        let e = b.gear_effects(0, 0).unwrap();
        let seal = EffectKind::Seal;
        assert_eq!(e.evidence(&HAMMER), [(2, seal), (3, seal)]);
        assert_eq!(e.detail_lines(&HAMMER)[2..], ["赛斯切隆怒火 · 计数≥2 · 激活未知", "实读 +18%[x] 伤害"]);
        assert!(e.evidence(&EQUIPPED).is_empty());
        for bad in [
            "+18%[x][12-20]%伤害减免", "+18%[x][12-20]%怒气上限", "+18%[+][12-20]%伤害",
            "+18%[12-20]%伤害", "+18%[x][6-20]%伤害", "+18%[x][6-10]%伤害",
            "+18%[x][12-20]伤害", "+[12-20]%伤害", "+18%[x]全伤害增倍",
        ] {
            assert!(e.evidence(&[HAMMER[2], bad]).is_empty(), "{bad}");
        }
        assert!(e.evidence(&[HAMMER[2], HAMMER[3], "减免"]).is_empty());
        assert!(e.evidence(&["其他套装:", HAMMER[3]]).is_empty());
        assert!(e.evidence(&[HAMMER[2], HAMMER[6], HAMMER[3]]).is_empty());
        assert!(e.evidence(&[HAMMER[6], HAMMER[2], HAMMER[3]]).is_empty());
    }

    #[test]
    fn malformed_rows_and_ambiguous_effects_cannot_borrow_evidence() {
        let mut raw = sample();
        raw["gearEffects"]["aspect"]["B"]["key"] = json!("A");
        raw["gearEffects"]["horadric"]["seal"]["condition"]["param"] = json!(5);
        let b = build(raw.clone());
        let effects = b.gear_effects(0, 0).unwrap();
        assert!(effects.transfigured.is_none() && effects.extra.is_none());
        assert_eq!(effects.primary.unwrap().key, "A");
        assert!(b.gear_effects(0, 1).is_none() && b.gear_effects(1, 0).is_none());
        raw["variants"][0]["source"]["gear"]["0"]["transfiguredAspect"] = json!("A");
        assert!(build(raw.clone()).gear_effects(0, 0).unwrap().evidence(&[
            "你获得124%总护甲值，但闪避的冷却时间增加100%"]).is_empty());
        raw["gearEffects"] = json!({"aspect":{"A":{"key":"A","id":"1"}}});
        assert!(build(raw.clone()).gear_effects(0, 0).is_none());
        raw["gearEffects"] = Value::Null;
        assert!(build(raw).gear_effects(0, 0).is_none());
    }

    #[test]
    #[ignore = "requires desktop selections with gearEffects in D4_IMPORT_EXPORT"]
    fn exported_effects_follow_every_original_slot() {
        let root = std::env::var_os("D4_IMPORT_EXPORT").unwrap();
        let mut upgraded = 0;
        let mut counts = [0; 7];
        for entry in std::fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") { continue; }
            let mut session: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            let b = build(session["build"].take());
            let index = session["variant"].as_u64().unwrap() as usize;
            let v = &b.variants[index];
            counts[0] += 1;
            let mut slots = std::collections::HashSet::new();
            for i in 0..v.gear_affixes.len() {
                let (slot, item) = v.gear_source(i).unwrap();
                let imported = v.equipment(i).unwrap();
                assert!(imported.sno_item_type.is_some(), "{slot}");
                assert!(imported.sno_affixes.iter().all(Option::is_some), "{slot}");
                if item["key"] == "1HFocus_Unique_Sorc_100" {
                    assert_eq!(imported.sno_item_type, Some(1041238));
                }
                assert!(slots.insert(slot));
                counts[1] += 1;
                let effects = b.gear_effects(index, i);
                if let Some(k) = item["key"].as_str() {
                    let primary = effects.and_then(|e| e.primary).unwrap_or_else(|| panic!("{k}"));
                    assert_eq!(primary.key, k);
                    if item["type"] == "legendary" {
                        assert_eq!((imported.sno_affix, imported.sno_item), (Some(primary.sno), None));
                    } else {
                        assert_eq!((imported.sno_item, imported.sno_affix), (Some(primary.sno), None));
                    }
                    counts[if item["type"] == "legendary" { 2 } else { 3 }] += 1;
                } else {
                    assert_eq!((imported.sno_item, imported.sno_affix), (None, None));
                    assert!(effects.is_none_or(|e| e.primary.is_none()));
                }
                if let Some(k) = item["transfiguredAspect"].as_str().filter(|k| !k.is_empty()) {
                    assert_eq!(effects.unwrap().transfigured.unwrap().key, k);
                    counts[4] += 1;
                }
                if let Some(k) = item["horadric"]["key"].as_str() {
                    let h = effects.and_then(|e| e.extra).unwrap_or_else(|| panic!("{k}"));
                    counts[if h.kind == EffectKind::Seal { 5 } else { 6 }] += 1;
                }
                if let Some(e) = effects {
                    if let Some(bounds) = e.upgraded {
                        assert_eq!((&*b.bd, slot, bounds), ("25BM", "13", (46, 65)));
                        assert!(index < 4);
                        upgraded += 1;
                    }
                    assert!(e.evidence(&[]).is_empty());
                    assert!(e.detail_lines(&[]).len() <= 4);
                    if b.bd == "25Cq" && index == 3 && slot == "0" {
                        // 25cq-helm.png CPU replay. Only the caller has the
                        // 13×12 box geometry to classify 米 as an icon.
                        let mut lines = ["6.8%资源消耗减免", "每当你使用会消耗主要资源的技能",
                            "米", "时,获得6.0%增伤,并且资源消耗", "增加30%,持续6秒,最多叠加6", "次。"];
                        assert!(e.evidence(&lines).is_empty());
                        lines[2] = "★";
                        assert_eq!(e.evidence(&lines), [1,3,4,5].map(|i| (i, EffectKind::Primary)));
                        assert_eq!(e.detail_lines(&lines)[0], "路西昂之冠 6.0%  目录 5.0–7.5%");
                        println!("25Cq/4 equipped {:?}", e.detail_lines(&lines));
                    }
                    if b.bd == "25BM" && index == 4 {
                        assert!(e.evidence(&EQUIPPED).is_empty());
                        if slot == "5" {
                            assert_eq!(e.evidence(&HAMMER), [(2, EffectKind::Seal), (3, EffectKind::Seal)]);
                            assert_eq!(e.detail_lines(&HAMMER)[1..], ["赛斯切隆怒火 · 计数≥2 · 激活未知", "实读 +18%[x] 伤害"]);
                            println!("25BM/5 set-damage {:?}", e.detail_lines(&HAMMER));
                        } else {
                            assert!(e.evidence(&HAMMER).is_empty(), "wrong slot {slot}");
                        }
                    }
                    if b.bd == "25BM" && index == 4 && slot == "0" {
                        let lines = ["你获得 122% 总护甲值，但闪避的冷却时间增加 100%。", "赛斯切隆怒火：+11% 怒气上限"];
                        assert_eq!(e.evidence(&lines), [(0,EffectKind::Primary), (1,EffectKind::Seal)]);
                        assert_eq!(e.extra.unwrap().required, Some(2));
                        println!("25BM/5 synthetic OCR on captured targets {:?}", e.detail_lines(&lines));
                    }
                }
            }
            assert_eq!(slots.len(), v.source.as_ref().unwrap().fields["gear"].as_object().unwrap().len());
        }
        println!("counts={counts:?} converted ranges={upgraded}");
        assert_eq!(upgraded, 4);
        assert_eq!(counts, [55, 530, 330, 160, 30, 88, 91]);
    }
}
