//! Simplified Chinese, 2560 × 1440 mouse assignment popup. The skill card
//! covers the left page emblems and can also cover the separate action bar.
//! A bright automatic icon AND the label are required. The item picture
//! below them is not a binding, even when it looks like the planner target.
use crate::build_data::{class_mechanics::definition, BuildData};
use crate::paragon::Frame;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct View {
    pub x: i32,
    pub y: i32,
    pub matched: bool,
    pub summary: &'static str,
}

#[derive(Clone, Copy)]
enum Skill {
    Whirlwind,
    Lunge,
}

struct Card {
    skill: Skill,
    x: usize,
    y: usize,
}

fn green(f: &Frame<'_>, x: usize, y: usize) -> u8 {
    f.pixels[4 * (y * f.width + x) + 1]
}

// 8 × 8 samples, top left in the low bit. Check each character separately
// so long confirmed runs cannot hide a missing word or a covered icon.
fn mask(f: &Frame<'_>, x: usize, y: usize, pitch: usize, threshold: u8) -> u64 {
    let mut bits = 0;
    for j in 0..8 {
        for i in 0..8 {
            if green(f, x + i * pitch, y + j * pitch) > threshold {
                bits |= 1 << (j * 8 + i);
            }
        }
    }
    bits
}

fn text(f: &Frame<'_>, x: usize, y: usize, step: usize, threshold: u8, glyphs: &[u64]) -> bool {
    let pitch = if step == 36 { 4 } else { 3 };
    glyphs
        .iter()
        .enumerate()
        .all(|(i, expected)| (mask(f, x + i * step, y, pitch, threshold) ^ expected).count_ones() <= 3)
}

fn focused(f: &Frame<'_>, x: usize, y: usize) -> bool {
    let white = |x, y| {
        let i = 4 * (y * f.width + x);
        f.pixels[i] > 202 && f.pixels[i + 1] > 210 && f.pixels[i + 2] > 210
    };
    for i in 0..11 {
        let dx = x - 40 + 8 * i;
        let dy = y - 40 + 8 * i;
        if !white(x - 43, dy) || !white(x + 43, dy) || !white(dx, y - 43) || !white(dx, y + 43) {
            return false;
        }
    }
    true
}

fn title(f: &Frame<'_>, skill: Skill, x: usize) -> bool {
    // The highlighted grid icon, the card's illustration and its title must agree.
    let (grid_y, grid, art, start, glyphs): (_, u64, [u64; 2], _, &[u64]) = match skill {
        Skill::Whirlwind => (
            768,
            0x18383c9e1e327c40,
            [0x006080f0b44cf83c, 0x0102077f4f013fe1],
            x - 54,
            &[0xcd663afa2af2f836, 0x80e27a525a724242, 0x445457545e963f06],
        ),
        Skill::Lunge => (
            672,
            0x1820100000347400,
            [0x00000000808080d0, 0x000001000105011b],
            x - 70,
            &[
                0x4264187e6a6cfe08,
                0x44456e6d6d7f7f44,
                0x222222232222fa06,
                0x424a4a08c8084818,
            ],
        ),
    };
    (mask(f, x + 313, grid_y - 27, 8, 100) ^ grid).count_ones() <= 3
        && text(f, x - 23, 90, 24, 100, &art)
        && text(f, start, 156, 36, 140, glyphs)
}

fn auto_row(f: &Frame<'_>, x: usize, y: usize) -> bool {
    // Upper and lower halves of the bright double arrow around a dark center.
    if green(f, x - 91, y - 8) < 195
        || green(f, x - 90, y) > 70
        || green(f, x - 81, y + 4) < 195
        || (mask(f, x - 100, y - 10, 3, 165) ^ 0x0078f0c041251f00).count_ones() > 2
    {
        return false;
    }
    // All three unselected symbols must be recognizable and dim. Their
    // centers come from the glyphs, never from the order of arsenalOptions.
    for (i, expected) in [0x4122144850b02000, 0x0000081818187eff, 0x081026409200613c]
        .into_iter()
        .enumerate()
    {
        let left = x - 40 + i * 60;
        if (mask(f, left, y - 10, 3, 90) ^ expected).count_ones() > 3 || mask(f, left, y - 10, 3, 144) != 0 {
            return false;
        }
    }
    // 自动选择. The scroll prompt shades the bottom of the Lunge label.
    let full = [
        0x417f414141417f08,
        0x2849555550507810,
        0x780324287c107c15,
        0x1110107f4c304b7c,
    ];
    let faded = [
        0x0000414141417f08,
        0x0040555550507810,
        0x000224287c107c15,
        0x0000107f4c304b7c,
    ];
    (text(f, x - 49, y + 29, 26, 75, &full) || text(f, x - 49, y + 29, 26, 75, &faded))
        // 兵器选择
        && text(f, x - 45, y - 57, 24, 144, &[
            0x0126001212220e10, 0x253737627f373500, 0x3807765a3a143610, 0x111252336a122a02,
        ])
        // 需要装备任意兵器类武器
        && text(f, x - 42, y - 105, 26, 111, &[
            0x40107e0800277f7f, 0x031820007e4000ff, 0x842054ff0c272625, 0x40407e42e7182604,
            0x0202020203020240, 0x182500424200247e, 0x8124ff22227e0278, 0x10105042ff081076,
            0x0124080043042042, 0x409c243c24ff0040, 0x10105042ff081076,
        ])
}

fn footer(f: &Frame<'_>, x: usize, y: usize) -> bool {
    // The wheel control next to 循环武器 and the separate 设置技能 above it.
    green(f, x - 244, y) > 160
        && green(f, x - 181, y - 9) > 165
        && text(
            f,
            x - 215,
            y - 11,
            26,
            145,
            &[
                0x7404040576fc2402,
                0x0006820a02120200,
                0x43a4242400ff0000,
                0x5010f72040761000,
            ],
        )
        && text(
            f,
            x - 215,
            y - 46,
            26,
            145,
            &[
                0xcc36024202080a00,
                0xff7e7e4200000000,
                0xcb22524f7a02fa02,
                0xed9939196f9f7012,
            ],
        )
}

fn observe(f: &Frame<'_>) -> Option<Card> {
    if (f.width, f.height, f.pixels.len()) != (2560, 1440, 2560 * 1440 * 4) {
        return None;
    }
    let (skill, x, row_y, footer_y) = match (focused(f, 1498, 768), focused(f, 1414, 672)) {
        (true, false) => (Skill::Whirlwind, 1159, 901, 1218),
        (false, true) => (Skill::Lunge, 1075, 961, 1128),
        _ => return None,
    };
    if !title(f, skill, x) {
        return None;
    }
    // Try the verified row positions first. A different number of wrapped
    // lines shifts the body independently from the fixed assignment footer.
    let y = std::iter::once(row_y)
        .chain(500..1170)
        .find(|&y| auto_row(f, x, y))?;
    std::iter::once(footer_y)
        .chain(y + 90..1360)
        .any(|t| t > y + 80 && footer(f, x, t))
        .then_some(Card { skill, x, y })
}

pub(crate) fn page(f: &Frame<'_>) -> bool {
    observe(f).is_some()
}

pub(crate) fn read(f: &Frame<'_>, build: &BuildData, index: usize, class: Option<&str>) -> Option<View> {
    if class != Some("Barbarian") || build.class_name != "Barbarian" {
        return None;
    }
    let card = observe(f)?;
    let (key, name, id, base) = match card.skill {
        Skill::Whirlwind => ("barbarian_whirlwind", "旋风斩", 206435, 3374508764u32),
        Skill::Lunge => ("barbarian_lunging_strike", "突刺打击", 206504, 3162284554u32),
    };
    let row = definition(&build.class_catalog["skills"], "Barbarian", key)?;
    if row["id"] != id || row["icon"] != base {
        return None;
    }
    let plan = build.class_plan(index)?;
    let goal = plan.weapons.iter().find(|w| w.key == key)?;
    if goal.name != name || goal.requirements != Some("需要装备任意兵器类武器") {
        return None;
    }
    let (offset, summary) = match (card.skill, goal.weapon) {
        (Skill::Whirlwind, "自动") => (-90, "旋风斩 · 当前自动 · 攻略自动"),
        (Skill::Whirlwind, "双持") => (-29, "旋风斩 · 当前自动 · 攻略双持"),
        (Skill::Whirlwind, "双手钝击") => (31, "旋风斩 · 当前自动 · 攻略双手钝击"),
        (Skill::Whirlwind, "双手劈砍") => (90, "旋风斩 · 当前自动 · 攻略双手劈砍"),
        (Skill::Lunge, "自动") => (-90, "突刺打击 · 当前自动 · 攻略自动"),
        (Skill::Lunge, "双持") => (-29, "突刺打击 · 当前自动 · 攻略双持"),
        (Skill::Lunge, "双手钝击") => (31, "突刺打击 · 当前自动 · 攻略双手钝击"),
        (Skill::Lunge, "双手劈砍") => (90, "突刺打击 · 当前自动 · 攻略双手劈砍"),
        _ => return None,
    };
    Some(View {
        x: card.x as i32 + offset,
        y: card.y as i32,
        matched: goal.weapon == "自动",
        summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::path::{Path, PathBuf};

    const CLASS: Option<&str> = Some("Barbarian");

    fn pixels(path: impl AsRef<Path>) -> Vec<u8> {
        let mut image = image::open(path.as_ref()).unwrap().into_rgba8();
        assert_eq!(image.dimensions(), (2560, 1440));
        for p in image.pixels_mut() {
            p.0.swap(0, 2);
        }
        image.into_raw()
    }

    fn fixture(name: &str) -> Vec<u8> {
        pixels(format!("../../test/fixtures/class/seasonal-assign-{name}-rim.png"))
    }

    fn frame(pixels: &[u8]) -> Frame<'_> {
        Frame {
            pixels,
            width: 2560,
            height: 1440,
        }
    }

    fn sample() -> Value {
        let source: Value =
            serde_json::from_str(include_str!("../../../test/fixtures/class-mechanics.json")).unwrap();
        let rules: Vec<Value> =
            serde_json::from_str(include_str!("../../../test/fixtures/class-arsenal.json")).unwrap();
        let plan = source["plans"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["bd"] == "25BM")
            .unwrap();
        let mut skills = source["skills"].clone();
        for skill in skills.as_array_mut().unwrap() {
            if let Some(row) = rules.iter().find(|r| r["key"] == skill["key"]) {
                skill["arsenalOptions"] = row["arsenalOptions"].clone();
                skill["requirements"] = row["requirements"].clone();
            }
        }
        json!({"bd":"25BM","title":"实测","class":"Barbarian",
            "source":{"version":1,"revision":plan["revision"],"catalogs":source["catalogs"],"issues":[]},
            "classCatalog":{"char":"Barbarian","expertise":source["expertise"],"skills":skills},
            "variants":plan["variants"].as_array().unwrap().iter().map(|v|json!({
                "name":"同名","nodes":[],"totalPoints":0,"source":v
            })).collect::<Vec<_>>()
        })
    }

    #[test]
    fn compare_selected_variant_only_and_never_guess_a_binding() {
        let b: BuildData = serde_json::from_value(sample()).unwrap();
        for (name, x, y, summary) in [
            ("whirl", 1190, 901, "旋风斩 · 当前自动 · 攻略双手钝击"),
            ("lunge", 1046, 961, "突刺打击 · 当前自动 · 攻略双持"),
        ] {
            let input = fixture(name);
            let f = frame(&input);
            assert!(page(&f), "{name}");
            assert_eq!(
                read(&f, &b, 4, CLASS),
                Some(View {
                    x,
                    y,
                    matched: false,
                    summary
                })
            );
            assert!(read(&f, &b, 2, CLASS).is_none());
            assert!(read(&f, &b, 4, None).is_none());
            assert!(read(&f, &b, 4, Some("Rogue")).is_none());
            assert!(read(&f, &b, 6, CLASS).is_none());
            let expected = (name == "whirl").then_some(View {
                x: 1069,
                y: 901,
                matched: true,
                summary: "旋风斩 · 当前自动 · 攻略自动",
            });
            assert_eq!(read(&f, &b, 3, CLASS), expected);
            assert!(read(&Frame { width: 2048, ..f }, &b, 4, CLASS).is_none());
            assert!(!page(&frame(&input[..input.len() - 1])));
        }
    }

    #[test]
    fn losing_any_evidence_cancels_in_the_same_frame() {
        let b: BuildData = serde_json::from_value(sample()).unwrap();
        let mut input = fixture("whirl");
        for (name, x, y, w, h) in [
            ("hover edge", 1539, 724, 5, 89),
            ("hover art", 1470, 741, 56, 56),
            ("card art", 1131, 87, 56, 26),
            ("skill name", 1105, 154, 34, 33),
            ("requirement", 1271, 795, 25, 24),
            ("header", 1112, 843, 96, 25),
            ("auto symbol", 1054, 887, 30, 30),
            ("other symbol", 1176, 887, 30, 30),
            ("auto text", 1107, 929, 26, 23),
            ("assign", 940, 1170, 106, 26),
            ("cycle", 940, 1206, 106, 26),
            ("wheel", 906, 1206, 19, 26),
        ] {
            let mut saved = Vec::new();
            for j in y..y + h {
                let i = 4 * (2560 * j + x);
                saved.extend_from_slice(&input[i..i + 4 * w]);
                input[i..i + 4 * w].fill(0);
            }
            assert!(!page(&frame(&input)), "{name}");
            assert!(read(&frame(&input), &b, 4, CLASS).is_none(), "{name}");
            for (j, row) in saved.chunks_exact(4 * w).enumerate() {
                let i = 4 * (2560 * (j + y) + x);
                input[i..i + row.len()].copy_from_slice(row);
            }
        }
        assert!(page(&frame(&input)));
        // A second bright option contradicts the automatic icon.
        for y in 889..914 {
            for x in 1176..1205 {
                let i = 4 * (2560 * y + x);
                if input[i + 1] > 90 {
                    input[i..i + 3].fill(230);
                }
            }
        }
        assert!(!page(&frame(&input)));
    }

    #[test]
    fn eternal_item_rank_moves_the_row_and_unlearned_lunge_has_no_binding() {
        let b: BuildData = serde_json::from_value(sample()).unwrap();
        let whirl = pixels("../../test/fixtures/class/eternal-assign-whirl-rim.png");
        let unlearned = pixels("../../test/fixtures/class/eternal-assign-lunge-rim.png");
        // The item contribution line at 19/15 pushes the option row down 35 px.
        // Neither the ranks nor the item shown below the row prove a binding.
        let f = frame(&whirl);
        assert!(page(&f));
        for (index, x, matched) in [(4, 1190, false), (3, 1069, true)] {
            let v = read(&f, &b, index, CLASS).unwrap();
            assert_eq!((v.x, v.y, v.matched), (x, 936, matched));
        }
        let f = frame(&unlearned);
        assert!(focused(&f, 1414, 672));
        assert!(!page(&f));
        assert!(read(&f, &b, 4, CLASS).is_none());
    }

    #[test]
    fn a_wrapped_line_moves_the_mark_with_the_row() {
        let b: BuildData = serde_json::from_value(sample()).unwrap();
        let mut input = fixture("whirl");
        // Move the body down 30 px, keeping its title, grid and footer fixed.
        for y in (786..960).rev() {
            let i = (y * 2560 + 910) * 4;
            input.copy_within(i..i + 496 * 4, i + 30 * 2560 * 4);
        }
        let v = read(&frame(&input), &b, 4, CLASS).unwrap();
        assert_eq!((v.x, v.y), (1190, 931));
    }

    #[test]
    fn legacy_or_contradictory_directory_has_no_live_comparison() {
        let input = fixture("whirl");
        let f = frame(&input);
        let mut data = sample();
        let rows = data["classCatalog"]["skills"].as_array().unwrap();
        let k = rows
            .iter()
            .position(|s| s["key"] == "barbarian_whirlwind")
            .unwrap();
        for (field, value) in [
            ("requirements", json!("需要双持型武器")),
            ("arsenalOptions", json!(["blunt"])),
            ("icon", json!(3162284554u32)),
            ("id", json!(206504)),
            ("name", json!("突刺打击")),
        ] {
            let mut invalid = data.clone();
            invalid["classCatalog"]["skills"][k][field] = value;
            let b: BuildData = serde_json::from_value(invalid).unwrap();
            assert!(read(&f, &b, 4, CLASS).is_none(), "{field}");
        }
        let row = data["classCatalog"]["skills"][k].as_object_mut().unwrap();
        row.remove("arsenalOptions");
        row.remove("requirements");
        let b: BuildData = serde_json::from_value(data).unwrap();
        assert_eq!(b.class_plan(4).unwrap().weapons.len(), 2);
        assert!(read(&f, &b, 4, CLASS).is_none());
    }
    #[test]
    #[ignore = "requires current D4_IMPORT_EXPORT and D4_ARSENAL_WGC"]
    fn desktop_exports_and_neighboring_assignment_screens() {
        use crate::desktop_session::Selection;
        use std::{env, fs, hint::black_box, time::Instant};
        let captures = PathBuf::from(env::var_os("D4_ARSENAL_WGC").unwrap());
        let exports = PathBuf::from(env::var_os("D4_IMPORT_EXPORT").unwrap());
        let load = |id| -> Selection {
            serde_json::from_slice(&fs::read(exports.join(format!("{id}.json"))).unwrap()).unwrap()
        };
        let b = load("25BM-5").build;
        for name in [
            "eternal-assign",
            "seasonal-assign",
            "seasonal-assign-whirl",
            "seasonal-assign-leap",
            "assign",
            "assign-kick",
            "tree-side",
            "tree-full",
            "expertise-side",
            "pad-paragon-34",
        ] {
            let input = pixels(captures.join(format!("{name}.png")));
            let f = frame(&input);
            assert!(!page(&f), "{name}");
            assert!(read(&f, &b, 4, CLASS).is_none());
        }
        let whirl = fixture("whirl");
        let lunge = fixture("lunge");
        let mut count = (0, 0, 0);
        for p in fs::read_dir(exports).unwrap() {
            let path = p.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let sel: Selection = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            count.0 += 1;
            for (i, img) in [&whirl, &lunge].into_iter().enumerate() {
                if let Some(v) = read(&frame(img), &sel.build, sel.variant, CLASS) {
                    assert_eq!(sel.build.bd, "25BM");
                    assert_eq!(v.matched, sel.variant == 3);
                    if i == 0 {
                        assert_ne!(sel.variant, 2);
                        count.1 += 1;
                    } else {
                        assert_eq!(sel.variant, 4);
                        count.2 += 1;
                    }
                }
            }
        }
        assert_eq!(count, (55, 5, 1));
        let blank = pixels(captures.join("seasonal-assign.png"));
        let eternal = pixels("../../test/fixtures/class/eternal-assign-whirl-rim.png");
        for (name, img) in [
            ("outside", &blank),
            ("whirl", &whirl),
            ("lunge", &lunge),
            ("eternal", &eternal),
        ] {
            let f = frame(img);
            let start = Instant::now();
            for _ in 0..2000 {
                black_box(page(black_box(&f)));
            }
            let elapsed = start.elapsed() / 2000;
            let start = Instant::now();
            for _ in 0..2000 {
                black_box(read(black_box(&f), black_box(&b), 4, CLASS));
            }
            eprintln!("{name}: page {elapsed:?} read {:?}", start.elapsed() / 2000);
        }
    }
}
