//! Visible tempering candidates only. The game shows possible base rolls;
//! the build records a separate intended value for each equipment slot.
use crate::build_data::{BuildData, BuildVariant};
use crate::paragon::Frame;

type Mask = [u64; 4];
struct Recipe {
    key: &'static str,
    label: &'static str,
    first_x: usize,
    step: usize,
    name: Mask,
    range: Mask,
}

// The same defense icon occurs on ten distinct rows. Require the entire
// visible name and roll range in addition to the icon and panel heading.
#[rustfmt::skip]
const RECIPES:[Recipe;2]=[
    Recipe { key:"Tempered_Generic_LifeMax_Tier3", label:"生命上限", first_x:318, step:3,
        name:[0x003f0808090a0a08,0x00c41f171f1f0a04,0x002f63a3236b2303,0x0005070f07050500],
        range:[0x895161796969a99b,0x0101033202030101,0x7646262646467624,0x1315151515151513] }, // +[90 - 120]
    Recipe { key:"Tempered_Generic_Armor_Tier3", label:"护甲值", first_x:327, step:2,
        name:[0x00163c2eec2ceccc,0x008080b0b3f2b300,0x0081818989cf8980,0x00ff7e7e7e7e7f19],
        range:[0x9951515151519993,0x1915179616171509,0x7050406320405020,0x332c6c4e4b6932b6] }, // +[100 - 350]
];
const TITLE: Mask = [0x2020343434203e00, 0x221414001a280808, 0x3000000632262600, 0x1012040404042800];
const DEFENSE: Mask = [0x8000000000000000, 0x10c0f0d8ecfef6c0, 0x3d79f7df673f1f07, 0x0610004000000000];
const SLOTS: [(&str, &str, &str); 4] =
    [("0", "Helm", "头盔"), ("1", "ChestArmor", "胸甲"), ("3", "Legs", "裤子"), ("8", "Amulet", "护符")];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    values: [[u32; 4]; 2],
}

impl Plan {
    // Construct only at selection changes. A repeated label across slots is
    // one candidate row, with the original independent values kept per slot.
    pub(crate) fn new(build: &BuildData, variant: &BuildVariant) -> Self {
        let mut result = Self::default();
        if build.source.as_ref().map(|s| s.version) != Some(1) {
            return result;
        }
        let accepts =
            |list: &serde_json::Value, key: &str| list.as_array().is_some_and(|a| a.iter().any(|v| v == key));
        for (i, gear) in variant.gear_affixes.iter().enumerate() {
            let Some((id, item)) = variant.gear_source(i) else { continue };
            let Some(slot) = SLOTS
                .iter()
                .position(|&(k, kind, title)| id == k && item["itemType"] == kind && gear.slot == title)
            else {
                continue;
            };
            let Some(mods) = item["mods"].as_array() else { continue };
            for (j, recipe) in RECIPES.iter().enumerate() {
                let mut picks = mods.iter().filter(|m| m["name"] == recipe.key);
                let Some(picked) = picks.next() else { continue };
                let entry = &build.gear_mods[recipe.key];
                if picks.next().is_some()
                    || entry["tempered"] != true
                    || entry["label"] != recipe.label
                    || entry["groupName"] != "老练持久"
                    || entry["descTpl"] != format!("+[{{VALUE}}] {}", recipe.label)
                    || !accepts(&entry["itemType"], SLOTS[slot].1)
                    || !(accepts(&entry["charType"], &build.class_name)
                        || accepts(&entry["charType"], "Generic"))
                    || !gear.labels.contains(&format!("{}（回火）", recipe.label))
                {
                    continue;
                }
                if let Some(value) =
                    picked["value"].as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0)
                {
                    result.values[j][slot] = value;
                }
            }
        }
        result
    }

    pub(crate) fn read(self, frame: &Frame<'_>) -> Option<View> {
        if self.values == [[0; 4]; 2] || !page(frame) {
            return None;
        }
        let mut located = [None; 2];
        let mut duplicated = [false; 2];
        // Search for the plus sign. The list can scroll by a fraction of a
        // row, the category label may leave the viewport, and the visible
        // text can fade at the edges. No ordinal in the list is a target ID.
        for y in 247..1170 {
            let reference = pixel(frame, 210, y)[1];
            if reference <= 125
                || pixel(frame, 210, y - 1)[1] >= 112
                || pixel(frame, 218, y)[1] <= 115
                || pixel(frame, 214, y - 4)[1] <= 112
                || pixel(frame, 214, y + 5)[1] <= 112
            {
                continue;
            }
            let range = mask(frame, (223, y - 7), (3, 2), |[r, g, _]| {
                r * 8 >= reference * 4 && g * 8 >= reference * 3
            });
            for (i, recipe) in RECIPES.iter().enumerate() {
                if self.values[i] == [0; 4] || distance(range, recipe.range) > 4 {
                    continue;
                }
                let title = mask(frame, (recipe.first_x, y - 10), (recipe.step, 3), |[_, g, b]| {
                    g * 8 >= reference * 5 && b * 8 >= reference * 4
                });
                if distance(title, recipe.name) > 5 {
                    continue;
                }
                let icon = mask(frame, (114, y - 16), (2, 6), |[r, g, b]| r > 80 && r > b + 45 && r > g + 25);
                if distance(icon, DEFENSE) > 20 {
                    continue;
                }
                duplicated[i] |= located[i].replace(y as u16).is_some();
            }
        }
        for i in 0..2 {
            if duplicated[i] {
                located[i] = None;
            }
        }
        located.iter().any(Option::is_some).then_some(View { plan: self, located })
    }
}

fn pixel(frame: &Frame<'_>, x: usize, y: usize) -> [u16; 3] {
    let i = (y * frame.width + x) * 4;
    [frame.pixels[i + 2] as u16, frame.pixels[i + 1] as u16, frame.pixels[i] as u16]
}

// Four side-by-side 8×8 samples. The masks are reproduced in the WGC tests.
fn mask(
    f: &Frame<'_>,
    (x, y): (usize, usize),
    (dx, dy): (usize, usize),
    ink: impl Fn([u16; 3]) -> bool,
) -> Mask {
    std::array::from_fn(|block| {
        let mut bits = 0;
        for n in 0..64 {
            bits |= (ink(pixel(f, x + dx * (block * 8 + n % 8), y + dy * (n / 8))) as u64) << n;
        }
        bits
    })
}
fn distance(a: Mask, b: Mask) -> u32 {
    a.iter().zip(b).map(|(a, b)| (a ^ b).count_ones()).sum()
}

pub(crate) fn page(f: &Frame<'_>) -> bool {
    // The left modal has its own heading and a red close button. Neither
    // the generic blacksmith title nor a bag icon authorizes this reader.
    f.width == 2560
        && f.height == 1440
        && f.pixels.len() == f.width * f.height * 4
        && [394, 406, 536].into_iter().all(|x| {
            let [r, g, b] = pixel(f, x, 1248);
            r >= 70 && r > g + 42 && r > b + 42
        })
        && distance(mask(f, (390, 158), (5, 4), |[r, g, b]| r <= 88 && g <= 88 && b <= 88), TITLE) <= 4
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct View {
    plan: Plan,
    located: [Option<u16>; 2],
}
impl View {
    pub(crate) fn lines(self) -> impl Iterator<Item = (i32, i32, i32)> {
        self.located.into_iter().flatten().map(|y| (208, i32::from(y) + 17, 190))
    }

    pub(crate) fn summary(self) -> String {
        let mut parts = Vec::new();
        for (i, row) in self.located.iter().enumerate() {
            if row.is_none() {
                continue;
            }
            let values = self.plan.values[i];
            for (j, &value) in values.iter().enumerate() {
                if value == 0 || values[..j].contains(&value) {
                    continue;
                }
                let slots = SLOTS
                    .iter()
                    .zip(values)
                    .filter_map(|(s, n)| (n == value).then_some(s.2))
                    .collect::<Vec<_>>();
                parts.push(format!("{} {} {}", slots.join("、"), RECIPES[i].label, value));
            }
        }
        format!("制作候选  |  攻略目标 · {}  |  可制作与已回火状态待确认", parts.join("  /  "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character_class::ClassFrame;
    use crate::feedback::Feedback;
    use crate::scene::{self, Scene, SceneTracker};
    use serde_json::{json, Value};
    use std::path::Path;

    fn image(name: &str) -> Vec<u8> {
        let mut i = image::open(format!("../../test/fixtures/temper/{name}.png")).unwrap().into_rgba8();
        assert_eq!(i.dimensions(), (2560, 1440));
        for p in i.pixels_mut() {
            p.0.swap(0, 2);
        }
        i.into_raw()
    }

    fn frame(bytes: &[u8]) -> Frame<'_> {
        Frame { pixels: bytes, width: 2560, height: 1440 }
    }

    fn both() -> Plan {
        Plan { values: [[0, 1500, 0, 0], [2000, 0, 2000, 0]] }
    }

    #[test]
    fn scroll_tracks_the_two_rows_and_never_follows_the_hovered_resistance() {
        let mut tracker = SceneTracker::default();
        for (file, expected) in [("temper-defense", [358, 459]), ("temper-scrolled", [262, 363])] {
            let bytes = image(file);
            let f = frame(&bytes);
            let observed = scene::classify(&f, ClassFrame::new(&bytes, 2560, 1440).unwrap());
            assert_eq!(observed, Scene::Temper);
            tracker.observe(observed);
            tracker.observe(observed);
            let view = both().read(&f).unwrap();
            assert_eq!(view.located, expected.map(Some));
            assert_eq!(view.lines().collect::<Vec<_>>(), expected.map(|y| (208, i32::from(y) + 17, 190)));
            let state = Feedback { temper: Some(view), ..Default::default() };
            assert!(state.visible_in(tracker.actionable(), true, false));
            assert!(!state.visible_in(Scene::Equipment, true, false));
            assert!(state.summary().contains("制作候选") && state.summary().contains("攻略目标"));
            assert!(state.summary().contains("胸甲 生命上限 1500"));
            assert!(state.summary().contains("头盔、裤子 护甲值 2000"));
            assert!(!state.summary().contains("已命中"));
            assert!(Plan::default().read(&f).is_none());
        }
        for file in ["temper-empty", "smith-upgrade"] {
            let bytes = image(file);
            let f = frame(&bytes);
            assert!(!page(&f));
            assert!(both().read(&f).is_none());
            let observed = scene::classify(&f, ClassFrame::new(&bytes, 2560, 1440).unwrap());
            assert_ne!(observed, Scene::Temper);
            tracker.observe(observed);
            assert_ne!(tracker.actionable(), Scene::Temper);
        }
    }

    #[test]
    fn wait_for_a_complete_unambiguous_visible_title_icon_and_range() {
        let p = image("temper-defense");
        let occluded = |x: usize, y: usize, w: usize, h: usize| {
            let mut copy = p.clone();
            for v in y..y + h {
                copy[(v * 2560 + x) * 4..(v * 2560 + x + w) * 4].fill(0);
            }
            both().read(&frame(&copy))
        };
        assert!(occluded(390, 155, 156, 37).is_none());
        for (x, w) in [(116, 59), (225, 90), (319, 85)] {
            assert_eq!(occluded(x, 330, w, 60).unwrap().located, [None, Some(459)]);
        }
        let mut changed = p.clone();
        changed.copy_within(320 * 2560 * 4..405 * 2560 * 4, 522 * 2560 * 4);
        assert_eq!(both().read(&frame(&changed)).unwrap().located, [None, Some(459)]);
        // Synthetic off-grid movement on the same native pixels.
        changed.copy_from_slice(&p);
        changed.copy_within(319 * 2560 * 4..507 * 2560 * 4, 336 * 2560 * 4);
        assert_eq!(both().read(&frame(&changed)).unwrap().located, [Some(375), Some(476)]);
        assert!(!page(&Frame { pixels: &p, width: 2559, height: 1440 }));
        assert!(!page(&frame(&p[..p.len() - 1])));
    }

    #[test]
    fn ordinary_armor_and_ineligible_or_conflicting_catalog_rows_are_not_candidates() {
        let key = RECIPES[1].key;
        let mut raw = json!({
            "bd":"25BM","class":"Barbarian","title":"样例",
            "source":{"version":1,"revision":"1797043679434","catalogs":{},"issues":[]},
            "gearMods":{(key):{"charType":["Barbarian"],"itemType":["Helm"],"label":"护甲值",
                "tempered":true,"descTpl":"+[{VALUE}] 护甲值","groupName":"老练持久"}},
            "variants":[{"name":"方案","nodes":[],"totalPoints":0,
                "gearAffixes":[{"slot":"头盔","name":"主宰的威能","labels":["护甲值","护甲值（回火）"],"unresolved":0}],
                "source":{"number":1,"gear":{"0":{"name":"主宰的威能","itemType":"Helm",
                    "mods":[{"name":"S04_Armor","value":1225},{"name":key,"value":2000}]}}}}]
        });
        let read = |v: Value| {
            let b = serde_json::from_value::<BuildData>(v).unwrap().with_item_power();
            Plan::new(&b, &b.variants[0])
        };
        assert_eq!(read(raw.clone()).values[1], [2000, 0, 0, 0]);
        for (field, invalid) in [
            ("charType", json!(["Druid"])),
            ("itemType", json!(["Legs"])),
            ("tempered", json!(false)),
            ("label", json!("生命上限")),
            ("groupName", json!("未知")),
            ("descTpl", json!("+[{VALUE}]% 护甲值")),
        ] {
            let mut bad = raw.clone();
            bad["gearMods"][key][field] = invalid;
            assert_eq!(read(bad), Plan::default());
        }
        let mut old = raw.clone();
        old.as_object_mut().unwrap().remove("gearMods");
        assert_eq!(read(old), Plan::default());
        raw["variants"][0]["source"]["gear"]["0"]["mods"].as_array_mut().unwrap().pop();
        assert_eq!(read(raw), Plan::default());
    }

    #[test]
    #[ignore = "requires D4_IMPORT_EXPORT with the 55 imported public selections"]
    fn temper_targets_survive_the_selected_equipment_mapping() {
        let dir = std::env::var_os("D4_IMPORT_EXPORT").unwrap();
        let top = image("temper-defense");
        let scroll = image("temper-scrolled");
        let mut count = [0, 0];
        let mut total = 0;
        for entry in std::fs::read_dir(Path::new(&dir)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|s| s != "json") {
                continue;
            }
            let sel: crate::desktop_session::Selection =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            sel.build.validate_selection(sel.variant).unwrap();
            let b = sel.build.with_item_power();
            let v = &b.variants[sel.variant];
            let plan = Plan::new(&b, v);
            for i in 0..2 {
                count[i] += plan.values[i].iter().filter(|&&value| value != 0).count();
            }
            total += 1;
            for (p, expected) in [(&top, [358, 459]), (&scroll, [262, 363])] {
                let view = plan.read(&frame(p));
                match (b.bd.as_str(), sel.variant + 1) {
                    ("25BM", 5) => {
                        let actual = view.unwrap();
                        assert_eq!(actual.located, [None, Some(expected[1])]);
                        assert!(actual.summary().contains("头盔、胸甲、裤子 护甲值 2000"));
                        assert!(!actual.summary().contains("1225"));
                        println!("25BM/5 {:?} {}", actual.located, actual.summary());
                    }
                    ("25Cq", 4) => {
                        let actual = view.unwrap();
                        assert_eq!(actual.located, [Some(expected[0]), None]);
                        assert!(actual.summary().contains("头盔、胸甲、裤子 生命上限 1500"));
                        println!("25Cq/4 {:?} {}", actual.located, actual.summary());
                    }
                    ("25Cq", 1 | 2) => assert!(view.is_none()),
                    ("25BM", 1) => assert_eq!(view.unwrap().located, expected.map(Some)),
                    ("25Ks", 1) => assert!(view.unwrap().summary().contains("护符")),
                    _ => {}
                }
            }
        }
        assert_eq!((total, count), (55, [129, 18]));
    }
}
