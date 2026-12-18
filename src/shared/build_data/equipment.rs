//! Client references for imported items. See docs/game-data.md for source boundaries.
use super::{gear_effects::Catalog, BuildVariant, GearAffixes};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ItemTypeDefinition {
    pub sno: u32,
    pub ar_body_slots: Vec<i32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ItemDefinition {
    pub sno: u32,
    pub sno_item_type: u32,
}

#[derive(Deserialize)]
struct Definitions {
    build: u32,
    #[serde(rename = "ItemType")]
    types: HashMap<String, ItemTypeDefinition>,
    #[serde(rename = "Item")]
    items: HashMap<String, ItemDefinition>,
    #[serde(rename = "Affix")]
    affixes: HashMap<String, u32>,
}

fn definitions() -> &'static Definitions {
    static DATA: OnceLock<Definitions> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Definitions = serde_json::from_str(include_str!("../../../data/game-items.json"))
            .expect("client item references");
        assert_eq!(data.build, 74542);
        data
    })
}

pub(super) fn item_definition(name: &str) -> Option<&'static ItemDefinition> {
    definitions().items.get(name)
}

pub(super) fn affix_sno(name: &str) -> Option<u32> {
    definitions().affixes.get(name).copied()
}

pub(crate) fn item_type(name: &str) -> Option<&'static ItemTypeDefinition> {
    // Importer aliases only. Crossbow and Crossbow2H are different client records.
    let name = match name {
        "TwoHandedSword" => "Sword2H",
        "TwoHandedAxe" => "Axe2H",
        "TwoHandedMace" => "Mace2H",
        "Totem" | "DruidOffhand" => "OffHandTotem",
        other => other,
    };
    definitions().types.get(name)
}

// A planner describes an item instance, not a complete static ItemDefinition.
// Never substitute an affix SNO for an unknown base item or invent a body slot.
#[derive(Debug, Clone, Default)]
pub struct Item {
    pub name: String,
    pub sno_item_type: Option<u32>,
    pub sno_item: Option<u32>,
    pub item_power: Option<u32>,
    pub sno_affix: Option<u32>,
    pub sno_transfigured_affix: Option<u32>,
    // Preserve mod positions, including duplicates and unresolved legacy references.
    pub sno_affixes: Vec<Option<u32>>,
}

// Keep source identity separate from the model and OCR target order.
#[derive(Debug, Clone, Default)]
pub(super) struct Loadout {
    items: Vec<(&'static str, Item)>,
    targets: Vec<Option<usize>>,
}

impl BuildVariant {
    /// Includes named items that have no corresponding OCR target.
    pub(crate) fn equipped_items(&self) -> impl Iterator<Item = &Item> {
        self.loadout.items.iter().map(|(_, item)| item)
    }

    pub(crate) fn equipment(&self, target: usize) -> Option<&Item> {
        self.loadout.entry(target).map(|(_, item)| item)
    }
}

impl Loadout {
    pub(super) fn entry(&self, target: usize) -> Option<&(&'static str, Item)> {
        let index = self.targets.get(target).copied().flatten()?;
        self.items.get(index)
    }
}

// Keys and ordering belong to the v1 importer, not the game's arBodySlots.
const V1_SLOTS: [&str; 12] = [
    "0", "1", "2", "3", "4", "5", "6", "8", "9", "10", "12", "13",
];
pub(super) fn v1_weapon(key: &str) -> bool {
    matches!(key, "5" | "6" | "12" | "13")
}

pub(super) fn v1_fixed_type(key: &str) -> Option<&'static str> {
    Some(match key {
        "0" => "Helm",
        "1" => "ChestArmor",
        "2" => "Gloves",
        "3" => "Legs",
        "4" => "Boots",
        "8" => "Amulet",
        "9" | "10" => "Ring",
        _ => return None,
    })
}

fn from_v1(key: &str, raw: &Value, effects: &Catalog, mods: &Value) -> Option<Item> {
    let name = raw["name"].as_str().filter(|s| !s.is_empty())?;
    let mut item = Item {
        name: name.into(),
        sno_item_type: raw["itemType"]
            .as_str()
            .or_else(|| v1_fixed_type(key))
            .and_then(item_type)
            .map(|ty| ty.sno),
        item_power: raw["itemPower"]
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .filter(|&v| v != 0),
        sno_affixes: raw["mods"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| {
                let key = row["name"].as_str()?;
                if let Some(sno) = affix_sno(key) {
                    return Some(sno);
                }
                let n = mods[key]["snoAffix"].as_u64()?;
                u32::try_from(n).ok().filter(|&v| v != 0)
            })
            .collect(),
        ..Item::default()
    };
    effects.resolve_v1(&mut item, raw);
    Some(item)
}

impl BuildVariant {
    pub(super) fn import_v1_gear(&mut self, catalog: &Value, effects: &Catalog, mods: &Value) {
        let Some(gear) = self
            .source
            .as_ref()
            .and_then(|s| s.fields.get("gear"))
            .and_then(Value::as_object)
        else {
            return;
        };
        let targets = &mut self.gear_affixes;
        // Retain named items for the build even if the importer skipped their OCR rows.
        let items: Vec<_> = V1_SLOTS
            .into_iter()
            .filter_map(|key| Some((key, from_v1(key, gear.get(key)?, effects, mods)?)))
            .collect();
        let label_for = |key: &str| {
            let mods = &gear[key]["mods"];
            if !mods.is_null() && !mods.is_array() {
                return None;
            }
            if v1_weapon(key) {
                catalog["types"][gear[key]["itemType"].as_str()?].as_str()
            } else {
                catalog["slots"][key].as_str()
            }
        };
        let mut loadout = Loadout {
            items,
            targets: vec![None; targets.len()],
        };
        let original_len = targets.len();
        // Numeric order matches read_build.js. Even an unpowered weapon
        // consumes its own target when multiple weapons share a name.
        for (index, (key, item)) in loadout.items.iter().enumerate() {
            let Some(label) = label_for(key) else {
                continue;
            };
            let raw = &gear[*key];
            if v1_weapon(key) {
                let rows = targets[..original_len]
                    .iter()
                    .filter(|t| t.slot == label && t.name == item.name)
                    .count();
                let candidates = loadout
                    .items
                    .iter()
                    .filter(|(k, other)| other.name == item.name && label_for(k) == Some(label))
                    .count();
                // An incomplete legacy projection cannot identify which hand was kept.
                if rows != 0 && rows != candidates {
                    continue;
                }
            }
            if let Some((origin, target)) =
                loadout
                    .targets
                    .iter_mut()
                    .zip(targets.iter_mut())
                    .find(|(origin, target)| {
                        origin.is_none() && target.slot == label && target.name == item.name
                    })
            {
                *origin = Some(index);
                target.item_power = item.item_power;
            } else if item.item_power.is_some() && raw["mods"].as_array().is_some_and(Vec::is_empty)
            {
                loadout.targets.push(Some(index));
                targets.push(GearAffixes {
                    slot: label.into(),
                    name: item.name.clone(),
                    labels: vec![],
                    unresolved: 0,
                    item_power: item.item_power,
                    effects: None,
                });
            }
        }
        self.loadout = loadout;
    }
}

#[cfg(test)]
mod tests {
    use super::super::BuildData;
    use super::*;
    use serde_json::json;

    fn imported(gear: Value, targets: Value, version: u32) -> BuildVariant {
        let raw = json!({
            "bd":"demo","title":"demo",
            "source":{"version":version,"revision":"1","catalogs":{},"issues":[]},
            "variants":[{"name":"a","totalPoints":0,"nodes":[],"gearAffixes":targets,
                "source":{"number":1,"gear":gear}}]
        });
        let mut data = serde_json::from_value::<BuildData>(raw)
            .unwrap()
            .with_item_power();
        data.variants.remove(0)
    }

    #[test]
    fn client_definitions_are_linked_by_group_and_sno() {
        let data = definitions();
        let ids: std::collections::HashSet<_> = data.types.values().map(|ty| ty.sno).collect();
        assert_eq!(ids.len(), data.types.len());
        assert!(data
            .items
            .values()
            .all(|item| ids.contains(&item.sno_item_type)));
        assert_eq!(
            item_definition("1HFocus_Unique_Sorc_100")
                .unwrap()
                .sno_item_type,
            1041238
        );
        assert_eq!(affix_sno("S10_Lucky_Hit_Resource_Flat"), Some(2380415));
    }

    #[test]
    fn type_references_use_client_ids_and_keep_all_allowed_body_slots() {
        let sword = item_type("TwoHandedSword").unwrap();
        assert_eq!(sword.sno, 446799);
        assert_eq!(sword.ar_body_slots, [10, 9, 12]);
        assert_eq!(item_type("Ring").unwrap().ar_body_slots, [20, 19]);
        assert_eq!(item_type("DruidOffhand").unwrap().sno, 446827);
        assert_ne!(
            item_type("Crossbow").unwrap().sno,
            item_type("Crossbow2H").unwrap().sno
        );
        let catalog: Value =
            serde_json::from_str(include_str!("../catalog.json")).unwrap();
        for name in catalog["types"].as_object().unwrap().keys() {
            assert!(item_type(name).is_some(), "{name}");
        }
        assert!(item_type("unknown").is_none());
    }

    #[test]
    fn affix_ids_keep_unknown_entries_and_duplicates_without_using_slot_numbers() {
        let raw = json!({"key":5,"itemType":"Sword","name":"剑","mods":[
            {"name":"A"},{"name":"old"},{"name":"A"},{"name":"bad"},null
        ]});
        let mods = json!({"A":{"snoAffix":1829554},"bad":{"snoAffix":0}});
        let item = from_v1("5", &raw, &Catalog::default(), &mods).unwrap();
        assert_eq!(
            item.sno_affixes,
            [Some(1829554), None, Some(1829554), None, None]
        );
        assert_eq!(item.sno_item, None);
        assert_eq!(item.sno_affix, None);
    }

    #[test]
    fn duplicate_weapons_keep_source_order_even_without_power() {
        let target = json!({"slot":"剑","name":"同名","labels":[],"unresolved":0});
        let gear = json!({
            "6":{"name":"同名","itemType":"Sword","itemPower":900,"type":"uniqueItem","key":"U","mythic":true},
            "5":{"name":"同名","itemType":"Sword","itemPower":0,"type":"legendary","key":"A","transfiguredAspect":"B"}
        });
        let v = imported(gear.clone(), json!([target, target]), 1);
        let first = v.equipment(0).unwrap();
        assert_eq!(first.sno_item_type, Some(446796));
        assert_eq!(first.item_power, None);
        assert_eq!(first.sno_affix, None);
        assert_eq!(v.gear_affixes[1].item_power, Some(900));
        assert_eq!(v.gear_source(1), Some(("6", &gear["6"])));
        assert_eq!(v.source.unwrap().fields["gear"], gear);
    }

    #[test]
    fn missing_targets_and_unknown_types_do_not_shift_ring_positions() {
        let v = imported(
            json!({
                "0":{"name":"帽","itemPower":800,"mods":[]},
                "5":{"name":"新武器","itemType":"future","itemPower":900,"mods":[]},
                "9":{"name":"戒","itemPower":4294967296u64,"mods":[]},
                "10":{"name":"戒","itemPower":850,"mods":[],"type":"future","key":"X"},
                "99":{"name":"未知","itemPower":850,"mods":[]}
            }),
            json!([]),
            1,
        );
        let items: Vec<_> = v.equipped_items().collect();
        assert_eq!(items.len(), 4);
        assert_eq!(items[1].sno_item_type, None);
        assert_eq!(items[2].sno_item_type, Some(446836));
        assert_eq!(items[2].item_power, None);
        assert_eq!(v.gear_affixes.len(), 2);
        assert_eq!(v.equipment(0).unwrap().sno_item_type, Some(446830));
        assert_eq!(v.equipment(1).unwrap().sno_item_type, Some(446836));
        assert_eq!(v.equipment(1).unwrap().sno_item, None);
        assert_eq!(v.gear_source(1).unwrap().0, "10");
        assert!(v.equipment(2).is_none());
    }

    #[test]
    fn malformed_mods_cannot_steal_the_next_weapon_target() {
        let gear = json!({
            "5":{"name":"同名","itemType":"Sword","itemPower":800,"mods":{}},
            "6":{"name":"同名","itemType":"Sword","itemPower":900,"mods":[]}
        });
        let v = imported(
            gear,
            json!([{"slot":"剑","name":"同名","labels":[],"unresolved":0}]),
            1,
        );
        assert_eq!(v.gear_affixes.len(), 1);
        assert_eq!(v.gear_source(0).unwrap().0, "6");
        assert_eq!(v.equipment(0).unwrap().item_power, Some(900));
    }

    #[test]
    fn incomplete_weapon_projection_does_not_guess_a_hand() {
        let gear = json!({
            "5":{"name":"同名","itemType":"Sword2H","itemPower":800,"mods":[]},
            "6":{"name":"同名","itemType":"TwoHandedSword","itemPower":900,"mods":[]}
        });
        let v = imported(
            gear,
            json!([{"slot":"双手剑","name":"同名","labels":[],"unresolved":0}]),
            1,
        );
        assert_eq!(v.equipped_items().count(), 2);
        assert_eq!(v.gear_affixes.len(), 1);
        assert!(v.gear_source(0).is_none());
        assert_eq!(v.gear_affixes[0].item_power, None);
    }

    #[test]
    fn unsupported_source_does_not_guess_equipment_from_labels() {
        let v = imported(
            json!({"0":{"name":"帽","itemPower":800,"mods":[]}}),
            json!([{"slot":"头盔","name":"帽","labels":[],"unresolved":0}]),
            2,
        );
        assert!(v.equipment(0).is_none());
        assert_eq!(v.gear_affixes[0].item_power, None);
    }
}
