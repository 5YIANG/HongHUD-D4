use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct Table {
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    label: String,
    #[serde(rename = "snoItem")]
    sno_item: Vec<u32>,
}

const TABLE: &str = include_str!("../../../data/prisms.json");
pub const GAP: f32 = 2.0;

pub fn fits(available: i32, widths: impl Iterator<Item = f32>) -> bool {
    widths
        .reduce(|a, b| a + GAP + b)
        .is_some_and(|w| w <= available as f32)
}

pub fn for_roll(text: &str) -> &'static [u32] {
    static POOLS: OnceLock<HashMap<String, Vec<u32>>> = OnceLock::new();
    if !text.bytes().any(|b| b.is_ascii_digit()) {
        return &[];
    }
    let label: String = text
        .chars()
        .filter(|c| c.is_alphabetic() && !matches!(c, 'x' | 'X'))
        .collect();
    // Only these two client templates can have no leading roll marker.
    if !(text.contains(['+', '×', '%', '['])
        || text.starts_with(['x', 'X'])
        || matches!(
            label.as_str(),
            "攻击使闪避的冷却时间缩短秒" | "每次击杀获得愤怒"
        ))
    {
        return &[];
    }
    let pools = POOLS.get_or_init(|| {
        let table: Table = serde_json::from_str(TABLE).expect("invalid prism catalog");
        table
            .entries
            .into_iter()
            .map(|e| (e.label, e.sno_item))
            .collect()
    });
    pools.get(&label).map_or(&[], Vec::as_slice)
}

fn icon_bytes(sno_item: u32) -> Option<&'static [u8]> {
    Some(match sno_item {
        2533710 => include_bytes!("../../../data/prism_icons/2533710.webp"),
        2533715 => include_bytes!("../../../data/prism_icons/2533715.webp"),
        2533718 => include_bytes!("../../../data/prism_icons/2533718.webp"),
        2533720 => include_bytes!("../../../data/prism_icons/2533720.webp"),
        2533724 => include_bytes!("../../../data/prism_icons/2533724.webp"),
        2533727 => include_bytes!("../../../data/prism_icons/2533727.webp"),
        _ => return None,
    })
}

/// Decode an embedded icon into a tightly-cropped RGBA image plus its size.
pub fn decode(sno_item: u32) -> Option<(Vec<u8>, u32, u32)> {
    let bytes = icon_bytes(sno_item)?;
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    let raw = img.as_raw();
    // Non-transparent bounding box (alpha > 24).
    let mut x0 = w;
    let mut y0 = h;
    let mut x1 = 0u32;
    let mut y1 = 0u32;
    for y in 0..h {
        for x in 0..w {
            if raw[(y * w + x) as usize * 4 + 3] > 24 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if x1 < x0 || y1 < y0 {
        return None;
    }
    let cw = x1 - x0 + 1;
    let ch = y1 - y0 + 1;
    let mut out = Vec::with_capacity((cw * ch * 4) as usize);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let i = (y * w + x) as usize * 4;
            out.extend_from_slice(&raw[i..i + 4]);
        }
    }
    Some((out, cw, ch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_prism_icons_decode() {
        let data: serde_json::Value = serde_json::from_str(TABLE).unwrap();
        let items = data["items"].as_array().unwrap();
        assert_eq!(items.len(), 6);
        for item in items {
            let sno = item["snoItem"].as_u64().unwrap() as u32;
            let (rgba, w, h) = decode(sno).unwrap();
            assert_eq!(rgba.len(), (w * h * 4) as usize);
            assert!(w > 0 && h > 0);
        }
        assert!(decode(2533731).is_none());
    }

    #[test]
    fn prism_rolls_require_known_labels_and_values() {
        assert_eq!(for_roll("+2,565 生命上限"), [2533715]);
        assert_eq!(for_roll("+270 攻击速度"), [2533710]);
        assert_eq!(for_roll("x42% 暴击伤害增倍"), [2533710]);
        assert_eq!(for_roll("每 10 次击杀获得 +1 愤怒"), [2533718]);
        assert_eq!(for_roll("攻击使闪避的冷却时间缩短 1.5 秒"), [2533720]);
        assert_eq!(for_roll("+35 点敏捷"), [2533710, 2533727]);
        assert_eq!(for_roll("+12 生命回复"), [2533715, 2533720]);
        assert_eq!(for_roll("+10 点全元素抗性"), [2533715, 2533724]);
        for text in [
            "3,506 护甲值",
            "+270 攻击次数",
            "x42% 暴击伤害增幅",
            "+ 护甲值",
            "",
            "+2 未知技能",
        ] {
            assert!(for_roll(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn prism_pool_needs_space_for_every_icon() {
        assert!(!fits(0, [12.0].into_iter()));
        assert!(!fits(38, [18.0, 19.0].into_iter()));
        assert!(fits(39, [18.0, 19.0].into_iter()));
    }
}
