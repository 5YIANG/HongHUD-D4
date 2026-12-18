//! Rebuild the offline skill signatures from original PNGs, independently of the game.
#[path = "../skill_canvas.rs"]
mod skill_canvas;

use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fmt::Write,
    fs,
    path::Path,
};

#[derive(Deserialize)]
struct Skill {
    char: String,
    id: u64,
    icon: Option<u64>,
}

#[derive(Deserialize)]
struct Tree {
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
struct Node {
    reward: Option<Reward>,
    pos: Position,
}

#[derive(Deserialize)]
struct Reward {
    id: Option<u64>,
    #[serde(rename = "mod")]
    modifier: Option<u64>,
}

#[derive(Deserialize)]
struct Position {
    x: f64,
    y: f64,
}

#[derive(Serialize)]
struct Anchor {
    icon: u64,
    x: f64,
    y: f64,
    pixels: String,
}

fn signature(path: &Path) -> Result<String, Box<dyn Error>> {
    let image = image::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgb8();
    let (left, top) = (image.width() / 10, image.height() / 10);
    let (w, h) = (image.width() - 2 * left, image.height() - 2 * top);
    let mut hex = String::with_capacity(512);
    for row in 0..16 {
        for col in 0..16 {
            // Exact area of overlap in sixteenths of a source pixel on each axis.
            let (x0, x1, y0, y1) = (col * w, (col + 1) * w, row * h, (row + 1) * h);
            let mut sum = 0u64;
            for y in y0 / 16..y1.div_ceil(16) {
                let dy = y1.min((y + 1) * 16) - y0.max(y * 16);
                for x in x0 / 16..x1.div_ceil(16) {
                    let dx = x1.min((x + 1) * 16) - x0.max(x * 16);
                    let [r, g, b] = image.get_pixel(left + x, top + y).0.map(u32::from);
                    // Fixed-point RGB-to-gray conversion used by the original PNG decoder.
                    let gray = (9797 * r + 19234 * g + 3737 * b) >> 15;
                    sum += u64::from(gray) * u64::from(dx * dy);
                }
            }
            let mean = sum as f64 / (f64::from(w) * f64::from(h));
            write!(hex, "{:02x}", mean.round_ties_even() as u8)?;
        }
    }
    Ok(hex)
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [icon_dir, output] = args.as_slice() else {
        return Err(
            "usage: prepare_skill_anchors <directory of ID.png files> <output.json>".into(),
        );
    };
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let skills: Vec<Skill> = serde_json::from_slice(&fs::read(data.join("skills_zhCN.json"))?)?;
    let mut trees: BTreeMap<String, Tree> =
        serde_json::from_slice(&fs::read(data.join("skilltree_zhCN.json"))?)?;
    let icons: HashMap<_, _> = skills
        .iter()
        .filter_map(|s| Some(((s.char.as_str(), s.id), s.icon.filter(|&icon| icon != 0)?)))
        .collect();
    // Preserve the catalog's class order and the planner's node order for reviewable diffs.
    let tree_names: Vec<_> = trees.keys().cloned().collect();
    let mut classes = Vec::new();
    for class in skills.iter().map(|s| &s.char).chain(&tree_names) {
        let Some(tree) = trees.remove(class) else {
            continue;
        };
        let mut rows = Vec::new();
        for node in tree.nodes {
            let Some(id) = node
                .reward
                .filter(|r| r.modifier.is_none())
                .and_then(|r| r.id)
            else {
                continue;
            };
            let Some(&icon) = icons.get(&(class.as_str(), id)) else {
                continue;
            };
            let [x, y] = skill_canvas::projected(node.pos.x, node.pos.y);
            let pixels = signature(&Path::new(icon_dir).join(format!("{icon}.png")))?;
            rows.push(format!(
                "    {}",
                serde_json::to_string(&Anchor { icon, x, y, pixels })?
            ));
        }
        classes.push(format!(
            "  {}: [\n{}\n  ]",
            serde_json::to_string(class)?,
            rows.join(",\n")
        ));
    }
    fs::write(output, format!("{{\n{}\n}}\n", classes.join(",\n")))?;
    Ok(())
}
