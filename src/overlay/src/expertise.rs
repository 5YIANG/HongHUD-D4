//! Barbarian weapon expertise, zhCN. Only the verified native 1440p side panel.
//! The selected technique requires matching *visible* slot and row glyphs.
//! A red row, a white hover ring or a completed progress bar alone proves nothing.
use crate::build_data::{class_mechanics::definition, BuildData};
use crate::character_class::CharacterClass;
use crate::paragon::Frame;

pub(crate) mod soul_shards;

type Point = (usize, usize);
type Mask = [u64; 4];
struct Row {
    key: &'static str,
    title: &'static str,
    text: Point,
    icon: Point,
    rank: Point, // left of the right-aligned two-digit counter
    badge: Point,
    ink: Mask,
}

// The catalog order is different from the client. These are text samples from
// expertise-side.png, in panel order. No row has a baked-in level or selection.
#[rustfmt::skip]
const ROWS:[Row;7]=[
    Row {key:"Barbarian_WeaponExpertise_1HAxe", title:"单手斧专精", text:(1960,251),
        icon:(1879,282),rank:(2272,303),badge:(1869,332),
        ink:[0x0808281e0a0a0614, 0x2202c2ca42824700, 0x41618390fb21a321, 0x54565c5c7f747e24]},
    Row {key:"Barbarian_WeaponExpertise_1HMace", title:"单手锤专精", text:(2020,410),
        icon:(1940,443),rank:(2332,463),badge:(1930,492),
        ink:[0x0808281e0a0a0614, 0x824282ea82e2e720, 0x47618393fb27a122, 0x54565c5c7f747e24]},
    Row {key:"Barbarian_WeaponExpertise_1HSword", title:"单手剑专精", text:(2058,574),
        icon:(1978,605),rank:(2371,626),badge:(1968,654),
        ink:[0x0808281e0a0a0614, 0x22c282ea8202c740, 0x42608191f921a122, 0x54565c5c7f747e24]},
    Row {key:"Barbarian_WeaponExpertise_2HAxe", title:"双手斧专精", text:(2073,734),
        icon:(1992,766),rank:(2385,787),badge:(1982,816),
        ink:[0x203e161006243e00, 0x2202c2ca42824700, 0x41618390fb21a321, 0x54565c5c7f747e24]},
    Row {key:"Barbarian_WeaponExpertise_2HPolearm", title:"长柄武器专精", text:(2059,899),
        icon:(1978,928),rank:(2371,951),badge:(1968,979),
        ink:[0x8296c888a0849082, 0x28e86aed4c0ee408, 0xe2e1f99121fbeb01, 0x10982024fe08a808]},
    Row {key:"Barbarian_WeaponExpertise_2HSword", title:"双手剑专精", text:(2020,1060),
        icon:(1940,1089),rank:(2332,1112),badge:(1930,1140),
        ink:[0x203e161006243e00, 0x22c282ea8202c740, 0x42608191f921a122, 0x54565c5c7f747e24]},
    Row {key:"Barbarian_WeaponExpertise_2HMace", title:"双手锤专精", text:(1960,1222),
        icon:(1879,1251),rank:(2272,1274),badge:(1870,1302),
        ink:[0x203e161006243e00, 0x824282ea82e2e720, 0x47618393fb27a122, 0x54565c5c7f747e24]},
];
const HEADING: Mask = [0x0067262e14105010, 0x0048480810284878, 0x000101434040e181, 0x8081c0828084c780];
const TECHNIQUE: Mask = [0xc36e263e14ff5010, 0xeaeaefc4fe6aeaea, 0x94c4e4a6c4444444, 0x81041c08e9485d00];
#[rustfmt::skip]
const RANKS:[(u8,Mask,[u64;3]);5]=[
    (0,[0x8022222222223600,0x0080818082a0c400,0x008888888888d800,0],
       [0x0000008080808000,0x00007363e1e16333,0]),
    (1,[0x8008080808080800,0x0080818082a0c400,0x008888888888d800,0],
       [0,0x003e1c1c1c1c1c1c,0]),
    (4,[0x8020222424081000,0x0080818082a0c400,0x008888888888d800,0],
       [0x0000004080000000,0x003c1c1c1d1e1c18,0]),
    (7,[0x8008081010202200,0x0080818082a0c400,0x008888888888d800,0],
       [0x0000000000004080,0x0007060e0c18003f,0]),
    (10,[0x0008888888880800,0x0049109010100900,0x0020202020212000,0x0024424242422400],
       [0x00f8707070707070,0x00c07030303070c0,0x00060c1c1c1c0c06]),
];

fn pixel(f: &Frame<'_>, x: usize, y: usize) -> [u8; 3] {
    let i = (y * f.width + x) * 4;
    [f.pixels[i + 2], f.pixels[i + 1], f.pixels[i]]
}

fn white([r, g, b]: [u8; 3]) -> bool {
    b >= 132 && g >= 143 && r >= 155
}
fn amber([r, g, b]: [u8; 3]) -> bool {
    r > 75 && r.saturating_sub(g) > 39 && r.saturating_sub(b) > 49
}
fn pale([r, g, b]: [u8; 3]) -> bool {
    b > 104 && r.saturating_sub(b) < 47 && g.saturating_sub(b) < 32
}

// One u64 per 8×8 block, from left to right. A sampled change in a letter
// invalidates that row without turning a different row into the target.
fn mask<const N: usize>(
    f: &Frame<'_>,
    (x, y): Point,
    (dx, dy): Point,
    ink: impl Fn([u8; 3]) -> bool,
) -> [u64; N] {
    std::array::from_fn(|block| {
        let mut bits = 0;
        for i in 0..64 {
            bits |= (ink(pixel(f, x + dx * (block * 8 + i % 8), y + dy * (i / 8))) as u64) << i;
        }
        bits
    })
}

fn distance<const N: usize>(a: [u64; N], b: [u64; N]) -> u32 {
    a.iter().zip(b).map(|(a, b)| (a ^ b).count_ones()).sum()
}

pub(crate) fn page(f: &Frame<'_>) -> bool {
    // Reject other pages before sampling any text.
    f.width == 2560
        && f.height == 1440
        && f.pixels.len() == 2560 * 1440 * 4
        && [2269, 2284, 2314].into_iter().all(|x| amber(pixel(f, x, 16)))
        && distance(mask(f, (2019, 123), (4, 4), |[r, g, b]| r <= 88 && g <= 88 && b <= 88), HEADING) <= 4
        && distance(mask(f, (1747, 634), (3, 3), white), TECHNIQUE) <= 4
}

impl Row {
    fn visible(&self, f: &Frame<'_>) -> bool {
        distance(mask(f, self.text, (4, 3), white), self.ink) <= 4
            // Untrained rows have a dim label. Require the same lettering
            // plus two independent zeroes, never a dim or hidden label alone.
            || (self.level(f) == Some(0)
                && distance(mask(f, self.text, (4, 3), |[r, g, b]| {
                    r >= 100 && g >= 88 && b >= 77
                }), self.ink) <= 4)
    }

    fn level(&self, f: &Frame<'_>) -> Option<u8> {
        // The suffix /10 stays aligned while the numerator grows by 12 px.
        // The separate icon badge moves at most one pixel when centered.
        let counter = |x| mask(f, (x, self.rank.1), (2, 3), |[r, g, _]| r >= 105 && g >= 105);
        let numbers = [counter(self.rank.0 + 12), counter(self.rank.0)];
        let (x, y) = self.badge;
        let mut candidates = RANKS.iter().filter(|(level, n, b)| {
            distance(numbers[usize::from(*level == 10)], *n) <= 2
                && (y - 1..=y + 1).any(|v| (x - 1..=x + 1).any(|u| {
                    distance(mask(f, (u, v), (1, 2), white), *b) <= 2
                }))
        });
        let first = candidates.next()?.0;
        candidates.next().is_none().then_some(first)
    }
}

const SLOT: Point = (1795, 767);

fn filled(f: &Frame<'_>, (x, y): Point) -> bool {
    [x - 26, x + 26].into_iter().all(|u| amber(pixel(f, u, y + 15)))
}

fn same_glyph(f: &Frame<'_>, (x, y): Point) -> bool {
    let (mut union, mut common) = (0, 0);
    for v in (0..=72).step_by(2) {
        for u in (0..=60).step_by(2) {
            let a = pale(pixel(f, SLOT.0 - 30 + u, SLOT.1 - 36 + v));
            let b = pale(pixel(f, x - 30 + u, y - 36 + v));
            union += usize::from(a || b);
            common += usize::from(a && b);
        }
    }
    (90..=600).contains(&union) && common * 100 >= union * 85
}

fn selected(f: &Frame<'_>) -> Option<usize> {
    if !filled(f, SLOT) {
        return None;
    }
    let mut hits = ROWS.iter().enumerate().filter(|(_, row)| {
        let (x, y) = row.icon;
        filled(f, row.icon) && amber(pixel(f, x + 260, y)) && row.visible(f) && same_glyph(f, row.icon)
    });
    let (i, _) = hits.next()?;
    hits.next().is_none().then_some(i)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct View {
    target: usize,
    selected: Option<usize>,
    level: Option<u8>,
}

impl View {
    pub(crate) fn matched(self) -> bool {
        self.selected == Some(self.target)
    }

    pub(crate) fn line(self) -> (i32, i32, i32) {
        let row = &ROWS[self.target];
        (row.text.0 as i32, row.text.1 as i32 + 27, row.title.chars().count() as i32 * 24)
    }

    pub(crate) fn summary(self) -> String {
        let title = ROWS[self.target].title;
        let level = self.level.map_or_else(|| "等级待确认".to_owned(), |n| format!("{n}/10"));
        let status = match self.selected {
            Some(_) if self.matched() => "技巧槽已选".to_owned(),
            Some(i) => format!("技巧槽当前为{}", ROWS[i].title),
            None => "技巧槽待确认".to_owned(),
        };
        format!("攻略 · {title}  |  当前 {level} · {status}")
    }
}

pub(crate) fn read(
    f: &Frame<'_>,
    build: &BuildData,
    index: usize,
    class: Option<CharacterClass>,
) -> Option<View> {
    if class != Some(CharacterClass::Barbarian) || build.class_name != "Barbarian" || !page(f) {
        return None;
    }
    let original = build.variants.get(index)?.source.as_ref()?;
    if build.source.as_ref()?.version != 1
        || original.number != index + 1
        || build.class_catalog["char"] != build.class_name
    {
        return None;
    }
    let [choice] = original.fields.get("expertise")?.as_array()?.as_slice() else { return None };
    let key = choice.as_str()?;
    let definition = definition(&build.class_catalog["expertise"], "Barbarian", key)?;
    let target = ROWS.iter().position(|row| row.key == key && definition["name"] == row.title)?;
    let row = &ROWS[target];
    if !row.visible(f) {
        return None;
    }
    let level = (definition["ranks"] == 10).then(|| row.level(f)).flatten();
    Some(View { target, selected: selected(f), level })
}

// A confirmed character always takes precedence. A unique class-specific
// title can supply a local signal that expires on leaving the panel.
pub(crate) fn confirmed(
    tracked: Option<CharacterClass>,
    scene: crate::scene::Scene,
) -> Option<CharacterClass> {
    tracked.or(match scene {
        crate::scene::Scene::Expertise => Some(CharacterClass::Barbarian),
        crate::scene::Scene::SoulShards => Some(CharacterClass::Warlock),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character_class::ClassFrame;
    use crate::scene::{self, Scene, SceneTracker};
    use serde_json::{json, Value};

    fn image(name: &str) -> Vec<u8> {
        let mut image =
            image::open(format!("../../test/fixtures/class/expertise-{name}.png")).unwrap().into_rgba8();
        assert_eq!(image.dimensions(), (2560, 1440));
        for pixel in image.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        image.into_raw()
    }

    fn frame(pixels: &[u8]) -> Frame<'_> {
        Frame { pixels, width: 2560, height: 1440 }
    }

    fn build() -> BuildData {
        let source: Value =
            serde_json::from_str(include_str!("../../../test/fixtures/class-mechanics.json")).unwrap();
        let plan = source["plans"].as_array().unwrap().iter().find(|p| p["bd"] == "25BM").unwrap();
        serde_json::from_value::<BuildData>(json!({
            "bd":"25BM","title":"实测","class":"Barbarian",
            "source":{"version":1,"revision":plan["revision"],"catalogs":source["catalogs"],"issues":[]},
            "classCatalog":{"char":"Barbarian","expertise":source["expertise"]},
            "variants":plan["variants"].as_array().unwrap().iter().map(|v|json!({
                "name":"方案","nodes":[],"totalPoints":0,"source":v
            })).collect::<Vec<_>>()
        }))
        .unwrap()
        .with_class_hints()
    }

    #[test]
    fn same_technique_with_and_without_the_selected_tooltip_or_a_second_red_hover_row() {
        let mut b = build();
        assert!(b.has_guidance(&b.variants[4]));
        b.variants[0].source.as_mut().unwrap().fields.insert("expertise".into(), json!([ROWS[0].key]));
        for name in ["side", "current", "axe"] {
            let bytes = image(name);
            let f = frame(&bytes);
            let cf = ClassFrame::new(&bytes, 2560, 1440).unwrap();
            assert!(page(&f), "{name}");
            let observed = scene::classify(&f, cf);
            assert_eq!(observed, Scene::Expertise, "{name}");
            let mut tracker = SceneTracker::default();
            let mut classes = crate::character_class::ClassTracker::default();
            let now = std::time::Instant::now();
            tracker.observe_frame(observed, Some(cf));
            classes.update(cf, now, false);
            assert!(confirmed(classes.confirmed(), tracker.actionable()).is_none());
            tracker.observe_frame(observed, Some(cf));
            classes.update(cf, now + std::time::Duration::from_millis(100), false);
            let class = confirmed(classes.confirmed(), tracker.actionable());
            assert_eq!(class, Some(CharacterClass::Barbarian));
            for (i, expected) in [1, 4, 10, 1, 10, 10, 10].into_iter().enumerate() {
                let row = &ROWS[i];
                assert!(row.visible(&f), "{name} {}", row.title);
                assert_eq!(row.level(&f), Some(expected), "{name} {}", row.title);
            }
            let actual = read(&f, &b, 4, class).unwrap();
            assert_eq!(actual, View { target: 4, selected: Some(4), level: Some(10) });
            assert!(actual.matched() && actual.summary().contains("技巧槽已选"));
            assert_eq!(actual.line(), (2059, 926, 144));
            // Synthetic author change only. The real 25BM variants all choose polearm.
            let other = read(&f, &b, 0, class).unwrap();
            assert_eq!(other, View { target: 0, selected: Some(4), level: Some(1) });
            assert_eq!(other.line(), (1960, 278, 120));
            assert!(!other.matched() && other.summary().contains("技巧槽当前为长柄武器专精"));
            assert!(read(&f, &b, 4, confirmed(Some(CharacterClass::Rogue), observed)).is_none());
            tracker.observe(Scene::Unknown);
            assert!(confirmed(None, tracker.actionable()).is_none());
            assert!(read(&f, &b, 4, None).is_none());
        }
    }

    #[test]
    fn eternal_counters_change_width_without_reusing_the_previous_characters_level() {
        let mut p = image("eternal");
        let f = frame(&p);
        assert!(page(&f));
        for (row, expected) in ROWS.iter().zip([0, 7, 4, 10, 10, 10, 10]) {
            assert!(row.visible(&f), "{}", row.title);
            assert_eq!(row.level(&f), Some(expected), "{}", row.title);
        }
        let v = read(&f, &build(), 4, Some(CharacterClass::Barbarian)).unwrap();
        assert!(v.matched() && v.level == Some(10));
        // The same row was level 1 on the seasonal character. A stale badge
        // must not confirm a new 0/10 counter.
        let previous = image("side");
        let (x, y) = ROWS[0].badge;
        for v in y - 2..y + 18 {
            let start = (v * 2560 + x - 2) * 4;
            p[start..start + 112].copy_from_slice(&previous[start..start + 112]);
        }
        assert_eq!(ROWS[0].level(&frame(&p)), None);
        assert!(!ROWS[0].visible(&frame(&p)));
    }

    #[test]
    fn occlusion_never_uses_the_level_cap_or_the_hovered_orb_as_fallback() {
        let mut p = image("axe");
        let mut b = build();
        let mut crop = |x: usize, y: usize, w: usize, h: usize| {
            for v in y..y + h {
                p[(v * 2560 + x) * 4..(v * 2560 + x + w) * 4].fill(0);
            }
            read(&frame(&p), &b, 4, Some(CharacterClass::Barbarian))
        };
        let v = crop(1968, 979, 24, 18).unwrap();
        assert!(v.matched() && v.level.is_none() && v.summary().contains("等级待确认"));
        let v = crop(1750, 721, 90, 92).unwrap();
        assert!(v.selected.is_none() && !v.matched() && v.summary().contains("技巧槽待确认"));
        assert!(crop(2057, 895, 160, 30).is_none());
        let p = image("side");
        let mut f = frame(&p);
        let class = Some(CharacterClass::Barbarian);
        assert!(read(&f, &b, 8, class).is_none());
        b.variants[4].source.as_mut().unwrap().fields.insert("expertise".into(), json!([]));
        assert!(read(&f, &b, 4, class).is_none());
        b.class_catalog = Value::Null;
        assert!(read(&f, &b, 0, class).is_none());
        f.width = 2559;
        assert!(!page(&f));
        assert!(!page(&frame(&p[..p.len() - 1])));
    }

    #[test]
    #[ignore = "requires current D4_IMPORT_EXPORT and the adjacent screens in D4_EXPERTISE_WGC"]
    fn real_session_rejects_the_tree_assignment_and_paragon() {
        use std::{env, fs, path::PathBuf};
        let root = PathBuf::from(env::var_os("D4_IMPORT_EXPORT").unwrap());
        let sel: crate::desktop_session::Selection =
            serde_json::from_slice(&fs::read(root.join("25BM-5.json")).unwrap()).unwrap();
        sel.build.validate_selection(sel.variant).unwrap();
        let b = sel.build.with_class_hints();
        let class = Some(CharacterClass::Barbarian);
        let rgba = image("axe");
        let f = frame(&rgba);
        let v = read(&f, &b, sel.variant, class).unwrap();
        assert_eq!(v, View { target: 4, selected: Some(4), level: Some(10) });
        println!("{} {:?}", v.summary(), v.line());
        let root = PathBuf::from(env::var_os("D4_EXPERTISE_WGC").unwrap());
        for name in ["tree-side", "tree-full", "pad-paragon-34", "assign"] {
            let mut image = image::open(root.join(format!("{name}.png"))).unwrap().into_rgba8();
            for pixel in image.pixels_mut() {
                pixel.0.swap(0, 2);
            }
            let f = frame(image.as_raw());
            assert!(!page(&f), "{name}");
            assert_ne!(
                scene::classify(&f, ClassFrame::new(f.pixels, f.width, f.height).unwrap()),
                Scene::Expertise
            );
            assert!(read(&f, &b, sel.variant, class).is_none());
        }
    }
}
