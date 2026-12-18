//! Class choices come from the selected author's variant. They say nothing
//! about the live character's equipment, unlocks, ranks or current bindings.
use super::BuildData;
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Choice<'a> {
    pub key: &'a str,
    pub name: &'a str,
    pub group: &'static str,
    pub max_rank: Option<u32>, // Catalog ceiling, never the player's current level.
    pub enchantment: Option<u32>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Binding<'a> {
    pub position: usize, // One-based planner position, not a game key.
    pub key: &'a str,
    pub name: &'a str,
    pub icon: u32,
    pub rank: Option<u32>,
    pub weapon: &'static str,
    pub requirements: Option<&'a str>, // Original skill rule, absent on older v1 sessions.
}

#[derive(Debug, Default)]
pub(crate) struct ClassPlan<'a> {
    pub choices: Vec<Choice<'a>>,
    pub weapons: Vec<Binding<'a>>,
    pub incomplete: bool,
}

fn number(value: &Value) -> Option<u32> {
    value.as_u64()?.try_into().ok()
}

fn name(value: &Value) -> Option<&str> {
    let value = value.as_str()?;
    (!value.trim().is_empty() && value.len() <= 256 && !value.chars().any(char::is_control)).then_some(value)
}

pub(crate) fn definition<'a>(table: &'a Value, class: &str, key: &str) -> Option<&'a Value> {
    let mut rows = table.as_array()?.iter().filter(|r| r["char"] == class && r["key"] == key);
    let row = rows.next()?;
    rows.next().is_none().then_some(row)
}

fn minion(key: &str) -> Option<(&'static str, &'static str)> {
    let (class, action) = key.strip_prefix("Necromancer_")?.split_once("_Passive_")?;
    if !matches!(action, "UpgradeA" | "UpgradeB" | "Sacrifice") {
        return None;
    }
    Some(match class {
        "SkeletonWarrior_Reaper" => ("warrior", "夺魂者"),
        "SkeletonWarrior_Defender" => ("warrior", "守卫者"),
        "SkeletonWarrior_Skirmisher" => ("warrior", "突击者"),
        "SkeletonMage_Shadow" => ("mage", "暗影法师"),
        "SkeletonMage_Cold" => ("mage", "冰霜法师"),
        "SkeletonMage_Sacrifice" => ("mage", "白骨法师"),
        "Golem_Iron" => ("golem", "钢铁傀儡"),
        "Golem_Blood" => ("golem", "鲜血傀儡"),
        "Golem_Bone" => ("golem", "白骨傀儡"),
        _ => return None,
    })
}

fn boon(key: &str) -> Option<&'static str> {
    let (family, id) = key.strip_prefix("Druid_Passive_")?.split_once('_')?;
    if id.parse::<u32>().ok()? == 0 {
        return None;
    }
    Some(match family {
        "Deer" => "鹿",
        "Eagle" => "鹰",
        "Wolf" => "狼",
        "Snake" => "蛇",
        _ => return None,
    })
}

// Unordered keys cannot imply a priority or a selected button. Validate each
// mutually exclusive group, including groups whose labels can be identical.
fn choices<'a>(class: &str, catalog: &'a Value, source: &'a Value) -> Option<Vec<Choice<'a>>> {
    let items = source.as_array()?;
    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    let mut groups = HashSet::new();
    let mut insert = |key: &'a str, group: &'static str| {
        if !seen.insert(key) {
            return None;
        }
        let row = definition(&catalog["expertise"], class, key)?;
        let enchantment = if class == "Sorcerer" {
            let skill = definition(&catalog["skills"], class, key)?;
            if row["keywordMode"] != "enchantment" || row["keywordSkillId"] != skill["id"] {
                return None;
            }
            Some(number(&skill["id"])?)
        } else {
            None
        };
        rows.push(Choice {
            key,
            group,
            name: name(&row["name"])?,
            max_rank: number(&row["ranks"]).filter(|n| *n > 0),
            enchantment,
        });
        Some(())
    };
    let mut double = false;
    let mut shard_group = None;
    for item in items {
        if class == "Druid" {
            let picks = item.as_array()?;
            if picks.is_empty() {
                continue;
            }
            let family = boon(name(&picks[0])?)?;
            if !groups.insert(family) || picks.len() > 2 || (picks.len() == 2 && double) {
                return None;
            }
            double |= picks.len() == 2;
            for pick in picks {
                let key = name(pick)?;
                if boon(key)? != family {
                    return None;
                }
                insert(key, family)?;
            }
            continue;
        }
        let key = name(item)?;
        let (slot, group) = match class {
            "Barbarian" if key.starts_with("Barbarian_WeaponExpertise_") => ("technique", ""),
            "Rogue" if key.starts_with("Power_Rogue_Talent_Mechanic_") => ("spec", "专精"),
            "Paladin" if key.starts_with("Paladin_Oath_") => ("oath", "誓言"),
            "Sorcerer" if items.len() <= 2 && key.starts_with("sorcerer_") => (key, "附魔"),
            "Necromancer" => minion(key)?,
            "Spiritborn" => match definition(&catalog["expertise"], class, key)?["category"].as_str()? {
                "sun" if key.ends_with("_sun") => ("sun", "日"),
                "moon" if key.ends_with("_moon") => ("moon", "月"),
                _ => return None,
            },
            "Warlock" => {
                let row = definition(&catalog["expertise"], class, key)?;
                let family = name(&row["group"])?;
                let tail = key.strip_prefix("Warlock_ClassMechanic_")?;
                if shard_group.replace(family).is_some_and(|f| f != family) {
                    return None;
                }
                match row["category"].as_str()? {
                    "shard" if tail.eq_ignore_ascii_case(family) => ("shard", ""),
                    "fragment"
                        if tail.split_once('_').is_some_and(|(g, s)| {
                            g.eq_ignore_ascii_case(family) && matches!(s, "A" | "B" | "C")
                        }) =>
                    {
                        ("fragment", "")
                    }
                    _ => return None,
                }
            }
            _ => return None,
        };
        if !groups.insert(slot) {
            return None;
        }
        insert(key, group)?;
    }
    if groups.contains("fragment") && !groups.contains("shard") {
        return None;
    }
    Some(rows)
}

// Simplified Chinese skill rules in catalog 74415. Check the whole set, not just
// membership: the planner and skill directory must independently allow it.
fn checked_requirement<'a>(row: &'a Value, slot: Option<&Value>) -> Option<&'a str> {
    let text = name(&row["requirements"])?;
    let expected: &[&str] = match text {
        "需要装备任意兵器类武器" => &["auto", "dual", "blunt", "slash"],
        "需要劈砍武器" => &["auto", "dual", "slash"],
        "需要双手武器" => &["auto", "blunt", "slash"],
        "需要双持型武器" => &["dual"],
        "需要双手钝击武器" => &["blunt"],
        "需要钝击武器" => &["auto", "dual", "blunt"],
        _ => return None,
    };
    for source in std::iter::once(row).chain(slot) {
        let options = source["arsenalOptions"].as_array()?;
        if options.len() != expected.len() || !expected.iter().all(|key| options.iter().any(|v| v == *key)) {
            return None;
        }
    }
    Some(text)
}

fn weapons<'a>(class: &str, catalog: &'a Value, source: &'a Value) -> Option<Vec<Binding<'a>>> {
    let items = source.as_array()?;
    let mut result = Vec::new();
    for (index, item) in items.iter().enumerate() {
        // The source can offer a single option even when no weapon is assigned.
        if item["arsenal"].is_null() {
            continue;
        }
        let key = name(&item["key"])?;
        if class != "Barbarian"
            || items.len() != 6
            || items.iter().filter(|s| s["key"] == key).count() != 1
            || !item["arsenalOptions"].as_array()?.contains(&item["arsenal"])
        {
            return None;
        }
        let weapon = match item["arsenal"].as_str()? {
            "auto" => "自动",
            "dual" => "双持",
            "blunt" => "双手钝击",
            "slash" => "双手劈砍",
            _ => return None,
        };
        let row = definition(&catalog["skills"], class, key)?;
        let requirements = if row.get("arsenalOptions").is_none() && row.get("requirements").is_none() {
            None // Old v1 imports carry only the author's explicit assignment and options.
        } else {
            Some(checked_requirement(row, Some(item))?)
        };
        let icon = number(&item["icon"])?;
        if number(&row["icon"])? != icon {
            let mods = row["mods"].as_array()?;
            let selected = item["mods"].as_array()?;
            if !selected.iter().any(|modifier| {
                let mut found = mods.iter().filter(|m| m["engName"] == *modifier && modifier.is_string());
                found.next().is_some_and(|m| number(&m["icon"]) == Some(icon)) && found.next().is_none()
            }) {
                return None;
            }
        }
        result.push(Binding {
            position: index + 1,
            key,
            name: name(&row["name"])?,
            icon,
            rank: number(&item["rank"]),
            weapon,
            requirements,
        });
    }
    Some(result)
}

impl ClassPlan<'_> {
    pub(crate) fn summary(&self) -> Option<String> {
        let mut parts: Vec<_> = self
            .choices
            .iter()
            .map(|c| if c.group.is_empty() { c.name.to_owned() } else { format!("{}·{}", c.group, c.name) })
            .collect();
        parts.extend(self.weapons.iter().map(|w| format!("{}·{}", w.name, w.weapon)));
        (!parts.is_empty()).then(|| parts.join("  /  "))
    }
}

impl BuildData {
    // A rule can apply even if the author gave no binding. It cannot establish
    // a current game selection, nor does it require that the skill is on a bar.
    pub(crate) fn weapon_requirement(&self, key: &str) -> Option<&str> {
        if self.source.as_ref()?.version != 1 || self.class_name != "Barbarian"
            || self.class_catalog["char"] != self.class_name
        {
            return None;
        }
        let row = definition(&self.class_catalog["skills"], &self.class_name, key)?;
        checked_requirement(row, None)
    }

    pub(crate) fn class_plan(&self, index: usize) -> Option<ClassPlan<'_>> {
        let source = self.variants.get(index)?.source.as_ref()?;
        let class = self.class_name.as_str();
        let catalog = &self.class_catalog;
        if self.source.as_ref()?.version != 1 || source.number != index + 1 || catalog["char"] != class {
            return None;
        }
        let mut result = ClassPlan::default();
        if let Some(raw) = source.fields.get("expertise").filter(|v| !v.is_null()) {
            match choices(class, catalog, raw) {
                Some(rows) => result.choices = rows,
                None => result.incomplete = true,
            }
        }
        if let Some(raw) = source.fields.get("equipSkills").filter(|v| !v.is_null()) {
            match weapons(class, catalog, raw) {
                Some(rows) => result.weapons = rows,
                None => result.incomplete = true,
            }
        }
        Some(result)
    }

    // Resolve once on import/session change. A variant switch only borrows a
    // string from this snapshot. Never keep global or cross-character state.
    pub(crate) fn with_class_hints(mut self) -> Self {
        for i in 0..self.variants.len() {
            self.variants[i].class_hint = self.class_plan(i).and_then(|p| p.summary());
        }
        self
    }

    pub(crate) fn class_hint(&self, index: usize, confirmed: Option<&str>) -> Option<&str> {
        if confirmed? != self.class_name {
            return None;
        }
        self.variants.get(index)?.class_hint.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn sample(bd: &str) -> Value {
        let source: Value =
            serde_json::from_str(include_str!("../../../test/fixtures/class-mechanics.json")).unwrap();
        let p = source["plans"].as_array().unwrap().iter().find(|p| p["bd"] == bd).unwrap();
        let variants: Vec<_> = p["variants"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| json!({"name":"同名","totalPoints":0,"nodes":[],"source":v}))
            .collect();
        json!({"bd":bd,"class":p["char"],"title":"样本",
            "source":{"version":1,"revision":p["revision"],"catalogs":source["catalogs"],"issues":[]},
            "classCatalog":{"char":p["char"],"expertise":source["expertise"],"skills":source["skills"]},"variants":variants})
    }
    fn load(value: Value) -> BuildData {
        serde_json::from_value::<BuildData>(value).unwrap().with_class_hints()
    }

    #[test]
    fn each_mechanic_resolves_only_for_the_current_class_and_variant() {
        let mut counts = (0, 0, 0, 0);
        for (id, class, expected) in [
            ("25BM", "Barbarian", "长柄武器专精"),
            ("25GM", "Rogue", "心眼"),
            ("26c7", "Paladin", "狂热者"),
            ("25xz", "Druid", "狼·狼性焕发"),
            ("25Ks", "Necromancer", "钢铁傀儡·牺牲"),
            ("25Cq", "Sorcerer", "附魔·焚烧"),
            ("25I3", "Sorcerer", "附魔·传送术"),
            ("26b0", "Sorcerer", "附魔·暴风雪"),
            ("25xA", "Warlock", "战术大师碎片"),
            ("25At", "Spiritborn", "日·天鹰  /  月·天鹰"),
        ] {
            let b = load(sample(id));
            b.validate().unwrap();
            assert_eq!(b.class_name, class);
            assert!(b.class_hint(0, Some(class)).unwrap().contains(expected), "{id}");
            for i in 0..b.variants.len() {
                let plan = b.class_plan(i).unwrap();
                assert!(!plan.incomplete, "{id} #{}", i + 1);
                let label = plan.summary();
                assert_eq!(b.class_hint(i, Some(class)), label.as_deref());
                assert!(b.class_hint(i, None).is_none());
                assert!(b.class_hint(i, Some(if class == "Rogue" { "Druid" } else { "Rogue" })).is_none());
                assert_eq!(label.is_none(), id == "25xz" && i == 5);
                counts.0 += 1;
                counts.1 += plan.choices.len();
                counts.2 += plan.weapons.len();
                counts.3 += usize::from(label.is_none());
            }
        }
        assert_eq!(counts, (55, 118, 6, 1));
    }

    #[test]
    fn bindings_keep_the_source_position_and_do_not_infer_a_choice_from_options() {
        let b = load(sample("25BM"));
        let p = b.class_plan(4).unwrap();
        assert_eq!(p.choices[0].max_rank, Some(10));
        assert_eq!(
            p.weapons.iter().map(|w| (w.position, w.name, w.weapon, w.icon, w.rank)).collect::<Vec<_>>(),
            [(5, "突刺打击", "双持", 3162284554, Some(1)), (6, "旋风斩", "双手钝击", 3374508764, Some(15))]
        );
        assert_eq!(b.class_plan(3).unwrap().weapons[0].weapon, "自动");
        assert!(b.class_plan(2).unwrap().weapons.is_empty());
        assert!(!b.class_hint(4, Some("Barbarian")).unwrap().contains("10"));
        let mut v = sample("25BM");
        v["variants"][4]["source"]["equipSkills"][4]["arsenalOptions"] = json!(["auto"]);
        v["variants"][3]["source"]["equipSkills"][5]["icon"] = json!(1);
        let wrong = load(v);
        for index in [3, 4] {
            let p = wrong.class_plan(index).unwrap();
            assert!(p.incomplete && p.weapons.is_empty());
            assert_eq!(p.summary().as_deref(), Some("长柄武器专精"));
        }
    }

    #[test]
    fn arsenal_rules_are_checked_separately_from_author_choices() {
        let rows: Vec<Value> =
            serde_json::from_str(include_str!("../../../test/fixtures/class-arsenal.json")).unwrap();
        assert_eq!(rows.len(), 14);
        for row in &rows {
            assert_eq!(checked_requirement(row, None), row["requirements"].as_str());
        }
        let mut raw = sample("25BM");
        let old = load(raw.clone());
        assert!(old.class_plan(4).unwrap().weapons.iter().all(|w| w.requirements.is_none()));
        assert!(old.weapon_requirement("barbarian_whirlwind").is_none());
        let skills = raw["classCatalog"]["skills"].as_array_mut().unwrap();
        let whirl = skills.iter().position(|s| s["key"] == "barbarian_whirlwind").unwrap();
        for skill in skills {
            if let Some(row) = rows.iter().find(|r| r["key"] == skill["key"]) {
                assert_eq!(row["id"], skill["id"]);
                skill["arsenalOptions"] = row["arsenalOptions"].clone();
                skill["requirements"] = row["requirements"].clone();
            }
        }
        raw["classCatalog"]["skills"][whirl]["arsenalOptions"].as_array_mut().unwrap().reverse();
        let b = load(raw.clone());
        assert_eq!(b.weapon_requirement("barbarian_double_swing"), Some("需要双持型武器"));
        assert_eq!(b.weapon_requirement("barbarian_frenzy"), Some("需要双持型武器"));
        assert!(b.weapon_requirement("barbarian_war_cry").is_none());
        for i in 0..6 {
            let plan = b.class_plan(i).unwrap();
            assert!(!plan.incomplete);
            assert_eq!(plan.summary(), old.class_plan(i).unwrap().summary());
            assert!(plan.weapons.iter().all(|w| w.requirements == Some("需要装备任意兵器类武器")));
        }
        for (field, value) in [
            ("arsenalOptions", json!(["auto", "dual", "blunt"])),
            ("arsenalOptions", json!(["auto", "dual", "blunt", "blunt"])),
            ("arsenalOptions", Value::Null),
            ("requirements", json!("需要双持型武器")),
            ("requirements", Value::Null),
        ] {
            let mut invalid = raw.clone();
            invalid["classCatalog"]["skills"][whirl][field] = value;
            let b = load(invalid);
            assert!(b.weapon_requirement("barbarian_whirlwind").is_none());
            let plan = b.class_plan(4).unwrap();
            assert!(plan.incomplete && plan.weapons.is_empty());
            assert_eq!(plan.summary().as_deref(), Some("长柄武器专精"));
            assert!(!b.class_plan(2).unwrap().incomplete);
        }
        raw["variants"][4]["source"]["equipSkills"][5]["arsenalOptions"] = json!(["blunt"]);
        let b = load(raw);
        assert!(b.class_plan(4).unwrap().incomplete);
        assert_eq!(b.weapon_requirement("barbarian_whirlwind"), Some("需要装备任意兵器类武器"));
        assert_eq!(b.class_plan(3).unwrap().weapons[0].weapon, "自动");
    }

    #[test]
    fn reject_crossed_groups_instead_of_guessing_from_position_or_name() {
        for (bd, incorrect) in [
            ("25GM", json!(["Barbarian_WeaponExpertise_2HPolearm"])),
            ("26c7", json!(["Paladin_Oath_Unknown"])),
            ("25xz", json!([["Druid_Passive_Deer_02", "Druid_Passive_Wolf_02"]])),
            ("25xz", json!([["Druid_Passive_Wolf_02"], ["Druid_Passive_Wolf_04"]])),
            (
                "25Ks",
                json!([
                    "Necromancer_Golem_Iron_Passive_UpgradeA",
                    "Necromancer_Golem_Iron_Passive_Sacrifice"
                ]),
            ),
            ("25xA", json!(["Warlock_ClassMechanic_Mastermind", "Warlock_ClassMechanic_Ritualist_A"])),
            ("25At", json!(["eagle_sun", "gorilla_sun"])),
            ("25Cq", json!(["sorcerer_ice_armor", "sorcerer_ice_armor"])),
        ] {
            let mut v = sample(bd);
            v["variants"][0]["source"]["expertise"] = incorrect;
            let b = load(v);
            let p = b.class_plan(0).unwrap();
            assert!(p.incomplete && p.summary().is_none(), "{bd}");
        }
        let mut v = sample("25Cq");
        let rows = v["classCatalog"]["skills"].as_array_mut().unwrap();
        rows.iter_mut().find(|r| r["key"] == "sorcerer_incinerate").unwrap()["id"] = json!(1);
        assert!(load(v).class_hint(0, Some("Sorcerer")).is_none());
        let mut v = sample("25At");
        v["variants"][0]["source"]["expertise"] = json!(["eagle_moon", "eagle_sun"]);
        let b = load(v);
        let p = b.class_plan(0).unwrap();
        assert_eq!(p.choices[0].group, "月");
        assert_eq!(p.choices[1].group, "日");
    }

    #[test]
    fn stale_broken_or_legacy_catalog_cannot_keep_an_old_hint() {
        let mut v = sample("25GM");
        v["variants"][0]["classHint"] = json!("伪造");
        let mut b = load(v.clone());
        assert!(b.class_hint(0, Some("Rogue")).unwrap().contains("心眼"));
        assert!(b.class_hint(1, Some("Rogue")).unwrap().contains("预备"));
        b.class_name = "Paladin".to_string();
        b = b.with_class_hints();
        assert!(b.class_hint(0, Some("Paladin")).is_none());
        for missing in ["classCatalog", "class", "source"] {
            let mut raw = v.clone();
            raw.as_object_mut().unwrap().remove(missing);
            let b = load(raw);
            assert!(b.class_hint(0, Some(&b.class_name)).is_none());
            if missing == "classCatalog" {
                b.validate().unwrap();
            }
        }
        let mut invalid = sample("25BM");
        invalid.as_object_mut().unwrap().remove("class");
        assert!(load(invalid).validate().is_err());
        let mut corrupted = v.clone();
        corrupted["classCatalog"] = json!("bad");
        let b = load(corrupted);
        b.validate().unwrap();
        assert!(b.class_plan(0).is_none());
        let rows = v["classCatalog"]["expertise"].as_array_mut().unwrap();
        rows.push(rows.iter().find(|r| r["name"] == "心眼").unwrap().clone());
        assert!(load(v).class_hint(0, Some("Rogue")).is_none());
    }
}
