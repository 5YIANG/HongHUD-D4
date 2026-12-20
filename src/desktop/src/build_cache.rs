//! Selection is an index into one immutable import, never an identity across revisions.
use super::{atomic_bytes, build_data::BuildData, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{fs, io, path::Path};

const COMPLETE: &str = "last-complete.json";
const LAST: &str = "last.json";

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
}

pub fn complete(build: &Value) -> bool {
    build["source"]["issues"]
        .as_array()
        .is_some_and(Vec::is_empty)
}

fn validate(build: &Value, allow_legacy: bool) -> Result<BuildData> {
    if !build["bd"].as_str().is_some_and(valid_id) || !build["title"].is_string() {
        return Err("配装编号或标题无效".into());
    }
    let parsed = BuildData::deserialize(build).map_err(|_| "配装或目录格式无效")?;
    parsed.validate()?;
    if (!allow_legacy || build.get("source").is_some())
        && (parsed.source.is_none() || !build["class"].is_string())
    {
        return Err("配装来源版本或内容无效，请重新导入".into());
    }
    Ok(parsed)
}

pub fn imported(home: &Path, id: &str, raw: &str) -> Result<Value> {
    let mut data: Value = serde_json::from_str(raw)?;
    if let Some(error) = data["error"].as_str() {
        return Err(error.to_owned().into());
    }
    let mut build = data.get_mut("build").ok_or("缺少配装数据")?.take();
    if build["bd"] != id {
        return Err("配装编号校验失败".into());
    }
    let parsed = validate(&build, false)?;
    if build.get("classCatalog").is_some() && (0..parsed.variants.len())
        .any(|i| parsed.class_plan(i).is_none_or(|plan| plan.incomplete)) {
        let issues = build["source"]["issues"].as_array_mut().unwrap();
        if !issues.iter().any(|v| v.as_str().is_some_and(|s| s.starts_with("职业机制"))) {
            issues.push(json!("职业机制的分组或武器分配未确认"));
        }
    }
    if (0..parsed.variants.len()).any(|i| parsed.mercenary_plan(i).is_some_and(|p| p.incomplete)) {
        let issues = build["source"]["issues"].as_array_mut().unwrap();
        if !issues.iter().any(|v| v.as_str().is_some_and(|s| s.starts_with("佣兵"))) {
            issues.push(json!("佣兵人选、技能分支或援兵时机未确认"));
        }
    }
    let (sockets, charms) = parsed.unresolved_inserts();
    for (incomplete, reason) in [(sockets, "装备插孔未完整解析"), (charms, "护身符未完整解析")] {
        if incomplete {
            let issues = build["source"]["issues"].as_array_mut().unwrap();
            if !issues.iter().any(|v| v == reason) {
                issues.push(json!(reason));
            }
        }
    }
    if parsed.has_unresolved_consumables() {
        let reason = "消耗品配置待核实，已保留原值";
        let issues = build["source"]["issues"].as_array_mut().unwrap();
        if !issues.iter().any(|v| v == reason) {
            issues.push(json!(reason));
        }
    }
    // Personal highlights only come from the local profile.
    build.as_object_mut().unwrap().remove("coreAffixes");
    apply_preferences(home, &mut build);
    Ok(build)
}

fn apply_preferences(home: &Path, build: &mut Value) {
    let id = build["bd"].as_str().unwrap();
    if let Ok(bytes) = fs::read(home.join(format!("core-{id}.json"))) {
        if let Ok(keys) = serde_json::from_slice::<Vec<String>>(&bytes) {
            build["coreAffixes"] = json!(keys);
        }
    }
}

// Derived for this panel only. Do not store or trust cached display text.
pub fn panel_guides(build: &Value) -> (Vec<Option<String>>, Value) {
    let Ok(parsed) = BuildData::deserialize(build) else { return (Vec::new(), json!({})) };
    let hints = (0..parsed.variants.len())
        .map(|i| parsed.class_plan(i).and_then(|p| p.summary()))
        .collect();
    // Use the overlay's validated catalog and branch-local targets. A missing
    // author entry and a rejected allocation must not share an empty state.
    let mut guides = json!({});
    for branch in &parsed.warplan_catalog {
        let plans: Vec<_> = parsed.variants.iter().map(|v| {
            if let Some(targets) = v.warplan_targets(branch) {
                json!(targets)
            } else if v.source.as_ref().and_then(|s| s.fields.get("warplan"))
                .is_some_and(|w| !w.is_null() && (!w.is_object() || w.get(&branch.key).is_some()))
            {
                json!(false)
            } else {
                Value::Null
            }
        }).collect();
        guides[&branch.key] = Value::Array(plans);
    }
    (hints, guides)
}

pub enum Request {
    Link(Option<usize>),
    Refresh,
}

impl Request {
    /// None means ask the player. The source has no persistent variant IDs.
    pub fn resolve(&self, next: &Value, current: &Value, active: usize) -> Result<Option<usize>> {
        let variants = next["variants"].as_array().ok_or("缺少变体")?;
        match self {
            Self::Link(Some(index)) if *index >= variants.len() => Err(format!(
                "此配装只有 {} 套方案，链接中的第 {} 套不存在。",
                variants.len(),
                index.saturating_add(1)
            )
            .into()),
            Self::Link(Some(index)) => Ok(Some(*index)),
            Self::Link(None) => Ok((variants.len() == 1).then_some(0)),
            Self::Refresh => {
                let unchanged = complete(next)
                    && next["bd"] == current["bd"]
                    && next["class"] == current["class"]
                    && ["revision", "season", "channel"]
                        .iter()
                        .all(|key| next["source"][key] == current["source"][key])
                    && variants
                        .get(active)
                        .is_some_and(|v| v["source"] == current["variants"][active]["source"]);
                Ok(unchanged.then_some(active))
            }
        }
    }
}

pub fn remember(home: &Path, build: &Value, variant: usize) -> io::Result<()> {
    let data = serde_json::to_vec(&json!({"build":build,"variant":variant}))?;
    if complete(build) {
        atomic_bytes(&home.join(COMPLETE), &data)?;
    }
    atomic_bytes(&home.join(LAST), &data)?;
    super::shelf::save(home, build, variant, &data)
}

fn load(home: &Path, name: &str) -> Option<(Value, usize)> {
    decode(home, &fs::read(home.join(name)).ok()?, name == COMPLETE)
}

pub(super) fn decode(home: &Path, data: &[u8], require_complete: bool) -> Option<(Value, usize)> {
    let mut data: Value = serde_json::from_slice(data).ok()?;
    let mut build = data.get_mut("build")?.take();
    let count = validate(&build, true).ok()?.variants.len();
    let index = usize::try_from(data["variant"].as_u64()?).ok()?;
    if index >= count || (require_complete && !complete(&build)) {
        return None;
    }
    apply_preferences(home, &mut build);
    Some((build, index))
}

pub fn backup(home: &Path) -> Option<(Value, usize)> {
    load(home, COMPLETE)
}

pub fn restore(home: &Path, current: &Value) -> Option<(Value, usize)> {
    current["bd"].as_str()
        .and_then(|id| super::shelf::open(home,id))
        .filter(|(b,_)| complete(b))
        .or_else(|| backup(home))
}

pub fn startup(home: &Path) -> Option<(Value, usize)> {
    load(home, LAST).or_else(|| backup(home))
}
