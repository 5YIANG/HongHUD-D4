//! Compare loss text on the three archived WGC captures. Resizing is a
//! simulation of small type. The slot labels come from 25BM variant 5.
use crate::affix::{finish_scan, AffixVocabulary, ScanJob};
use crate::affix_card::CardLocator;
use crate::build_data::GearAffixes;
use crate::matcher::RectI;
use crate::native_ocr::{change_ink, OcrWorker};
use image::imageops::{resize, FilterType::*};
use std::{path::Path, sync::Arc};

#[test]
#[ignore = "needs the packaged CPU ORT library"]
fn red_loss_rows_across_scales() {
    let mut worker = OcrWorker::start(Path::new("../../data/assets/ocr")).unwrap();
    let mut counts = [0usize; 4];
    for (name, cursor, band, expected, losses) in [
        ("chest-leg.png", 1945, 780..889, &["6.8%资源消耗减免", "+277点全元素抗性"][..],
            &[("点全元素抗性", -27700)][..]),
        ("chest-rare.png", 2018, 846..945, &["+3怒气回复", "+277点全元素抗性"],
            &[("怒气回复", -300), ("点全元素抗性", -27700)]),
        ("set-damage.png", 1810, 698..833, &["x28%暴击伤害增倍", "x18%全伤害增倍", "插槽(2)"], &[]),
    ] {
        let original = image::open(Path::new("../../test/fixtures/equipment").join(name)).unwrap().into_rgba8();
        assert_eq!(original.dimensions(), (2560, 1440));
        let target: GearAffixes = serde_json::from_value(if name == "set-damage.png" {
            serde_json::json!({"slot":"双手锤","name":"引导之威能","unresolved":0,
                "labels":["点力量","生命上限","武器伤害","暴击伤害增倍","暴击几率（回火）"]})
        } else {
            serde_json::json!({"slot":"胸甲","name":"天堂之力之威能","unresolved":0,
                "labels":["怒气回复","生命上限","点全元素抗性","护甲值","护甲值（回火）"]})
        }).unwrap();
        for filter in [Triangle, CatmullRom, Lanczos3, Gaussian] {
            for width in [2560, 1024, 1280, 1440, 1920] {
                if width == 2560 && filter != Triangle { continue; }
                let height = width * 9 / 16;
                let mut frame = if width == 2560 {
                    original.clone()
                } else {
                    resize(&original, width, height, filter)
                };
                for pixel in frame.pixels_mut() { pixel.0.swap(0, 2); }
                let scaled = |x: i32| x * width as i32 / 2560;
                let size = (width as usize, height as usize);
                let cards = CardLocator::default().find::<false>(frame.as_raw(), size, scaled(cursor)).unwrap();
                let case = format!("{name} {width} {filter:?}");
                let mut views = Vec::new();
                for (card, crop) in [cards.hovered, cards.equipped.unwrap()].into_iter().enumerate() {
                    let mut pixels = Vec::new();
                    for y in crop.y..crop.y + crop.h {
                        let i = (y as usize * size.0 + crop.x as usize) * 4;
                        pixels.extend_from_slice(&frame.as_raw()[i..i + crop.w as usize * 4]);
                    }
                    let response = worker.read_crop(crop, size.1, &pixels, true).unwrap().unwrap();
                    if card == 0 {
                        let mut observed = Vec::new();
                        let zone = scaled(band.start)..scaled(band.end);
                        for r in &response.lines {
                            if !zone.contains(&(crop.y + r.y + r.h / 2)) { continue; }
                            let rect = RectI { x: r.x, y: r.y, w: r.w, h: r.h };
                            if change_ink(&pixels, crop.w as usize, rect, false) {
                                let text = r.text.split_whitespace().collect::<String>();
                                observed.push(text.trim_start_matches(['。', '·', '•']).replace(['×', 'X'], "x"));
                            }
                        }
                        for text in expected {
                            if observed.iter().any(|s| s == text) {
                                counts[1] += 1;
                            } else {
                                assert!(!text.starts_with('+'), "{case} {observed:?}");
                                println!("unconfirmed non-additive {case} {text}");
                            }
                        }
                    }
                    let job = ScanJob {
                        core: Vec::new(), card, generation: 0, crop, height: size.1, pixels,
                        targets: vec![target.clone()], vocabulary: Arc::new(AffixVocabulary::default()), timing: None,
                    };
                    let result = finish_scan(&job, Some(response)).unwrap().unwrap();
                    views.push(result.views.into_iter().next().unwrap());
                    counts[0] += 1;
                }
                let found: Vec<_> = views[0].changes.iter().filter(|c| c.signed < 0).collect();
                let actual: Vec<_> = found.iter().map(|c| (c.name.as_str(), c.signed)).collect();
                assert_eq!(actual, losses, "{case}");
                assert!(views[1].changes.is_empty());
                counts[2] += found.len();
                // An exact red line does not prove the equipped side has a
                // complete range. Report any unconfirmed values separately.
                for c in found {
                    if c.confirmed(&views[0], &views[1]) {
                        counts[3] += 1;
                    } else {
                        println!("peer not confirmed {case} {}", c.name);
                    }
                }
            }
        }
    }
    println!("sides {} red rows {} loss candidates {} confirmed {}", counts[0], counts[1], counts[2], counts[3]);
    assert_eq!([counts[0], counts[2]], [102, 51]);
    assert!(counts[1] >= 115, "regressed total red lines");
    // On the 1024px Triangle sample the equipped range can lose its
    // closing bracket. Missing peer evidence must not imply a zero roll.
    assert!(counts[3] >= 50, "lost previously confirmed comparisons");
}
