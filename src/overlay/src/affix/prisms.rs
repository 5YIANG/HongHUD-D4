use super::{comparison, label, traits, Line, ScanJob};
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
    #[serde(default)]
    percent: bool,
    #[serde(rename = "snoItem")]
    sno_item: Vec<u32>,
}

const TABLE: &str = include_str!("../../../../data/prisms.json");

fn positive(text: &str) -> bool {
    comparison::amount(text.trim()).is_some_and(|n| n > 0)
}

// Only the value at the template's variable position counts. In particular,
// the fixed "10" in the Wrath condition is not a roll.
fn description(raw: &str) -> Option<String> {
    let text: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let body = text.split(['[', '［', '【', '(', '（']).next()?;
    if let Some(rest) = body.strip_prefix("消灭获得+") {
        let end = rest.find(char::is_alphabetic)?;
        return positive(&rest[..end]).then(|| format!("消灭获得{}", &rest[end..]));
    }
    if let Some(n) = body
        .strip_prefix("攻击使闪避的冷却时间缩短")
        .and_then(|s| s.strip_suffix('秒'))
    {
        return positive(n).then(|| "攻击使闪避的冷却时间缩短秒".into());
    }
    if let Some(n) = body.strip_prefix("每10次击杀获得+")?.strip_suffix("愤怒") {
        return positive(n).then(|| "每次击杀获得愤怒".into());
    }
    None
}

pub(super) fn for_roll(raw: &str, job: &ScanJob, left: i32, line: &Line) -> Option<&'static [u32]> {
    static POOLS: OnceLock<HashMap<String, Entry>> = OnceLock::new();
    line.number_x?;
    let numeric =
        raw.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | 'x' | 'X' | '×'));
    let name = if numeric {
        label(raw)
    } else {
        description(raw)?
    };
    let pools = POOLS.get_or_init(|| {
        let table: Table = serde_json::from_str(TABLE).expect("invalid prism catalog");
        table
            .entries
            .into_iter()
            .map(|e| (e.label.clone(), e))
            .collect()
    });
    let entry = pools.get(&name)?;
    if numeric {
        let valid = if let Some(value) = raw
            .strip_prefix(['x', 'X', '×'])
            .filter(|_| !raw.contains(['[', '［', '【']))
        {
            entry.percent
                && name.ends_with("增倍")
                && value
                    .trim_end()
                    .strip_suffix(&name)?
                    .trim_end()
                    .strip_suffix(['%', '％'])
                    .is_some_and(positive)
        } else if raw.starts_with(|c: char| c.is_ascii_digit()) {
            entry.percent && comparison::Roll::valid_prism_value(&format!("+{raw}"), true)
        } else {
            comparison::Roll::valid_prism_value(raw, entry.percent)
        };
        if !valid {
            return None;
        }
    }
    if traits::excludes_prism(job, left, line, &name, raw) {
        return None;
    }
    Some(&entry.sno_item)
}

#[cfg(test)]
mod tests {
    use super::super::{
        tests::{empty_job, target},
        *,
    };

    fn for_roll(text: &str) -> &'static [u32] {
        let line = Line {
            text: text.into(),
            rect: RectI {
                x: 0,
                y: 0,
                w: 100,
                h: 20,
            },
            number_x: Some(32),
        };
        super::for_roll(text, &empty_job(1440), 0, &line).unwrap_or_default()
    }

    #[test]
    fn prism_rolls_require_known_labels_and_values() {
        assert_eq!(for_roll("+2,565 生命上限"), [2533715]);
        assert_eq!(for_roll("+2,524护甲值[1,963-2,500]"), [2533715]);
        assert_eq!(for_roll("消灭获得 +2 怒气"), [2533718]);
        assert_eq!(for_roll("6.8％资源消耗减免［6.0-7.0］％"), [2533718]);
        assert_eq!(for_roll("+9% 攻击速度"), [2533710]);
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
            "每 10 次击杀获得 愤怒",
            "+1% 护甲值",
            "+9 攻击速度",
            "+1,00 生命上限",
            "+2,524护甲值[1,250-2,000]",
            "+1,500护甲值+［1,250–2,000］(+1)",
            "+1200生命上限[1,000-1,500]",
            "+12护甲值（回火）",
            "+1..5% 冷却时间缩减",
            "+0 生命上限",
            "",
            "+2 未知技能",
        ] {
            assert!(for_roll(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn prism_replay_all_original_templates_with_values() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../../../test/fixtures/prisms-pr30.json"))
                .unwrap();
        let catalog: serde_json::Value = serde_json::from_str(super::TABLE).unwrap();
        let items = catalog["items"].as_array().unwrap();
        let rows = fixture["entries"].as_array().unwrap();
        assert_eq!(rows.len(), 287);
        for row in rows {
            let raw = row[0].as_str().unwrap().replace('X', "12");
            let expected: Vec<_> = row[1]
                .as_array()
                .unwrap()
                .iter()
                .map(|pool| {
                    let name = format!("{}调谐棱柱", pool.as_str().unwrap());
                    items.iter().find(|item| item["name"] == name).unwrap()["snoItem"]
                        .as_u64()
                        .unwrap() as u32
                })
                .collect();
            assert_eq!(for_roll(&raw), expected, "{raw}");
        }
    }

    #[test]
    fn prism_non_target_rows_track_the_card_and_extend_the_draw_area() {
        for height in [1080, 1440, 1600, 2160] {
            let bottom = height as i32 * 3 / 5;
            let crop = RectI {
                x: 0,
                y: bottom - 169,
                w: 800,
                h: 400,
            };
            let job = ScanJob {
                crop,
                pixels: vec![32; (crop.w * crop.h * 4) as usize],
                targets: vec![target("胸甲", "任意", &["怒气回复"])],
                ..empty_job(height)
            };
            let lines = [
                ("测试胸甲", 155),
                ("先祖传奇胸甲", 150),
                ("900 物品强度", 132),
                ("+3怒气回复", 120),
                ("I。+6,565 生命上限", 170),
                ("+2,524护甲值[1,250-2,000]", 160),
                ("+1,803 点冰霜抗性[1,800-2,274]", 740),
                ("需要等级 60", 120),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (text, w))| OcrLine {
                text: text.into(),
                x: 32,
                y: 10 + i as i32 * 32,
                w,
                h: 20,
            })
            .collect();
            let mut view = finish_scan(
                &job,
                Some(OcrResponse {
                    lines,
                    timing: None,
                }),
            )
            .unwrap()
            .unwrap()
            .views
            .remove(0);
            assert_eq!(view.prism_rows.len(), 3, "{height}: {:?}", view.prism_rows);
            assert_eq!(view.prism_rows[0].1, [2533718]);
            assert_eq!(view.prism_rows[1].1, [2533715]);
            assert_eq!(view.prism_rows[2].1, [2533715, 2533724]);
            assert!(view.rows.iter().all(|r| r.y + r.h + 2 <= bottom));
            assert!(view.highlighted_rows().any(|r| r.y + r.h + 2 > bottom));
            let before = view.prism_rows[2].0;
            view.translate((11, -60));
            let after = view.prism_rows[2].0;
            assert_eq!((after.x, after.y), (before.x + 11, before.y - 60));
            assert!(view.highlighted_rows().all(|r| r.y + r.h + 2 <= bottom));
        }
    }

    #[test]
    #[ignore = "requires ONNX Runtime beside the test executable"]
    fn prism_real_pair() {
        let mut image = image::open("../../test/fixtures/equipment/chest-leg.png")
            .unwrap()
            .into_rgba8();
        for pixel in image.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let (w, h) = (image.width() as usize, image.height() as usize);
        let cards = CardLocator::default()
            .find::<false>(&image, (w, h), 1945)
            .unwrap();
        let mut ocr = OcrWorker::start(Path::new("../../data/assets/ocr")).unwrap();
        for (card, crop) in [cards.hovered, cards.equipped.unwrap()]
            .into_iter()
            .enumerate()
        {
            let mut job = ScanJob {
                card,
                crop,
                targets: vec![target("胸甲", "任意", &["怒气回复"])],
                ..empty_job(h)
            };
            for y in crop.y..crop.y + crop.h {
                let start = (y as usize * w + crop.x as usize) * 4;
                job.pixels
                    .extend_from_slice(&image.as_raw()[start..start + crop.w as usize * 4]);
            }
            let raw = ocr.read_crop(crop, h, &job.pixels, true).unwrap().unwrap();

            let result = finish_scan(&job, Some(raw)).unwrap().unwrap();
            let rows = &result.views[0].prism_rows;
            let pools: Vec<_> = rows.iter().map(|(_, p)| *p).collect();
            // Focus card also has a loss footer. Its two lines must not become rolls.
            let strength = &[2533710, 2533727][..];
            let fury = &[2533718][..];
            if card == 0 {
                assert_eq!(pools, [strength, fury]);
            } else {
                assert_eq!(pools, [strength, fury, &[2533715, 2533724], &[2533718]]);
            }
        }
    }
}
