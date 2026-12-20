use super::label;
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

const TABLE: &str = include_str!("../../../../data/prisms.json");

pub(super) fn for_roll(raw: &str) -> Option<&'static [u32]> {
    static POOLS: OnceLock<HashMap<String, Vec<u32>>> = OnceLock::new();
    let pools = POOLS.get_or_init(|| {
        let table: Table = serde_json::from_str(TABLE).expect("invalid prism catalog");
        table.entries.into_iter().map(|e| (e.label, e.sno_item)).collect()
    });
    pools.get(&label(raw)).map(Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::super::{
        tests::{empty_job, target},
        *,
    };

    fn for_roll(text: &str) -> &'static [u32] {
        super::for_roll(text).unwrap_or_default()
    }

    #[test]
    fn prism_icons_follow_labels_even_with_wrapped_comparisons() {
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
        assert_eq!(for_roll("+9.0% 攻击速度 [8.0 - 10.0]% ("), [2533710]);
        assert_eq!(for_roll("x21% 暴击伤害增倍 [13 - 25]% ("), [2533710]);
        assert_eq!(for_roll("+12护甲值（回火）"), [2533715]);
        assert_eq!(for_roll("+2,524护甲值[1,250-2,000]"), [2533715]);
        for text in [
            "+270 攻击次数",
            "x42% 暴击伤害增幅",
            "+9.0%)",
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
            assert_eq!(view.prism_rows.len(), 4, "{height}: {:?}", view.prism_rows);
            assert_eq!(view.prism_rows[0].1, [2533718]);
            assert_eq!(view.prism_rows[1].1, [2533715]);
            assert_eq!(view.prism_rows[2].1, [2533715]);
            assert_eq!(view.prism_rows[3].1, [2533715, 2533724]);
            assert!(view.rows.iter().all(|r| r.y + r.h + 2 <= bottom));
            assert!(view.highlighted_rows().any(|r| r.y + r.h + 2 > bottom));
            let before = view.prism_rows[3].0;
            view.translate((11, -60));
            let after = view.prism_rows[3].0;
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
                // Life and fire resistance both have a wrapped comparison delta.
                assert_eq!(pools, [strength, &[2533715], fury, &[2533715, 2533724]]);
            } else {
                assert_eq!(pools, [strength, fury, &[2533715, 2533724], &[2533718]]);
            }
        }
    }
}
