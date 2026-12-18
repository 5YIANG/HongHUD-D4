//! The author's choices are per variant. Node ids are local to the member,
//! not skill ids or coordinates on the player's screen.
use super::BuildData;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Skill {
    pub id: u32,
    pub key: String,
    pub name: String,
    pub icon: u32,
    pub active: bool,
    pub ranks: u32,
    #[serde(rename = "char")]
    pub owner: String,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Node {
    pub id: u32,
    pub key: String,
    pub section: u32,
    pub group: u32,
    pub no_interact: bool,
    pub active_rank: u32,
    pub total_rank: u32,
    pub global_req: u32,
    #[serde(default)]
    pub pre_req: Vec<u32>,
    #[serde(default)]
    pub choice: Vec<u32>,
    pub left: i32,
    pub top: i32,
    pub skill: Skill,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Member {
    pub key: String,
    pub name: String,
    #[serde(rename = "typeName")]
    pub type_name: String,
    pub nodes: Vec<Node>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Opportunity {
    pub key: String,
    pub icon: u32,
    pub desc: String,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Catalog {
    members: Vec<Member>,
    opportunities: Vec<Opportunity>,
}

impl Member {
    fn valid(&self) -> bool {
        if self.name.trim().is_empty()
            || self.type_name.trim().is_empty()
            || self.nodes.len() > 128
            || self.nodes.iter().filter(|n| n.section == 0).count() != 1
        {
            return false;
        }
        let mut ids = HashSet::new();
        let mut keys = HashSet::new();
        let mut skills = HashSet::new();
        self.nodes.iter().all(|n| {
            let s = &n.skill;
            s.owner == self.key
                && !s.name.trim().is_empty()
                && !n.key.is_empty()
                && n.key == s.key
                && ids.insert(n.id)
                && keys.insert(&n.key)
                && skills.insert(s.id)
                && s.id != 0
                && s.icon != 0
                && n.total_rank > 0
                && n.total_rank == s.ranks
                && n.active_rank <= n.total_rank
                && n.no_interact == (n.section == 0)
                && (n.global_req == 0 || !n.pre_req.is_empty())
                && n.choice.iter().all(|&id| {
                    id != n.id
                        && self.nodes.iter().any(|o| {
                            o.id == id && o.section == n.section && o.choice.contains(&n.id)
                        })
                })
                && n.pre_req.iter().all(|&id| {
                    self.nodes
                        .iter()
                        .any(|o| o.id == id && o.section < n.section)
                })
        })
    }

    fn selected(&self, spent: &Value) -> Option<Vec<Pick<'_>>> {
        let mut picks = Vec::new();
        for (key, points) in spent.as_object()? {
            let rank = u32::try_from(points.as_u64()?).ok()?;
            if rank == 0 {
                continue;
            }
            let node = self
                .nodes
                .iter()
                .find(|n| n.key == *key && rank <= n.total_rank)?;
            picks.push(Pick { node, rank });
        }
        picks.sort_unstable_by_key(|p| (p.node.section, p.node.id));
        for p in &picks {
            let n = p.node;
            let before: u64 = picks
                .iter()
                .filter(|o| !o.node.no_interact && o.node.section < n.section)
                .map(|o| u64::from(o.rank))
                .sum();
            // The alternatives in pre_req are disjunctive. A free trait
            // never satisfies global points or a player action.
            if before < u64::from(n.global_req)
                || (!n.pre_req.is_empty() && !picks.iter().any(|o| n.pre_req.contains(&o.node.id)))
                || picks.iter().any(|o| n.choice.contains(&o.node.id))
            {
                return None;
            }
        }
        Some(picks)
    }
}

// A malformed optional member must not invalidate equipment or a different
// member. A duplicated key stays ambiguous even if one copy cannot decode.
pub(super) fn read_catalog<'de, D: Deserializer<'de>>(d: D) -> Result<Catalog, D::Error> {
    fn unique<T: serde::de::DeserializeOwned>(v: &Value) -> Vec<T> {
        let Some(rows) = v.as_array().filter(|r| r.len() <= 64) else {
            return vec![];
        };
        rows.iter()
            .filter(|r| {
                r["key"].as_str().is_some_and(|k| !k.trim().is_empty())
                    && rows.iter().filter(|o| o["key"] == r["key"]).count() == 1
            })
            .filter_map(|r| T::deserialize(r).ok())
            .collect()
    }
    let raw = Value::deserialize(d)?;
    Ok(Catalog {
        members: unique(&raw["members"])
            .into_iter()
            .filter(Member::valid)
            .collect(),
        opportunities: unique::<Opportunity>(&raw["opportunities"])
            .into_iter()
            .filter(|o| o.icon != 0 && !o.desc.trim().is_empty())
            .collect(),
    })
}

#[derive(Debug)]
pub(crate) struct Pick<'a> {
    pub node: &'a Node,
    pub rank: u32,
}

#[derive(Debug)]
pub(crate) struct Support<'a> {
    pub member: &'a Member,
    pub skill: &'a Node,
    pub opportunity: Option<&'a Opportunity>,
}

#[derive(Debug, Default)]
pub(crate) struct Plan<'a> {
    pub primary: Option<&'a Member>,
    pub selected: Vec<Pick<'a>>,
    pub support: Option<Support<'a>>,
    pub detached_opportunity: bool,
    pub incomplete: bool,
}

#[derive(Clone, Copy)]
pub(crate) enum Role {
    Primary,
    Reinforcement,
}

impl<'a> Plan<'a> {
    // Callers need independent evidence of the open tab, owner and unlock.
    // A name such as 嗜血 is shared by a passive and an active skill.
    pub(crate) fn action(
        &self,
        role: Role,
        owner: &str,
        node_id: u32,
        unlocked: Option<bool>,
    ) -> Option<&'a Node> {
        if unlocked != Some(true) {
            return None;
        }
        let node = match role {
            Role::Primary => self.selected.iter().find(|p| p.node.id == node_id)?.node,
            Role::Reinforcement => self.support.as_ref()?.skill,
        };
        (owner == node.skill.owner && node.id == node_id && !node.no_interact).then_some(node)
    }
}

impl BuildData {
    // Resolve on selection, not per frame. Absent or empty plans never inherit
    // a previous member, support skill or trigger.
    pub(crate) fn mercenary_plan(&self, variant: usize) -> Option<Plan<'_>> {
        let source = self.variants.get(variant)?.source.as_ref()?;
        if self.source.as_ref()?.version != 1 || source.number != variant + 1 {
            return None;
        }
        let m = source.fields.get("mercenary")?;
        if m.is_null() || m.as_object().is_some_and(|o| o.is_empty()) {
            return None;
        }
        let mut plan = Plan::default();
        let member = |key: &Value| self.mercenary.members.iter().find(|m| key == &m.key);
        let Some(primary) = member(&m["primary"]) else {
            plan.incomplete = true;
            return Some(plan);
        };
        plan.primary = Some(primary);
        match primary.selected(&m["spentMap"]) {
            Some(picks) => plan.selected = picks,
            None => plan.incomplete = true,
        }
        let empty = |v: &Value| v.is_null() || v == "";
        if empty(&m["reinforcement"]) && empty(&m["skill"]) {
            // 25At/6 retains a trigger after the author cleared support.
            plan.detached_opportunity = !empty(&m["opportunity"]);
            return Some(plan);
        }
        let support = member(&m["reinforcement"])
            .filter(|r| r.key != primary.key)
            .and_then(|r| {
                let skill = r
                    .nodes
                    .iter()
                    .find(|n| m["skill"] == n.key && n.skill.active && !n.no_interact)?;
                let opportunity = self
                    .mercenary
                    .opportunities
                    .iter()
                    .find(|o| m["opportunity"] == o.key);
                Some(Support {
                    member: r,
                    skill,
                    opportunity,
                })
            });
        plan.incomplete |= support
            .as_ref()
            .is_none_or(|s| !empty(&m["opportunity"]) && s.opportunity.is_none());
        plan.support = support;
        Some(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn sample() -> Value {
        serde_json::from_str(include_str!("../../../test/baselines/mercenary-11.json")).unwrap()
    }
    fn load(data: &Value, id: &str) -> Value {
        let original = data["plans"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["bd"] == id)
            .unwrap();
        let variants:Vec<_>=original["choices"].as_array().unwrap().iter().enumerate()
            .map(|(i,p)|json!({"source":{"number":i+1,"mercenary":p},"name":"test","nodes":[],"totalPoints":0})).collect();
        json!({"bd":id,"title":"test","source":{"version":1,"revision":original["revision"],"catalogs":{"mercenary":data["url"]},"issues":[]},
            "variants":variants,"mercenaryCatalog":data["catalog"]})
    }
    fn parse(v: &Value) -> BuildData {
        BuildData::deserialize(v).unwrap()
    }

    #[test]
    fn public_mercenary_variants_and_support_gaps() {
        let raw = sample();
        let mut counts = [0; 8];
        for entry in raw["plans"].as_array().unwrap() {
            let b = parse(&load(&raw, entry["bd"].as_str().unwrap()));
            for i in 0..b.variants.len() {
                counts[0] += 1;
                let Some(plan) = b.mercenary_plan(i) else {
                    counts[1] += 1;
                    continue;
                };
                assert!(!plan.incomplete, "{} {}", b.bd, i + 1);
                counts[2] += 1;
                assert_eq!(
                    plan.selected
                        .iter()
                        .map(|n| n.node.section)
                        .collect::<Vec<_>>(),
                    [0, 1, 2, 3, 4]
                );
                counts[3] += plan.selected.len();
                counts[4] += plan.selected.iter().filter(|n| !n.node.no_interact).count();
                counts[5] += usize::from(plan.support.is_some());
                counts[6] += usize::from(
                    plan.support
                        .as_ref()
                        .is_some_and(|s| s.opportunity.is_some()),
                );
                if plan.detached_opportunity {
                    assert_eq!((b.bd.as_str(), i + 1), ("25At", 6));
                    assert!(plan.support.is_none());
                    counts[7] += 1;
                }
            }
        }
        assert_eq!(counts, [55, 3, 52, 260, 208, 46, 37, 1]);
    }

    #[test]
    fn local_nodes_require_owner_tab_and_unlock() {
        let raw = sample();
        let b = parse(&load(&raw, "25BM"));
        let p = b.mercenary_plan(4).unwrap();
        let member = p.primary.unwrap();
        assert_eq!(member.name, "拉赫尔");
        assert_eq!(
            p.selected.iter().map(|n| n.node.id).collect::<Vec<_>>(),
            [0, 2, 5, 9, 15]
        );
        let s = p.support.as_ref().unwrap();
        assert_eq!(s.member.name, "瓦尔亚纳");
        assert_eq!(s.opportunity.unwrap().icon, 3062347201);
        assert_eq!(s.skill.skill.name, "嗜血");
        assert_eq!(s.skill.id, 7);
        assert!(p
            .action(Role::Primary, &member.key, 0, Some(true))
            .is_none());
        let node = p.action(Role::Primary, &member.key, 9, Some(true)).unwrap();
        assert_eq!((node.left, node.top, node.group), (1110, 590, 3));
        assert_eq!(node.skill.name, "堡垒");
        assert!(p
            .action(Role::Reinforcement, &s.member.key, 7, Some(true))
            .is_some());
        assert!(p
            .action(Role::Reinforcement, &s.member.key, 12, Some(true))
            .is_none());
        assert!(p
            .action(Role::Primary, &s.member.key, 9, Some(true))
            .is_none());
        assert!(p
            .action(Role::Reinforcement, &member.key, 9, Some(true))
            .is_none());
        for lock in [None, Some(false)] {
            assert!(p.action(Role::Primary, &member.key, 9, lock).is_none());
            assert!(p
                .action(Role::Reinforcement, &s.member.key, 7, lock)
                .is_none());
        }
        let other = parse(&load(&raw, "25Cq"));
        let q = other.mercenary_plan(3).unwrap();
        assert_eq!(q.primary.unwrap().name, "苏波");
        assert_eq!(
            q.selected.iter().map(|n| n.node.id).collect::<Vec<_>>(),
            [0, 2, 5, 10, 18]
        );
        assert_eq!(
            q.support.unwrap().opportunity.unwrap().key,
            "Opportunity_Cast_When_Health_Low"
        );
        let empty = parse(&load(&raw, "25xz"));
        assert!(empty.mercenary_plan(5).is_none());
        assert!(b.mercenary_plan(6).is_none());
    }

    #[test]
    fn broken_branches_never_supply_related_or_cross_role_targets() {
        let valid = load(&sample(), "25BM");
        for (key, n) in [
            ("NPC_Mercenary_ShieldBearer_PassiveB2", 1),
            ("NPC_Mercenary_ShieldBearer_PassiveB1", 0),
            ("NPC_Mercenary_ShieldBearer_GroundSlam", 2),
            ("Mercenary_BerserkerCrone_Bloodthirst", 1),
            ("missing", 1),
        ] {
            let mut v = valid.clone();
            v["variants"][4]["source"]["mercenary"]["spentMap"][key] = json!(n);
            let b = parse(&v);
            let p = b.mercenary_plan(4).unwrap();
            assert!(
                p.incomplete && p.selected.is_empty() && p.support.is_some(),
                "{key}"
            );
        }
        for (field, val) in [
            ("reinforcement", "Mercenary_ShieldBearer"),
            ("skill", "NPC_Mercenary_BerserkerCrone_passiveA4"),
            ("skill", "NPC_Mercenary_ShieldBearer_Provoke"),
        ] {
            let mut v = valid.clone();
            v["variants"][4]["source"]["mercenary"][field] = json!(val);
            let b = parse(&v);
            let p = b.mercenary_plan(4).unwrap();
            assert!(p.incomplete && p.support.is_none() && p.selected.len() == 5);
        }
        let mut v = valid.clone();
        v["variants"][4]["source"]["mercenary"]["opportunity"] = json!("unknown");
        let b = parse(&v);
        let p = b.mercenary_plan(4).unwrap();
        assert!(p.incomplete && p.support.unwrap().opportunity.is_none());
        v["variants"][4]["source"]["number"] = json!(2);
        assert!(parse(&v).mercenary_plan(4).is_none());
    }

    #[test]
    fn invalid_catalog_does_not_break_import_or_resolve_a_duplicate() {
        let valid = load(&sample(), "25BM");
        for broken in [Value::Null, json!(false), json!({"members":[]})] {
            let mut v = valid.clone();
            v["mercenaryCatalog"] = broken;
            let b = parse(&v);
            let p = b.mercenary_plan(4).unwrap();
            assert!(p.incomplete && p.support.is_none() && p.primary.is_none());
        }
        let mut v = valid;
        let members = v["mercenaryCatalog"]["members"].as_array_mut().unwrap();
        let copy = members
            .iter()
            .find(|m| m["name"] == "瓦尔亚纳")
            .unwrap()
            .clone();
        members.push(copy);
        let b = parse(&v);
        let p = b.mercenary_plan(4).unwrap();
        assert!(p.incomplete && p.support.is_none() && p.selected.len() == 5);
    }
}
