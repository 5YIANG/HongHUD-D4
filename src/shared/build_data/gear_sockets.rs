//! Bind only the selected variant's original socket list. A planner token,
//! the spawned item and a change-preview are distinct kinds of evidence.
use super::BuildData;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct RuneLine {
    #[serde(rename = "type")]
    pub kind: String,
    pub line: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Rune {
    pub id: u32,
    pub key: String,
    pub name: String,
    pub eng_name: String,
    pub icon: u32,
    #[serde(rename = "type")]
    pub kind: String,
    pub value: u32,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub suffix: String,
    pub affixes_desc: Vec<RuneLine>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Gem {
    pub id: u32,
    pub key: String,
    pub name: String,
    pub icon: u32,
    pub require_lv: u32,
    pub affixes_desc: Vec<String>,
}

impl Gem {
    pub(crate) fn line(&self, host: &str) -> Option<&str> {
        let mut found = self.affixes_desc.iter().filter_map(|line| {
            let (label, text) = line.split_once([':', '：'])?;
            (label.trim() == host && !text.trim().is_empty()).then_some(text.trim())
        });
        let line = found.next()?;
        found.next().is_none().then_some(line)
    }
}

#[derive(Default, Debug, Clone)]
pub(super) struct Catalog {
    runes: HashMap<String, Rune>,
    gems: HashMap<String, Gem>,
}

fn text(v: &Value) -> Option<&str> {
    v.as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 512 && !s.chars().any(char::is_control))
}

fn positive(v: &Value) -> Option<u32> {
    u32::try_from(v.as_u64()?).ok().filter(|&n| n != 0)
}

// Malformed optional rows must not make a cached build unreadable. A second
// row with the same key or ID invalidates both, regardless of iteration order.
fn index<T>(raw: &Value, decode: impl Fn(&Value) -> Option<T>) -> HashMap<String, T> {
    let Some(rows) = raw.as_array().filter(|rows| rows.len() <= 1024) else {
        return HashMap::new();
    };
    let (mut keys, mut ids, mut duplicate_keys, mut duplicate_ids) = (
        HashSet::new(),
        HashSet::new(),
        HashSet::new(),
        HashSet::new(),
    );
    for row in rows {
        if let Some(k) = text(&row["key"]) {
            if !keys.insert(k) {
                duplicate_keys.insert(k);
            }
        }
        if let Some(id) = positive(&row["id"]) {
            if !ids.insert(id) {
                duplicate_ids.insert(id);
            }
        }
    }
    rows.iter()
        .filter_map(|row| {
            let (key, id) = (text(&row["key"])?, positive(&row["id"])?);
            if duplicate_keys.contains(key) || duplicate_ids.contains(&id) {
                return None;
            }
            text(&row["name"])?;
            positive(&row["icon"])?;
            Some((key.to_owned(), decode(row)?))
        })
        .collect()
}

pub(super) fn read_catalog<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Catalog, D::Error> {
    let raw = Value::deserialize(deserializer)?;
    let runes = index(&raw["runes"], |row| {
        let r = Rune::deserialize(row).ok()?;
        let action = match r.kind.as_str() {
            "ConditionRune" if !r.prefix.trim().is_empty() => "condition",
            "EffectRune" if !r.suffix.trim().is_empty() => "effect",
            _ => return None,
        };
        (r.value > 0
            && !r.eng_name.trim().is_empty()
            && r.affixes_desc
                .iter()
                .any(|a| a.kind == action && !a.line.trim().is_empty()))
        .then_some(r)
    });
    let gems = index(&raw["gems"], |row| {
        let g = Gem::deserialize(row).ok()?;
        ["武器", "防具", "首饰"]
            .into_iter()
            .all(|host| g.line(host).is_some())
            .then_some(g)
    });
    Ok(Catalog { runes, gems })
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct RunePair<'a> {
    pub condition: &'a Rune,
    pub effect: &'a Rune,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct RuneSlot<'a> {
    pub index: usize,
    pub rune: &'a Rune,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct GemSlot<'a> {
    pub index: usize,
    pub gem: &'a Gem,
    pub line: &'a str,
}

#[derive(Debug)]
pub(crate) struct GearSockets<'a> {
    pub host: &'static str,
    pub slot: &'a str,
    pub count: usize,
    pub pair: Option<RunePair<'a>>,
    pub runes: Vec<RuneSlot<'a>>,
    pub gems: Vec<GemSlot<'a>>,
    pub unresolved: usize,
}

fn host(slot: &str, name: &str) -> Option<&'static str> {
    use super::equipment::{item_type, v1_fixed_type, v1_weapon};
    // Cache validation also runs before the overlay has projected its targets.
    let ty = item_type(name)?;
    if v1_weapon(slot) {
        // arBodySlots describes eligibility, not the currently equipped hand.
        // Keep shields out until their socket target has been verified.
        return (name != "Shield" && ty.ar_body_slots.iter().any(|&s| matches!(s, 9 | 10)))
            .then_some("武器");
    }
    let expected = v1_fixed_type(slot)?;
    if item_type(expected)?.sno != ty.sno { return None; }
    Some(if matches!(expected, "Ring" | "Amulet") { "首饰" } else { "防具" })
}

impl BuildData {
    pub(crate) fn rune_catalog(&self) -> impl Iterator<Item = &Rune> {
        self.gear_sockets.runes.values()
    }
    pub(crate) fn gem_catalog(&self) -> impl Iterator<Item = &Gem> {
        self.gear_sockets.gems.values()
    }
    pub(crate) fn gear_sockets(&self, variant: usize, target: usize) -> Option<GearSockets<'_>> {
        let (slot, _) = self.variants.get(variant)?.gear_source(target)?;
        self.sockets_for_slot(variant, slot)
    }

    pub(crate) fn sockets_for_slot<'a>(
        &'a self,
        variant: usize,
        slot: &'a str,
    ) -> Option<GearSockets<'a>> {
        let source = self.variants.get(variant)?.source.as_ref()?;
        let c = &self.gear_sockets;
        if self.source.as_ref()?.version != 1
            || source.number != variant + 1
            || c.runes.is_empty() && c.gems.is_empty()
        {
            return None;
        }
        let item = source.fields.get("gear")?.get(slot)?;
        let host = host(slot, item["itemType"].as_str()?)?;
        let raw = item["sockets"].as_array().filter(|v| !v.is_empty())?;
        let mut runes = Vec::new();
        let mut gems = Vec::new();
        let count = raw.len();
        // Preserve individual evidence without fabricating a combination
        // across a missing position, different item, duplicate or reversal.
        for (index, s) in raw.iter().enumerate().take(2) {
            let (Some(key), Some(icon)) = (text(&s["key"]), positive(&s["icon"])) else {
                continue;
            };
            match s["type"].as_str() {
                Some("rune") => {
                    if let Some(rune) = c.runes.get(key).filter(|r| r.icon == icon) {
                        runes.push(RuneSlot { index, rune });
                    }
                }
                Some("gem") => {
                    if let Some(gem) = c.gems.get(key).filter(|g| g.icon == icon) {
                        if let Some(line) = gem.line(host) {
                            gems.push(GemSlot { index, gem, line });
                        }
                    }
                }
                _ => {}
            }
        }
        let pair = match runes.as_slice() {
            [a, b]
                if count == 2
                    && a.index == 0
                    && b.index == 1
                    && a.rune.kind == "ConditionRune"
                    && b.rune.kind == "EffectRune" =>
            {
                Some(RunePair {
                    condition: a.rune,
                    effect: b.rune,
                })
            }
            _ => None,
        };
        let unresolved = if pair.is_some() {
            0
        } else if !runes.is_empty() || count > 2 {
            count
        } else {
            count - gems.len()
        };
        Some(GearSockets {
            host,
            slot,
            count,
            pair,
            runes,
            gems,
            unresolved,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CharmModifier<'a> {
    pub source: &'a Value,
    pub definition: &'a Value,
}

#[derive(Debug)]
pub(crate) struct CharmTarget<'a> {
    pub index: usize,
    pub source: &'a Value,
    pub definition: &'a Value,
    pub modifiers: Vec<CharmModifier<'a>>,
    pub item_set: Option<&'a Value>,
    pub horadric: Option<&'a Value>,
    pub unresolved: usize,
}

fn row<'a>(table: &'a Value, key: &str) -> Option<&'a Value> {
    let mut matching = table.as_array()?.iter().filter(|m| m["key"] == key);
    let result = matching.next()?;
    positive(&result["id"])?;
    matching.next().is_none().then_some(result)
}

impl BuildData {
    // The source position is not a screen coordinate. In particular the seal
    // at index 0 does not represent the host amulet at gear slot 8.
    pub(crate) fn charm_target(&self, variant: usize, index: usize) -> Option<CharmTarget<'_>> {
        let source = self.variants.get(variant)?.source.as_ref()?;
        if self.source.as_ref()?.version != 1 || source.number != variant + 1 {
            return None;
        }
        let item = source.fields.get("charms")?.as_array()?.get(index)?;
        let kind = match (index, item["type"].as_str()?) {
            (0, "HoradricSeal") => "seal",
            (1..=6, "Charm") => "charm",
            _ => return None,
        };
        let c = &self.charm_catalog;
        let def = row(&c[kind], text(&item["key"])?)?;
        text(&def["name"])?;
        if def["type"] != item["type"]
            || positive(&def["icon"])? != positive(&item["icon"])?
            || !def["char"]
                .as_array()?
                .iter()
                .any(|v| v == &self.class_name)
        {
            return None;
        }
        let mut unresolved = 0;
        let mut modifiers = Vec::new();
        if let Some(mods) = item["mods"].as_array() {
            for m in mods {
                let definition = text(&m["name"])
                    .and_then(|key| row(&c["affixes"][kind], key))
                    .filter(|d| {
                        d["itemType"]
                            .as_array()
                            .is_some_and(|a| a.contains(&def["type"]))
                            && d["charType"]
                                .as_array()
                                .is_some_and(|a| a.iter().any(|v| v == &self.class_name))
                    });
                if let Some(definition) = definition {
                    modifiers.push(CharmModifier {
                        source: m,
                        definition,
                    });
                } else {
                    unresolved += 1;
                }
            }
        } else if !item["mods"].is_null() {
            unresolved += 1;
        }
        let item_set = text(&def["set"])
            .and_then(|key| c["itemSets"].get(key))
            .filter(|s| {
                positive(&s["id"]).is_some()
                    && text(&s["name"]).is_some()
                    && s["bonuses"].as_array().is_some_and(|bs| {
                        !bs.is_empty()
                            && bs.iter().all(|b| {
                                positive(&b["required"]).is_some()
                                    && text(&b["affix"]).is_some()
                                    && b["affixesDesc"].as_array().is_some_and(|xs| {
                                        !xs.is_empty() && xs.iter().all(Value::is_string)
                                    })
                            })
                    })
            });
        if !def["set"].is_null() && item_set.is_none() {
            unresolved += 1;
        }
        let horadric = text(&item["horadric"]["key"]).and_then(|k| row(&c["horadric"], k));
        if !item["horadric"].is_null() && horadric.is_none() {
            unresolved += 1;
        }
        Some(CharmTarget {
            index,
            source: item,
            definition: def,
            modifiers,
            item_set,
            horadric,
            unresolved,
        })
    }

    // Recheck incoming IPC before updating the last complete snapshot.
    // Legacy caches stay readable; untrusted rows never become fresh evidence.
    pub(crate) fn unresolved_inserts(&self) -> (bool, bool) {
        let (mut sockets, mut charms) = (false, false);
        for (i, v) in self.variants.iter().enumerate() {
            let Some(source) = v.source.as_ref() else {
                continue;
            };
            if let Some(gear) = source.fields.get("gear").and_then(Value::as_object) {
                sockets |= gear.iter().any(|(slot, item)| match item.get("sockets") {
                    Some(Value::Array(a)) => {
                        !a.is_empty()
                            && self
                                .sockets_for_slot(i, slot)
                                .is_none_or(|s| s.unresolved != 0)
                    }
                    None | Some(Value::Null) => false,
                    _ => true,
                });
            }
            if let Some(items) = source.fields.get("charms").filter(|v| !v.is_null()) {
                charms |= items.as_array().is_none_or(|items| {
                    items.iter().enumerate().any(|(idx, item)| {
                        !item.is_null() && !item.as_object().is_some_and(serde_json::Map::is_empty)
                            && self.charm_target(i, idx).is_none_or(|c| c.unresolved != 0)
                    })
                });
            }
        }
        (sockets, charms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> Value {
        let c = json!({"type":"rune","key":"c","icon":31});
        let e = json!({"type":"rune","key":"e","icon":32});
        let g = json!({"type":"gem","key":"ruby","icon":33});
        json!({
            "bd":"test","title":"test","class":"Barbarian",
            "source":{"version":1,"revision":"1","catalogs":{},"issues":[]},
            "variants":[{"name":"test","nodes":[],"totalPoints":0,
                "gearAffixes":[{"slot":"头盔","name":"样本","labels":[],"unresolved":0}],
                "source":{"number":1,"gear":{
                    "0":{"name":"样本","itemType":"Helm","sockets":[c,e]},
                    "1":{"name":"样本","itemType":"ChestArmor","sockets":[g,g]},
                    "5":{"name":"样本","itemType":"Mace2H","sockets":[g]},
                    "8":{"name":"样本","itemType":"Amulet","sockets":[g]}
                }}}],
            "gearSockets":{
                "runes":[{"id":1,"key":"c","type":"ConditionRune","icon":31,"name":"策尔","engName":"Cir",
                    "prefix":"倦怠","value":300,"affixesDesc":[{"type":"condition","line":"触发"}]},
                    {"id":2,"key":"e","type":"EffectRune","icon":32,"name":"加尔","engName":"Gar",
                    "suffix":"精准","value":25,"affixesDesc":[{"type":"effect","line":"基础 2%"}]}],
                "gems":[{"id":3,"key":"ruby","name":"红宝石","icon":33,"requireLv":30,
                    "affixesDesc":["防具: +120 点力量","首饰：火抗","武器: 伤害"]}]
            }
        })
    }

    fn parse(raw: &Value) -> BuildData {
        BuildData::deserialize(raw).unwrap().with_item_power()
    }

    #[test]
    fn empty_charm_slots_are_not_failed_matches_but_unknown_items_stay_unresolved() {
        let mut raw = fixture();
        raw["variants"][0]["source"]["charms"] = json!([null, {}, null]);
        assert_eq!(parse(&raw).unresolved_inserts(), (false, false));
        raw["variants"][0]["source"]["charms"][1] = json!({
            "type":"Charm", "name":"Phoba of Practiced Technique",
            "mods":[{"name":"Talisman_Charm_Movement_Speed"}]
        });
        let build = parse(&raw);
        assert_eq!(build.unresolved_inserts(), (false, true));
        assert!(build.charm_target(0, 1).is_none());
    }

    #[test]
    fn one_host_two_identical_gems_and_no_cross_variant_or_cross_slot_fallback() {
        let mut raw = fixture();
        let b = parse(&raw);
        assert_eq!(b.unresolved_inserts(), (false, false));
        let helm = b.gear_sockets(0, 0).unwrap();
        assert_eq!(helm.slot, "0");
        assert_eq!(helm.pair.unwrap().condition.eng_name, "Cir");
        assert_eq!(helm.pair.unwrap().effect.eng_name, "Gar");
        let chest = b.sockets_for_slot(0, "1").unwrap();
        assert_eq!(chest.host, "防具");
        assert_eq!(chest.count, 2);
        assert_eq!(chest.gems[0].index, 0);
        assert_eq!(chest.gems[1].index, 1);
        assert_eq!(chest.gems[0].gem.key, chest.gems[1].gem.key);
        assert_eq!(chest.gems[1].line, "+120 点力量");
        assert_eq!(b.sockets_for_slot(0, "5").unwrap().gems[0].line, "伤害");
        assert_eq!(b.sockets_for_slot(0, "8").unwrap().gems[0].line, "火抗");
        assert!(b.gear_sockets(1, 0).is_none());
        assert!(b.gear_sockets(0, 1).is_none());
        raw["variants"][0]["source"]["gear"]["5"]["itemType"] = json!("Unknown");
        assert!(parse(&raw).sockets_for_slot(0, "5").is_none());
        raw["variants"][0]["source"]["number"] = json!(2);
        assert!(parse(&raw).gear_sockets(0, 0).is_none());
    }

    #[test]
    fn partial_reversed_mixed_and_different_item_cannot_complete_a_pair() {
        let mut raw = fixture();
        let gear = &raw["variants"][0]["source"]["gear"];
        let c = gear["0"]["sockets"][0].clone();
        let e = gear["0"]["sockets"][1].clone();
        let g = gear["1"]["sockets"][1].clone();
        raw["variants"][0]["source"]["gear"]["1"]["sockets"] = json!([e]);
        for entries in [
            json!([e, c]),
            json!([c, c]),
            json!([e, e]),
            json!([c]),
            json!([g, e]),
            json!([c, {}]),
            json!([c, e, e]),
            json!([c,{"type":"rune","key":"e","icon":31}]),
        ] {
            raw["variants"][0]["source"]["gear"]["0"]["sockets"] = entries;
            let b = parse(&raw);
            let partial = b.gear_sockets(0, 0).unwrap();
            assert!(partial.pair.is_none() && partial.unresolved > 0);
            assert!(b.sockets_for_slot(0, "1").unwrap().pair.is_none());
            assert_eq!(b.unresolved_inserts(), (true, false));
        }
    }

    #[test]
    fn missing_or_ambiguous_rows_degrade_independently_and_legacy_data_loads() {
        let mut raw = fixture();
        let c = raw["gearSockets"]["runes"][0].clone();
        for extra in [
            c.clone(),
            json!({"id":1,"key":"other"}),
            json!({"id":42,"key":"c"}),
        ] {
            raw["gearSockets"]["runes"]
                .as_array_mut()
                .unwrap()
                .truncate(2);
            raw["gearSockets"]["runes"]
                .as_array_mut()
                .unwrap()
                .push(extra);
            let b = parse(&raw);
            assert_eq!(b.rune_catalog().count(), 1);
            assert_eq!(b.gem_catalog().count(), 1);
            assert_eq!(b.gear_sockets(0, 0).unwrap().runes[0].index, 1);
            assert!(b.gear_sockets(0, 0).unwrap().pair.is_none());
            assert_eq!(b.sockets_for_slot(0, "1").unwrap().unresolved, 0);
        }
        raw = fixture();
        raw["gearSockets"]["gems"][0]["affixesDesc"] =
            json!(["防具: a", "防具:b", "首饰:c", "武器:d"]);
        assert_eq!(parse(&raw).gem_catalog().count(), 0);
        assert!(parse(&raw).gear_sockets(0, 0).unwrap().pair.is_some());
        raw.as_object_mut().unwrap().remove("gearSockets");
        let old = parse(&raw);
        assert!(old.gear_sockets(0, 0).is_none());
        assert_eq!(old.variants[0].gear_source(0).unwrap().0, "0");
    }

    #[test]
    #[ignore = "requires desktop 01 session exports in D4_IMPORT_EXPORT"]
    fn all_public_socket_targets() {
        let dir = std::env::var("D4_IMPORT_EXPORT").unwrap();
        let mut counts = [0usize; 11];
        let mut distinct: [HashSet<String>; 4] = Default::default();
        for path in std::fs::read_dir(dir).unwrap() {
            let path = path.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let session: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            let i = session["variant"].as_u64().unwrap() as usize;
            let b = parse(&session["build"]);
            let v = &b.variants[i];
            let s = &v.source.as_ref().unwrap().fields;
            assert_eq!(b.unresolved_inserts(), (false, false));
            assert_eq!(b.gem_catalog().count(), 63);
            assert_eq!(
                b.rune_catalog().count(),
                if b.bd == "26b0" { 0 } else { 44 }
            );
            counts[0] += 1;
            let mut bound = HashSet::new();
            for j in 0..v.gear_affixes.len() {
                let (slot, raw) = v.gear_source(j).unwrap();
                assert!(bound.insert(slot));
                counts[1] += 1;
                let Some(target) = b.gear_sockets(i, j) else {
                    assert!(raw["sockets"].as_array().is_none_or(Vec::is_empty));
                    counts[2] += 1;
                    continue;
                };
                assert_eq!(target.slot, slot);
                assert_eq!(target.count, raw["sockets"].as_array().unwrap().len());
                assert_eq!(target.unresolved, 0);
                if let Some(p) = target.pair {
                    counts[3] += 1;
                    distinct[0].insert(format!("{}+{}", p.condition.key, p.effect.key));
                    for entry in &target.runes {
                        distinct[1].insert(entry.rune.key.clone());
                        assert_eq!(raw["sockets"][entry.index]["key"], entry.rune.key);
                    }
                } else {
                    counts[3 + target.gems.len()] += 1;
                    for entry in &target.gems {
                        distinct[2].insert(entry.gem.key.clone());
                        assert_eq!(raw["sockets"][entry.index]["key"], entry.gem.key);
                    }
                }
            }
            assert_eq!(bound.len(), s["gear"].as_object().unwrap().len());
            for (idx, raw) in s["charms"].as_array().unwrap().iter().enumerate() {
                let Some(c) = b.charm_target(i, idx) else {
                    assert!(raw.as_object().unwrap().is_empty());
                    counts[6] += 1;
                    continue;
                };
                assert_eq!(c.index, idx);
                assert_eq!(c.source, raw);
                assert_eq!(c.unresolved, 0);
                assert_eq!(c.definition["key"], raw["key"]);
                distinct[3].insert(c.definition["key"].as_str().unwrap().to_owned());
                counts[if idx == 0 { 7 } else { 8 }] += 1;
                counts[9] += c.modifiers.len();
                counts[10] += usize::from(c.horadric.is_some());
                for m in c.modifiers {
                    assert_eq!(m.source["name"], m.definition["key"]);
                }
            }
            match (b.bd.as_str(), i + 1) {
                ("25BM", 5) => {
                    let h = b.sockets_for_slot(i, "0").unwrap().pair.unwrap();
                    assert_eq!(
                        (
                            h.condition.id,
                            h.effect.id,
                            h.condition.value,
                            h.effect.value
                        ),
                        (2060618, 1969099, 300, 25)
                    );
                    assert_eq!(
                        (h.condition.prefix.as_str(), h.effect.suffix.as_str()),
                        ("倦怠", "精准")
                    );
                    assert!(h
                        .effect
                        .affixes_desc
                        .iter()
                        .any(|a| a.kind == "effect" && a.line.contains("2%")));
                    let sword = b.sockets_for_slot(i, "12").unwrap().pair.unwrap();
                    assert_eq!(sword.condition.key, "Rune_Condition_OnStutterStep");
                    assert_eq!(sword.effect.key, "Rune_Effect_MobilityBuff");
                    assert_eq!(
                        b.charm_target(i, 0).unwrap().definition["name"],
                        "先祖赫拉迪姆封印"
                    );
                    for idx in [1, 5, 6] {
                        assert_eq!(
                            b.charm_target(i, idx).unwrap().item_set.unwrap()["name"],
                            "狂战士炼狱"
                        );
                    }
                    for idx in [2, 3] {
                        assert_eq!(
                            b.charm_target(i, idx).unwrap().item_set.unwrap()["name"],
                            "赛斯切隆怒火"
                        );
                    }
                }
                ("25BM", 2) => {
                    for (idx, name) in [(3, "焚炉"), (4, "命运之拳"), (6, "血狂神像")] {
                        let def = b.charm_target(i, idx).unwrap().definition;
                        assert_eq!(def["name"], name);
                        assert_eq!(def["icon"], 1332695357);
                        assert_eq!(def["sharedIcon"], true);
                    }
                }
                ("25At", 3) | ("25xz", 2) => {
                    let seal = b.charm_target(i, 0).unwrap().definition;
                    assert_eq!(seal["sharedIdentity"], true);
                    assert_eq!(
                        seal["key"],
                        if b.bd == "25At" {
                            "Talisman_Seal_Legendary"
                        } else {
                            "Talisman_Seal_Legendary_CabochonVendor"
                        }
                    );
                }
                _ => {}
            }
        }
        assert_eq!(counts, [55, 530, 151, 93, 197, 89, 67, 48, 270, 346, 14]);
        assert_eq!(distinct.map(|keys| keys.len()), [41, 23, 33, 82]);
    }
}
