use super::{models_for, planned_boards};
use crate::desktop_session::Selection;
use std::{collections::BTreeMap, env, fs, path::PathBuf};

/// Replay the S16 desktop library export after selecting each variant. Set
/// D4_PLATFORM_REPLAY to the five saved build JSON files' directory and
/// D4_PLATFORM_ASSETS to the packaged data/assets directory with hub icons.
/// D4_S16_REPLAY=1 checks a multi-class export against each author's choices
/// instead of the fixed five-build fixture's endgame totals.
#[test]
#[ignore = "requires real S16 builds and the packaged hub templates"]
fn five_platform_desktop_builds_reach_overlay() {
    let multi = env::var("D4_S16_REPLAY").as_deref() == Ok("1");
    let root = env::var_os("D4_PLATFORM_REPLAY").expect("set D4_PLATFORM_REPLAY");
    let assets = PathBuf::from(env::var_os("D4_PLATFORM_ASSETS").expect("set D4_PLATFORM_ASSETS"));
    let mut counts = BTreeMap::new();
    let mut classes = BTreeMap::new();
    let mut warplan_only = 0;
    let mut partial = Vec::new();
    let mut paths: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    for path in paths {
        let build: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let platform = build["source"]["platform"].as_str().unwrap_or("D2Core");
        let variants = build["variants"].as_array().unwrap();
        *counts.entry(platform.to_owned()).or_insert(0) += variants.len();
        *classes
            .entry(build["class"].as_str().unwrap().to_owned())
            .or_insert(0) += variants.len();
        for (i, variant) in variants.iter().enumerate() {
            let label = format!("{platform} {} #{}", build["bd"], i + 1);
            let envelope = serde_json::json!({
                "revision": i + 1, "build_key": build["bd"],
                "build": build, "variant": i, "visible": true
            });
            let sel: Selection = serde_json::from_value(envelope).unwrap();
            sel.build.validate_selection(sel.variant).unwrap();
            let b = sel
                .build
                .with_item_power()
                .with_class_hints()
                .with_skill_plans();
            if i == 0 {
                assert!(
                    crate::load_skill_matcher(&assets, &assets, &b).is_some(),
                    "{label}"
                );
            }
            let v = &b.variants[sel.variant];
            if multi
                && platform == "Mobalytics"
                && variant["source"]["raw"]["id"] == "no-variant-id"
                && variant["source"]["raw"]["assignedSkills"].is_null()
                && v.nodes.is_empty()
            {
                // A guide-level war plan can have no build, gear, or bar.
                let plans = variant["source"]["warplan"].as_object().unwrap();
                assert!(
                    b.has_guidance(v) && v.total_points == 0 && !plans.is_empty(),
                    "{label}"
                );
                for (key, ranks) in plans {
                    let branch = b.warplan_catalog.iter().find(|p| &p.key == key).unwrap();
                    let targets = v
                        .warplan_targets(branch)
                        .unwrap_or_else(|| panic!("{label} {key}"));
                    assert_eq!(
                        serde_json::to_value(targets).unwrap(),
                        *ranks,
                        "{label} {key}"
                    );
                }
                warplan_only += 1;
                continue;
            }
            let original = v.source.as_ref().unwrap();
            let raw_slots = original
                .fields
                .get("gear")
                .and_then(|g| g.as_object())
                .map_or(0, |g| g.len());
            let selected: usize = v.paragon.iter().map(|p| p.selected.len()).sum();
            let models = models_for(&b);
            let plans = planned_boards(v, &models)
                .unwrap_or_else(|| panic!("{label}: broken board topology"));
            assert_eq!(plans.len(), v.paragon.len(), "{label}");
            for board in &v.paragon {
                let cells = &b.paragon_boards[&board.id].cells;
                for &[row, col] in &board.selected {
                    let (y, x) = (usize::from(row), usize::from(col));
                    assert!(
                        y < super::SIDE && x < super::SIDE && cells[y * super::SIDE + x] != 0,
                        "{label} {} ({row},{col})",
                        board.id
                    );
                }
            }
            // The seventh entry is an author's memo with a default start node.
            if platform == "D2Core" && v.name == "备忘录" {
                assert!(v.nodes.is_empty() && v.gear_affixes.is_empty() && raw_slots == 0);
                assert_eq!(selected, 1);
                continue;
            }
            let skill = v
                .skill_plan
                .as_ref()
                .unwrap_or_else(|| panic!("{label}: no skill plan"));
            let bar = skill.slots.iter().flatten().count();
            let bound = v
                .gear_affixes
                .iter()
                .enumerate()
                .filter(|(j, _)| v.gear_source(*j).is_some())
                .count();
            eprintln!(
                "{label}: skills={} bar={bar}/{} boards={} cells={selected} gear={bound}/{}/{}",
                v.nodes.len(),
                skill.requested,
                plans.len(),
                v.gear_affixes.len(),
                raw_slots
            );
            if multi {
                let source = &variant["source"];
                let points: u64 = source["skill"]
                    .as_object()
                    .unwrap()
                    .values()
                    .map(|rank| rank.as_u64().unwrap())
                    .sum();
                assert!(b.has_guidance(v) && selected > 0 && bound > 0, "{label}");
                assert_eq!(
                    plans.len(),
                    source["paragon"].as_object().unwrap().len(),
                    "{label}"
                );
                assert_eq!(
                    bound,
                    variant["gearAffixes"].as_array().unwrap().len(),
                    "{label}"
                );
                assert!(v.total_points > 0, "{label}");
                assert_eq!(points, u64::from(v.total_points), "{label}");
            } else {
                assert!(b.has_guidance(v) && selected > 1 && bound >= 8, "{label}");
                assert_eq!(v.total_points, 83, "{label}");
            }
            assert_eq!(v.unmatched, 0, "{label}");
            assert_eq!(
                v.nodes.iter().map(|n| n.points).sum::<u32>(),
                v.total_points,
                "{label}"
            );
            for n in &v.nodes {
                let reward = skill.rewards.get(&n.id).and_then(Option::as_ref);
                assert_eq!(
                    reward.map(|r| r.points),
                    Some(n.points),
                    "{label} skill {}",
                    n.id
                );
            }
            let expected = if multi {
                variant["source"]["equipSkills"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|entry| !entry.is_null())
                    .count()
            } else {
                6
            };
            assert!(expected > 0, "{label}");
            assert_eq!(skill.requested, expected, "{label}");
            if multi && bar != expected {
                let missing: Vec<_> = skill
                    .slots
                    .iter()
                    .enumerate()
                    .filter_map(|(j, slot)| slot.is_none().then_some(j))
                    .filter_map(|j| variant["source"]["equipSkills"][j]["key"].as_str())
                    .collect();
                partial.push(format!("{label}: {bar}/{expected}, {missing:?}"));
            } else {
                assert_eq!(bar, expected, "{label}");
            }
            for (j, target) in v.gear_affixes.iter().enumerate() {
                let (_, item) = v
                    .gear_source(j)
                    .unwrap_or_else(|| panic!("{label} gear {j}"));
                assert_eq!(item["name"], target.name, "{label} gear {j}");
                assert_eq!(
                    item["itemPower"].as_u64(),
                    target.item_power.map(u64::from),
                    "{label} gear {j}"
                );
            }
        }
    }
    if multi {
        eprintln!("S16 variants {counts:?}, classes {classes:?}, war plan only {warplan_only}");
        assert!(partial.is_empty(), "missing slots: {partial:?}");
        assert!(classes.len() >= 3);
        for platform in [
            "D2Core",
            "D4Builds",
            "InfinityBuilds",
            "Maxroll",
            "Mobalytics",
        ] {
            assert!(counts.get(platform).is_some_and(|n| *n > 0), "{platform}");
        }
        return;
    }
    assert_eq!(
        counts,
        BTreeMap::from([
            ("D2Core".into(), 7),
            ("D4Builds".into(), 3),
            ("InfinityBuilds".into(), 3),
            ("Maxroll".into(), 3),
            ("Mobalytics".into(), 4),
        ])
    );
}
