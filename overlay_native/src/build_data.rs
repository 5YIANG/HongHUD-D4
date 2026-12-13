use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

#[path = "mercenary.rs"]
pub(crate) mod mercenary;
#[path = "class_mechanics.rs"]
pub(crate) mod class_mechanics;
#[path = "gear_effects.rs"]
pub(crate) mod gear_effects;
#[path = "consumables.rs"]
pub(crate) mod consumables;
#[path = "gear_sockets.rs"]
pub(crate) mod gear_sockets;
#[path = "gear_runes.rs"]
pub(crate) mod gear_runes;

#[derive(Debug, Clone, Deserialize)]
pub struct BuildData {
    pub bd: String,
    #[serde(default)]
    pub source: Option<BuildSource>,
    #[serde(rename = "coreAffixes", default)]
    pub core_affixes: Vec<String>,
    #[allow(dead_code)]
    pub title: String,
    #[serde(rename = "class", default)]
    pub class_name: String,
    #[serde(rename = "classCatalog", default)]
    pub(crate) class_catalog: serde_json::Value,
    #[serde(default, rename = "mercenaryCatalog", deserialize_with = "mercenary::read_catalog")]
    mercenary: mercenary::Catalog,
    #[serde(default)]
    pub hubs: Vec<BuildHub>,
    #[serde(rename = "paragonBoards", default)]
    pub paragon_boards: HashMap<String, ParagonDefinition>,
    #[serde(rename = "paragonCatalogComplete", default)]
    pub paragon_catalog_complete: bool,
    #[serde(
        default,
        rename = "warplanCatalog",
        deserialize_with = "read_warplan_catalog"
    )]
    pub warplan_catalog: Vec<WarplanBranch>,
    #[serde(rename = "affixVocabulary", default)]
    pub affix_vocabulary: Vec<String>,
    #[serde(default, rename = "gearEffects", deserialize_with = "gear_effects::read_catalog")]
    gear_effects: gear_effects::Catalog,
    #[serde(default, rename = "gearSockets", deserialize_with = "gear_sockets::read_catalog")]
    gear_sockets: gear_sockets::Catalog,
    #[serde(default, rename = "charmCatalog")]
    charm_catalog: serde_json::Value,
    #[serde(default, rename = "gearMods")]
    pub(crate) gear_mods: serde_json::Value,
    pub variants: Vec<BuildVariant>,
}

// v1 describes one public snapshot. The old display projections below are not
// reversible: e.g. a single label may refer to two different affix keys.
#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct BuildSource {
    pub version: u32,
    pub revision: String,
    pub season: Option<u32>,
    pub channel: Option<String>,
    pub catalogs: HashMap<String, String>,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VariantSource {
    pub number: usize,
    pub name: Option<String>,
    // Preserve map keys, arrays (including duplicates), null and absent values.
    // Modules interpret their own fields only when needed, outside the frame loop.
    #[serde(flatten)]
    pub fields: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BuildHub {
    pub icon: u32,
    pub x: f32,
    pub y: f32,
    pub distinctive: bool,
    #[serde(default)]
    pub unique_icon: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BuildVariant {
    pub name: String,
    #[serde(default)]
    pub source: Option<VariantSource>,
    #[serde(rename = "totalPoints")]
    #[allow(dead_code)]
    pub total_points: u32,
    #[serde(default)]
    pub unmatched: u32,
    pub nodes: Vec<SkillNode>,
    #[serde(default)]
    pub paragon: Vec<ParagonBoard>,
    #[serde(rename = "paragonTopologyComplete", default)]
    pub paragon_topology_complete: bool,
    #[serde(rename = "gearAffixes", default)]
    pub gear_affixes: Vec<GearAffixes>,
    // Index of each resolved target into the original variant's gear map.
    #[serde(skip)]
    gear_slots: Vec<Option<&'static str>>,
    #[serde(skip)]
    class_hint: Option<String>,
    #[serde(skip)]
    pub(crate) skill_plan: Option<Box<SkillPlan>>,
}

// Resolved author targets only. Observed skills, ranks and hover state
// always come from the current frame and never enter a desktop snapshot.
#[derive(Debug, Clone)]
pub(crate) struct SkillGoal {
    pub name: String,
    pub icon: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct SkillReward {
    pub name: String,
    pub icon: u32,
    pub branch: bool,
    pub points: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct SkillPlan {
    pub class: String,
    pub requested: usize,
    pub slots: [Option<SkillGoal>; 6],
    pub rewards: HashMap<u32, Option<SkillReward>>,
}

// The catalog describes all nodes for registration, including unselected
// alternatives and unspendable joints. A variant supplies only its targets.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct WarplanBranch {
    pub key: String,
    pub name: String,
    pub icon: u32,
    pub root_icon: u32,
    pub max_points: u32,
    pub rules_version: u32,
    pub nodes: Vec<WarplanNode>,
    pub edges: Vec<[u32; 2]>, // Undirected pairs of branch-local node IDs.
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct WarplanNode {
    pub id: u32,
    #[serde(rename = "type")]
    pub kind: String,
    pub x: f32,
    pub y: f32,
    pub name: Option<String>,
    pub ranks: Option<u32>,
    pub required_level: Option<u32>,
    pub group: Option<u32>,
    pub no_cost: Option<bool>,
    pub power_id: Option<u32>,
    pub icon: Option<u32>,
}

impl WarplanBranch {
    fn valid(&self) -> bool {
        if self.rules_version != 2
            || self.key.is_empty()
            || self.name.is_empty()
            || self.max_points == 0
            || self.nodes.len() < 2
        {
            return false;
        }
        let mut graph = HashMap::new();
        let mut roots = 0;
        for node in &self.nodes {
            if !node.x.is_finite()
                || !node.y.is_finite()
                || graph.insert(node.id, Vec::new()).is_some()
            {
                return false;
            }
            match node.kind.as_str() {
                "root" => roots += 1,
                "joint" => {}
                "passive" | "choice"
                    if node.name.as_ref().is_some_and(|s| !s.is_empty())
                        && node.ranks.is_some_and(|r| r > 0) => {}
                _ => return false,
            }
        }
        let mut pairs = HashSet::new();
        for &[a, b] in &self.edges {
            if a == b || !pairs.insert((a.min(b), a.max(b))) {
                return false;
            }
            let Some(left) = graph.get_mut(&a) else {
                return false;
            };
            left.push(b);
            let Some(right) = graph.get_mut(&b) else {
                return false;
            };
            right.push(a);
        }
        let mut pending = vec![self.nodes[0].id];
        while let Some(id) = pending.pop() {
            if let Some(adjacent) = graph.remove(&id) {
                pending.extend(adjacent);
            }
        }
        roots == 1 && graph.is_empty()
    }
}

// Validate once when opening a session. A broken or ambiguous catalog branch
// in a cached snapshot must not invalidate other branches or equipment.
fn read_warplan_catalog<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Vec<WarplanBranch>, D::Error> {
    let data = serde_json::Value::deserialize(d)?;
    let Some(rows) = data.as_array() else {
        return Ok(Vec::new());
    };
    let mut keys = HashSet::new();
    let mut duplicates = HashSet::new();
    for key in rows.iter().filter_map(|row| row.get("key")?.as_str()) {
        if !keys.insert(key) {
            duplicates.insert(key);
        }
    }
    Ok(rows
        .iter()
        .filter_map(|row| WarplanBranch::deserialize(row).ok())
        .filter(|branch| !duplicates.contains(branch.key.as_str()) && branch.valid())
        .collect())
}

impl BuildVariant {
    pub(crate) fn gear_source(&self, target_index: usize) -> Option<(&'static str, &serde_json::Value)> {
        let slot = self.gear_slots.get(target_index).copied().flatten()?;
        let item = self.source.as_ref()?.fields.get("gear")?.get(slot)?;
        Some((slot, item))
    }

    // No iteration order is an author sequence.
    // An incomplete branch must never look like a smaller, completed plan.
    pub fn warplan_targets(&self, branch: &WarplanBranch) -> Option<HashMap<u32, u32>> {
        let raw = self
            .source
            .as_ref()?
            .fields
            .get("warplan")?
            .get(&branch.key)?
            .as_object()?;
        let mut targets = HashMap::new();
        let mut total = 0u32;
        for (key, value) in raw {
            let id: u32 = key.parse().ok()?;
            let node = branch.nodes.iter().find(|node| node.id == id)?;
            let points = u32::try_from(value.as_u64()?).ok()?;
            if id.to_string() != *key
                || !matches!(node.kind.as_str(), "passive" | "choice")
                || points > node.ranks?
            {
                return None;
            }
            if points > 0 {
                total = total.checked_add(points)?;
                targets.insert(id, points);
            }
        }
        (total > 0 && total <= branch.max_points).then_some(targets)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct GearAffixes {
    pub slot: String,
    pub name: String,
    pub labels: Vec<String>,
    pub unresolved: usize,
    // Derived only from the selected variant's original gear (v1).
    #[serde(skip)]
    pub item_power: Option<u32>,
    #[serde(skip)]
    pub(crate) effects: Option<std::sync::Arc<gear_effects::Plan>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ParagonDefinition {
    pub name: String,
    pub cells: Vec<u8>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ParagonBoard {
    pub id: String,
    pub rotation: u8,
    pub selected: Vec<[u8; 2]>,
    pub glyphs: Vec<ParagonGlyph>,
    pub connection: Option<ParagonConnection>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ParagonConnection {
    pub parent: String,
    pub direction: [i32; 2],
}

#[derive(Debug, Clone, Deserialize)]
pub struct ParagonGlyph {
    pub cell: [u8; 2],
    pub name: String,
    pub rank: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SkillNode {
    pub id: u32,
    pub name: String,
    pub kind: String, // "skill" | "major" | "minor"
    pub points: u32,
    #[serde(rename = "maxRanks")]
    pub max_ranks: u32,
    pub x: f32,
    pub y: f32,
}

pub(crate) fn class_label(class: &str) -> &str {
    match class {
        "Barbarian" => "野蛮人",
        "Druid" => "德鲁伊",
        "Necromancer" => "死灵法师",
        "Rogue" => "游侠",
        "Sorcerer" => "巫师",
        "Spiritborn" => "魂灵师",
        "Paladin" => "圣骑士",
        "Warlock" => "术士",
        other => other,
    }
}

impl BuildData {
    // Resolve once per import, including old v1 caches with no power
    // projection. Keep the raw slot keys, values and mods unchanged.
    pub(crate) fn with_item_power(mut self) -> Self {
        // Only the original bundled, unversioned format omitted its class.
        if self.source.is_none() && self.class_name.is_empty() {
            self.class_name = "Barbarian".to_owned();
        }
        if self.source.as_ref().map(|source| source.version) != Some(1) {
            return self;
        }
        let catalog: serde_json::Value =
            serde_json::from_str(include_str!("../../desktop_native/src/catalog.json"))
                .expect("equipment slot catalog");
        for variant in &mut self.variants {
            let Some(gear) = variant.source.as_ref()
                .and_then(|source| source.fields.get("gear"))
                .and_then(|gear| gear.as_object()) else { continue };
            // Same numeric order and known weapon slots as read_build.js.
            // Equal weapon names consume successive targets, even when an
            // earlier slot has no power. Never infer one from a neighbour.
            let targets = &mut variant.gear_affixes;
            let slots = &mut variant.gear_slots;
            *slots = vec![None; targets.len()];
            for key in ["0", "1", "2", "3", "4", "5", "6", "8", "9", "10", "12", "13"] {
                let Some(item) = gear.get(key) else { continue };
                let Some(name) = item["name"].as_str().filter(|s| !s.is_empty()) else { continue };
                let slot = if matches!(key, "5" | "6" | "12" | "13") {
                    item["itemType"].as_str().and_then(|ty| catalog["types"][ty].as_str())
                } else {
                    catalog["slots"][key].as_str()
                };
                let Some(slot) = slot else { continue };
                let power = item["itemPower"].as_u64()
                    .and_then(|value| u32::try_from(value).ok()).filter(|&value| value != 0);
                if let Some((origin, target)) = slots.iter_mut().zip(targets.iter_mut())
                    .find(|(origin, target)| origin.is_none() && target.slot == slot && target.name == name)
                {
                    *origin = Some(key);
                    target.item_power = power;
                } else if power.is_some() && item["mods"].as_array().is_some_and(Vec::is_empty) {
                    // The original affix projection omitted empty unique armor.
                    slots.push(Some(key));
                    targets.push(GearAffixes {
                        slot: slot.into(), name: name.into(), labels: vec![],
                        unresolved: 0, item_power: power, effects: None,
                    });
                }
            }
        }
        // Resolve once from the original slot. A pending scan keeps its own
        // immutable selection across a later variant change.
        for v in 0..self.variants.len() {
            for i in 0..self.variants[v].gear_affixes.len() {
                let plan = self.gear_effects(v, i).map(|e| std::sync::Arc::new(e.into()));
                self.variants[v].gear_affixes[i].effects = plan;
            }
        }
        self
    }

    pub fn warplan_branch(&self, key: &str) -> Option<&WarplanBranch> {
        self.warplan_catalog.iter().find(|b| b.key == key)
    }

    pub fn has_guidance(&self, variant: &BuildVariant) -> bool {
        (variant.unmatched == 0 && !variant.nodes.is_empty())
            || !variant.paragon.is_empty()
            || !variant.gear_affixes.is_empty()
            || (self.class_name == "Barbarian" && variant.class_hint.is_some())
            || self
                .warplan_catalog
                .iter()
                .any(|b| variant.warplan_targets(b).is_some())
    }

    pub fn class_label(&self) -> &str {
        class_label(&self.class_name)
    }

    pub fn load(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let txt = fs::read_to_string(path)?;
        let data: BuildData = serde_json::from_str(&txt)?;
        data.validate()?;
        Ok(data)
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !(1..=256).contains(&self.variants.len()) {
            return Err("配装方案数量无效");
        }
        if let Some(source) = &self.source {
            if source.version != 1 || source.revision.is_empty() || self.class_name.is_empty() {
                return Err("配装来源版本无效");
            }
            for (index, variant) in self.variants.iter().enumerate() {
                let original = variant.source.as_ref().ok_or("方案来源缺失")?;
                if original.number != index + 1
                    || original
                        .name
                        .as_deref()
                        .is_some_and(|name| !name.is_empty() && name != variant.name)
                {
                    return Err("方案顺序或名称不符");
                }
            }
        } else if self.variants.iter().any(|v| v.source.is_some()) {
            return Err("配装来源缺失");
        }
        if !self.hubs.is_empty()
            && (self.hubs.len() != 6 || !self.hubs.iter().any(|hub| hub.distinctive))
        {
            return Err("技能树定位模板不完整");
        }
        Ok(())
    }

    pub fn validate_selection(&self, index: usize) -> Result<(), &'static str> {
        self.validate()?;
        self.variants.get(index).ok_or("方案序号越界")?;
        Ok(())
    }
}

#[cfg(test)]
mod warplan_tests {
    use super::*;
    use serde_json::{json, Value};

    fn sample() -> Value {
        let branch = |key: &str, label: &str, ranks| {
            json!({
                "key":key, "name":key, "rulesVersion":2, "icon":17, "rootIcon":18, "maxPoints":7,
                "nodes":[{"id":565,"type":"root","x":0,"y":-1200},
                         {"id":550,"type":"passive","name":label,"ranks":ranks,"x":-800,"y":-720}],
                "edges":[[565,550]]
            })
        };
        json!({
            "bd":"test", "title":"test", "class":"Barbarian",
            "source":{"version":1,"revision":"abc","catalogs":{},"issues":[]},
            "warplanCatalog":[branch("A","甲",3),branch("B","乙",1)],
            "variants":[
                {"name":"v","totalPoints":0,"nodes":[],"source":{"number":1,
                    "warplan":{"A":{"550":2},"B":{"550":1}}}},
                {"name":"v","totalPoints":0,"nodes":[],"source":{"number":2,
                    "warplan":{"A":{"550":1}}}}
            ]
        })
    }

    #[test]
    fn warplan_targets_keep_branch_identity_and_author_ranks_across_variants() {
        let build: BuildData = serde_json::from_value(sample()).unwrap();
        build.validate_selection(1).unwrap();
        assert!(build.has_guidance(&build.variants[0]));
        let a = build.warplan_branch("A").unwrap();
        let b = build.warplan_branch("B").unwrap();
        assert_eq!(a.nodes[1].name.as_deref(), Some("甲"));
        assert_eq!(b.nodes[1].name.as_deref(), Some("乙"));
        assert_eq!(build.variants[0].warplan_targets(a).unwrap()[&550], 2);
        assert_eq!(build.variants[0].warplan_targets(b).unwrap()[&550], 1);
        assert_eq!(build.variants[1].warplan_targets(a).unwrap()[&550], 1);
        assert!(build.variants[1].warplan_targets(b).is_none());
    }

    #[test]
    fn unknown_targets_never_turn_into_partial_highlights() {
        for picks in [
            json!({"550":1,"999":1}),
            json!({"565":1}),
            json!({"550":4}),
            json!({"0550":1}),
            json!({"550":0}),
            json!({"550":-1}),
            json!({}),
            Value::Null,
        ] {
            let mut raw = sample();
            raw["variants"][0]["source"]["warplan"]["A"] = picks;
            let build: BuildData = serde_json::from_value(raw).unwrap();
            let first = &build.variants[0];
            assert!(first
                .warplan_targets(build.warplan_branch("A").unwrap())
                .is_none());
            assert!(first
                .warplan_targets(build.warplan_branch("B").unwrap())
                .is_some());
            assert!(build.variants[1]
                .warplan_targets(build.warplan_branch("A").unwrap())
                .is_some());
        }
    }

    #[test]
    fn missing_or_ambiguous_catalog_in_cache_only_disables_affected_branches() {
        let mut raw = sample();
        for bad in [
            json!([[0, 1]]),
            json!([]),
            json!([[565, 550], [550, 565]]),
            json!("bad"),
        ] {
            raw["warplanCatalog"][0]["edges"] = bad;
            let build: BuildData = BuildData::deserialize(&raw).unwrap();
            build.validate().unwrap();
            assert!(build.warplan_branch("A").is_none());
            assert!(build.warplan_branch("B").is_some());
        }
        // A malformed duplicate key invalidates even a second well-formed entry.
        raw["warplanCatalog"]
            .as_array_mut()
            .unwrap()
            .push(sample()["warplanCatalog"][0].clone());
        let duplicate = BuildData::deserialize(&raw).unwrap();
        assert!(duplicate.warplan_branch("A").is_none());
        assert!(duplicate.warplan_branch("B").is_some());
        raw.as_object_mut().unwrap().remove("warplanCatalog");
        let legacy: BuildData = serde_json::from_value(raw).unwrap();
        legacy.validate().unwrap();
        assert!(legacy.warplan_catalog.is_empty());
        assert!(!legacy.has_guidance(&legacy.variants[0]));
        assert_eq!(
            legacy.variants[0].source.as_ref().unwrap().fields["warplan"]["A"]["550"],
            2
        );
    }

    #[test]
    #[ignore = "requires the desktop round trip in D4_IMPORT_EXPORT"]
    fn warplan_catalog_and_targets_survive_desktop_round_trip() {
        let dir = std::env::var_os("D4_IMPORT_EXPORT").unwrap();
        let (mut variants, mut planned, mut trees, mut nodes, mut points) = (0, 0, 0, 0, 0);
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let selection: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            let build = BuildData::deserialize(&selection["build"]).unwrap();
            let index = selection["variant"].as_u64().unwrap() as usize;
            build.validate_selection(index).unwrap();
            let variant = &build.variants[index];
            let raw = variant.source.as_ref().unwrap().fields["warplan"]
                .as_object()
                .unwrap();
            variants += 1;
            if !raw.is_empty() {
                planned += 1;
                assert_eq!(build.warplan_catalog.len(), 9);
            }
            for (key, choices) in raw {
                let branch = build.warplan_branch(key).unwrap();
                let targets = variant.warplan_targets(branch).unwrap();
                assert_eq!(targets.len(), choices.as_object().unwrap().len());
                for (id, rank) in &targets {
                    assert_eq!(choices[id.to_string()], *rank);
                }
                trees += 1;
                nodes += targets.len();
                points += targets.values().sum::<u32>();
            }
        }
        assert_eq!(
            (variants, planned, trees, nodes, points),
            (55, 37, 295, 2107, 3829)
        );
    }
}
