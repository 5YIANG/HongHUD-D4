// Embed just the local upgrade arms needed by the native matcher.
use serde_json::{json, Value};
use std::{collections::BTreeMap, env, fs, path::PathBuf};

mod skill_canvas;
#[path = "../build-support/windows_brand.rs"]
mod windows_brand;

fn xy(pos: &Value) -> [f64; 2] {
    skill_canvas::projected(pos["x"].as_f64().unwrap(), pos["y"].as_f64().unwrap())
}

fn peer(edge: &Value, index: usize) -> Option<usize> {
    let a = edge["node1"].as_u64()? as usize;
    let b = edge["node2"].as_u64()? as usize;
    if a == index {
        Some(b)
    } else if b == index {
        Some(a)
    } else {
        None
    }
}

fn main() {
    windows_brand::embed();
    let src = "../../data/skilltree_zhCN.json";
    println!("cargo:rerun-if-changed={src}");
    println!("cargo:rerun-if-changed=skill_canvas.rs");
    let data: Value = serde_json::from_slice(&fs::read(src).unwrap()).unwrap();
    let mut classes = BTreeMap::new();
    for (class, tree) in data.as_object().unwrap() {
        let nodes = tree["nodes"].as_array().unwrap();
        let mut entries = Vec::new();
        for (i, skill) in nodes.iter().enumerate() {
            let reward = &skill["reward"];
            if reward["id"].is_null() || !reward["mod"].is_null() {
                continue;
            }
            let origin = xy(&skill["pos"]);
            let relative = |pos: &Value| {
                let [x, y] = xy(pos);
                [x - origin[0], y - origin[1]]
            };
            let mut arms = Vec::new();
            for link in skill["connections"].as_array().into_iter().flatten() {
                let Some(j) = peer(link, i) else { continue };
                let junction = &nodes[j];
                if !junction["reward"].is_null() || junction["root"] == 1 {
                    continue;
                }
                let mut tips = Vec::new();
                for edge in junction["connections"].as_array().into_iter().flatten() {
                    let Some(k) = peer(edge, j) else { continue };
                    let tip = &nodes[k];
                    let Some(mod_id) = tip["reward"]["mod"].as_u64() else {
                        continue;
                    };
                    if tip["reward"]["id"] != reward["id"] {
                        continue;
                    }
                    let corners = edge["corners"].as_array();
                    let start = if edge["node1"].as_u64() == Some(j as u64) {
                        corners.and_then(|v| v.last())
                    } else {
                        corners.and_then(|v| v.first())
                    };
                    let segment_start = start.unwrap_or(&junction["pos"]);
                    tips.push(json!({
                        "from": relative(segment_start),
                        "to": relative(&tip["pos"]),
                        "diamond": mod_id >= 2_686_060_809u64,
                    }));
                }
                if !tips.is_empty() {
                    arms.push(tips);
                }
            }
            if arms.len() >= 2 {
                entries.push(json!({"center":origin,"arms":arms}));
            }
        }
        classes.insert(class, entries);
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("skill_arms.json"),
        serde_json::to_vec(&classes).unwrap(),
    )
    .unwrap();
}
