//! Loose gems share the socketables cell, CPU worker and F8 panel with
//! loose runes. Inventory counts do not describe filled or available sockets.
use super::super::{content_stamp, translated};
use super::{
    compact, publish, AffixIssue, BuildData, Caption, Line, Plan, RectI, ScanJob, ScanOutcome,
    TextStamp,
};

const HOSTS: [&str; 3] = ["武器", "防具", "首饰"];

// The gray border can merge into the card shortcuts or the character UI.
// Locate the two glyphs "宝石" just left of a proven white hover border.
// The label only supplies a crop. OCR must independently read it and all
// three effects, the title and the level, before we report any result.
pub(super) fn locate(frame: &[u8], size: (usize, usize), column: i32, row: i32) -> Option<RectI> {
    if size != (2560, 1440) || frame.len() != 2560 * 1440 * 4 || !(600..2500).contains(&column) {
        return None;
    }
    let ink = |x: i32, y: i32| frame[((y * 2560 + x) * 4 + 1) as usize] >= 130;
    const MASK: [u64; 3] = [0xff2020202001ff20, 0x8781a0c08004e700, 0x404040400001ff00];
    for y in (row - 590).max(70)..(row - 70).min(1095) {
        for x in [column, column + 1, column - 1] {
            if !ink(x - 529, y + 1)
                || ink(x - 538, y + 1)
                || !ink(x - 538, y + 4)
                || !ink(x - 519, y + 4)
            {
                continue;
            }
            let mut diff = 0;
            for (block, expected) in MASK.iter().enumerate() {
                let mut sample = 0u64;
                for i in 0..64 {
                    let px = x - 539 + block as i32 * 16 + (i % 8) * 2;
                    sample |= u64::from(ink(px, y + 1 + i / 8 * 3)) << i;
                }
                diff += (sample ^ expected).count_ones();
                if diff > 5 {
                    break;
                }
            }
            if diff <= 5 {
                return Some(RectI {
                    x: x - 568,
                    y: y - 70,
                    w: 496,
                    h: 416,
                });
            }
        }
    }
    None
}

#[derive(Debug)]
struct Entry {
    id: u32,
    name: String,
    family: String,
    level: u32,
    effects: [String; 3],
    slots: Vec<(String, usize)>,
    hosts: [bool; 3],
}

#[derive(Debug, Default)]
pub(super) struct Catalog(Vec<Entry>);

fn normalize(raw: &str) -> String {
    compact(raw).replace('×', "x")
}

impl Catalog {
    pub(super) fn new(build: &BuildData) -> Self {
        Self(
            build
                .gem_catalog()
                .map(|g| Entry {
                    id: g.id,
                    name: g.name.clone(),
                    family: g
                        .key
                        .rsplit_once('_')
                        .map_or(g.key.as_str(), |(k, _)| k)
                        .into(),
                    level: g.require_lv,
                    effects: HOSTS.map(|host| normalize(g.line(host).unwrap_or_default())),
                    slots: Vec::new(),
                    hosts: [false; 3],
                })
                .collect(),
        )
    }

    pub(super) fn add(&mut self, id: u32, host: &str, slot: &str) {
        let Some(entry) = self.0.iter_mut().find(|g| g.id == id) else {
            return;
        };
        let Some(i) = HOSTS.iter().position(|h| *h == host) else {
            return;
        };
        entry.hosts[i] = true;
        if let Some((_, n)) = entry.slots.iter_mut().find(|(s, _)| s == slot) {
            *n += 1;
        } else {
            entry.slots.push((slot.to_owned(), 1));
        }
    }

    pub(super) fn has_targets(&self) -> bool {
        self.0.iter().any(|e| !e.slots.is_empty())
    }
}

fn one<T>(mut iter: impl Iterator<Item = T>) -> Option<T> {
    let value = iter.next()?;
    iter.next().is_none().then_some(value)
}

struct Read<'a, 'b> {
    gem: &'a Entry,
    quantity: Option<u32>,
    title: &'b Line,
    kind: &'b Line,
    effects: [&'b Line; 3],
    level: &'b Line,
}

fn identify<'a, 'b>(catalog: &'a Catalog, lines: &'b [Line]) -> Option<Read<'a, 'b>> {
    let kind = one(lines.iter().filter(|l| compact(&l.text) == "宝石"))?;
    let k = kind.rect;
    let title = one(lines
        .iter()
        .filter(|l| (30..=68).contains(&(k.y - l.rect.y)) && (k.x - l.rect.x).abs() <= 15))?;
    let raw = compact(&title.text);
    let (name, quantity) = super::stack(&raw)?;
    let level = one(lines
        .iter()
        .filter(|l| compact(&l.text).starts_with("需要等级")))?;
    if !(270..=355).contains(&(level.rect.y - k.y)) || !(240..=395).contains(&(level.rect.x - k.x))
    {
        return None;
    }
    let level_text = compact(&level.text);
    let required = level_text.strip_prefix("需要等级:")?;
    if !required.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let required = required.parse::<u32>().ok()?;
    let mut effects = [kind; 3];
    let mut values = std::array::from_fn(|_| String::new());
    for (i, host) in HOSTS.iter().enumerate() {
        let line = one(lines.iter().filter(|l| l.text.contains(host)))?;
        if !(0..=65).contains(&(line.rect.x - k.x))
            || (line.rect.y - k.y - 163 - i as i32 * 35).abs() > 14
        {
            return None;
        }
        let text = normalize(&line.text);
        let text = text.strip_prefix(['。', '·']).unwrap_or(&text);
        values[i] = text.strip_prefix(host)?.strip_prefix(':')?.to_owned();
        effects[i] = line;
    }
    // The seven pairs of rough gems each share an icon and display name.
    // A positive must be unique in the whole catalog, including non-targets.
    let gem = one(catalog
        .0
        .iter()
        .filter(|e| e.name == name && e.level == required && e.effects == values))?;
    Some(Read {
        gem,
        quantity,
        title,
        kind,
        effects,
        level,
    })
}

pub(super) fn finish(job: &ScanJob, lines: &[Line], plan: &Plan) -> ScanOutcome {
    if job.height != 1440 {
        return Err(AffixIssue::ReadFailed);
    }
    let r = identify(&plan.gems, lines).ok_or(AffixIssue::ReadFailed)?;
    let e = r.gem;
    let label = r
        .quantity
        .map_or_else(|| e.name.clone(), |n| format!("{} × {n}", e.name));
    let mut details = vec![format!("背包 · {label} · 需要等级 {}", e.level)];
    let mut rows = Vec::new();
    let status = if !e.slots.is_empty() {
        let stripe = |l: &Line| RectI {
            x: l.rect.x - 8,
            w: 4,
            ..l.rect
        };
        rows.push(stripe(r.title));
        let slots = e
            .slots
            .iter()
            .map(|(slot, n)| format!("{slot} ×{n}"))
            .collect::<Vec<_>>()
            .join("、");
        details.push(format!("攻略 · {slots}"));
        for (i, line) in r.effects.iter().enumerate() {
            if e.hosts[i] {
                rows.push(stripe(line));
                details.push(format!("{} · {}", HOSTS[i], e.effects[i]));
            }
        }
        format!("攻略 · {slots}")
    } else if plan.incomplete {
        details.push("攻略插孔待核".into());
        "攻略插孔待核".into()
    } else if let Some(target) = one(plan
        .gems
        .0
        .iter()
        .filter(|g| g.family == e.family && !g.slots.is_empty()))
    {
        let text = format!("品阶不同 · 攻略{}", target.name);
        details.push(text.clone());
        text
    } else {
        details.push("本方案未指定该宝石".into());
        "本方案未指定".into()
    };
    details.push("仅核对背包卡 · 镶嵌状态未知".into());
    let summary = format!("背包 · {label}  |  {status}");

    // Right-aligned level text is outside a normal gear stamp. Include
    // all six decisive rows so a changed stack or grade expires immediately.
    let c = job.crop;
    if c.w <= 0 || c.h <= 0 || job.pixels.len() != c.w as usize * c.h as usize * 4 {
        return Err(AffixIssue::Incomplete);
    }
    let mut regions = Vec::with_capacity(6);
    for line in [r.title, r.kind]
        .into_iter()
        .chain(r.effects)
        .chain([r.level])
    {
        let rect = line.rect;
        let local = translated(rect, (-c.x, -c.y));
        if local.x < 0 || local.y < 0 || local.x + local.w > c.w || local.y + local.h > c.h {
            return Err(AffixIssue::Incomplete);
        }
        let stamp = content_stamp(&job.pixels, c.w as usize, c.h as usize, local, job.height);
        if stamp.0.is_empty() {
            return Err(AffixIssue::Incomplete);
        }
        regions.push((rect, stamp));
    }
    let stamp = TextStamp { source: c, regions };
    publish(
        job,
        plan,
        [r.title, r.kind],
        Caption {
            slot: "宝石",
            label,
            rows,
            details,
            summary,
        },
        stamp,
    )
}

#[cfg(test)]
mod tests {
    use super::super::super::CardStatus;
    use super::super::{AffixScanner, Focus};
    use super::*;
    use std::{
        path::{Path, PathBuf},
        time::{Duration, Instant},
    };

    fn card() -> Vec<Line> {
        [
            ("红宝石（2）", 20, 15),
            ("宝石", 20, 65),
            ("武器：×18%火焰与神圣伤害增倍", 54, 228),
            ("防具：+30 点力量", 54, 263),
            ("首饰：+450 点火焰抗性", 54, 298),
            ("需要等级：15", 345, 375),
        ]
        .into_iter()
        .map(|(s, x, y)| Line {
            text: s.to_owned(),
            rect: RectI {
                x,
                y,
                w: 100,
                h: 25,
            },
            number_x: None,
        })
        .collect()
    }

    #[test]
    fn title_level_and_each_host_are_independent_requirements() {
        let ruby = || Entry {
            id: 1,
            name: "红宝石".into(),
            family: "Ruby".into(),
            level: 15,
            effects: [
                "x18%火焰与神圣伤害增倍".into(),
                "+30点力量".into(),
                "+450点火焰抗性".into(),
            ],
            slots: Vec::new(),
            hosts: [false; 3],
        };
        let mut catalog = Catalog(vec![ruby()]);
        let mut stack = card();
        assert_eq!(identify(&catalog, &stack).unwrap().quantity, Some(2));
        stack[0].text = "红宝石".into();
        assert_eq!(identify(&catalog, &stack).unwrap().quantity, None);
        for i in 0..6 {
            let mut rows = card();
            rows.remove(i);
            assert!(identify(&catalog, &rows).is_none());
        }
        for (i, bad) in [
            (0, "红宝石(0)"),
            (0, "赫拉迪姆红宝石(2)"),
            (1, "稀有宝石"),
            (2, "武器:+18%火焰与神圣伤害增倍"),
            (3, "防具:+120点力量"),
            (4, "首饰:+450点火焰伤害"),
            (5, "需要等级:30"),
        ] {
            let mut rows = card();
            rows[i].text = bad.into();
            assert!(identify(&catalog, &rows).is_none(), "{bad}");
        }
        let mut moved = card();
        moved[4].rect.x += 540;
        assert!(identify(&catalog, &moved).is_none());
        let mut duplicate = card();
        duplicate.push(card().remove(2));
        assert!(identify(&catalog, &duplicate).is_none());
        catalog.add(1, "防具", "胸甲");
        catalog.add(1, "防具", "胸甲");
        let found = identify(&catalog, &stack).unwrap();
        assert_eq!(found.gem.hosts, [false, true, false]);
        assert_eq!(found.gem.slots, [("胸甲".to_owned(), 2)]);
        catalog.0.push(Entry { id: 2, ..ruby() });
        assert!(identify(&catalog, &stack).is_none());
        catalog.0[1].level = 10;
        assert_eq!(identify(&catalog, &stack).unwrap().gem.id, 1);
    }

    fn selection(file: &str) -> BuildData {
        let root = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let b: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(root.join(file)).unwrap()).unwrap();
        b.build.with_item_power()
    }

    #[test]
    #[ignore = "requires 55 desktop socket selections in D4_IMPORT_EXPORT"]
    fn gem_only_variants_and_same_name_rough_gems() {
        let root = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let (mut sessions, mut gems) = (0, 0);
        for entry in std::fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|s| s != "json") {
                continue;
            }
            let s: crate::desktop_session::Selection =
                serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            sessions += 1;
            let b = s.build.with_item_power();
            if let Some(plan) = Plan::new(&b, s.variant) {
                gems += plan
                    .gems
                    .0
                    .iter()
                    .flat_map(|g| g.slots.iter().map(|(_, n)| n))
                    .sum::<usize>();
                if b.bd == "26b0" {
                    assert!(plan.catalog.is_empty());
                    assert!(plan.gems.has_targets());
                }
            }
        }
        assert_eq!((sessions, gems), (55, 375));
        let b = selection("25BM-5.json");
        let plan = Plan::new(&b, 4).unwrap();
        assert_eq!(plan.gems.0.len(), 63);
        let mut rough = 0;
        for g in &plan.gems.0 {
            // Feed each published name back with all three original values.
            let mut rows = card();
            rows[0].text = g.name.clone();
            rows[5].text = format!("需要等级:{}", g.level);
            for i in 0..3 {
                rows[i + 2].text = format!("{}:{}", HOSTS[i], g.effects[i]);
            }
            assert_eq!(identify(&plan.gems, &rows).unwrap().gem.id, g.id);
            if plan.gems.0.iter().any(|x| x.name == g.name && x.id != g.id) {
                rough += 1;
            }
        }
        assert_eq!(rough, 14);
        let ruby = plan.gems.0.iter().find(|e| e.id == 315740).unwrap();
        assert_eq!(ruby.slots, [("胸甲".into(), 2), ("裤子".into(), 2)]);
    }

    #[test]
    #[ignore = "requires D4_IMPORT_EXPORT and bundled onnxruntime.dll"]
    fn one_ocr_per_gem_and_no_highlights_for_a_different_grade() {
        let dir = std::env::var_os("D4_GEM_REPLAY")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("../../test/fixtures/gems"));
        let mut scanner = AffixScanner::new(Path::new("../../data"), true);
        let b = selection("25BM-5.json");
        scanner.set_build(&b, vec![]);
        scanner.select_sockets(&b, 4);
        let size = (2560, 1440);
        let update = |s: &mut AffixScanner, pixels: &[u8], pos: (i32, i32), fresh| {
            s.set_inventory_y(pos.1);
            s.update(
                pixels,
                size,
                &b.variants[4].gear_affixes,
                true,
                pos.0,
                fresh,
                None,
            )
        };
        for (name, pos, title, target) in [
            ("ruby", (1896, 1116), "红宝石 × 2", "赫拉迪姆红宝石"),
            (
                "amethyst",
                (1725, 1122),
                "无瑕的紫宝石 × 2",
                "赫拉迪姆紫宝石",
            ),
            ("topaz", (1801, 1122), "无瑕的黄宝石", "赫拉迪姆黄宝石"),
        ] {
            let mut img = image::open(dir.join(format!("season-gem-{name}-focus.png")))
                .unwrap()
                .into_rgba8();
            for p in img.pixels_mut() {
                p.0.swap(0, 2);
            }
            let pixels = img.as_raw();
            let Focus::Cell {
                x,
                y,
                gem: Some(crop),
            } = Focus::detect(pixels, size, pos.0, Some(pos.1))
            else {
                panic!("{name}")
            };
            for nx in [x - 74, x + 74] {
                assert!(locate(pixels, size, nx, y).is_none());
            }
            let start = Instant::now();
            let before = scanner.scans_started();
            update(&mut scanner, pixels, pos, true);
            assert!(scanner.views()[0].is_none());
            while scanner.views()[0].is_none() {
                assert!(
                    start.elapsed() < Duration::from_secs(3),
                    "{name} {:?}",
                    scanner.issue()
                );
                std::thread::sleep(Duration::from_millis(8));
                update(&mut scanner, pixels, pos, true);
            }
            let v = scanner.views()[0].unwrap();
            let hint = v.rune_summary.as_deref().unwrap();
            assert_eq!(v.title, title);
            assert_eq!(v.card, crop);
            assert!(hint.contains("品阶不同") && hint.contains(target), "{hint}");
            assert!(v.rows.is_empty() && v.stats.is_empty() && v.sockets.marks.is_empty());
            assert_eq!(
                scanner.card_status(),
                [CardStatus::NoMatch, CardStatus::Absent]
            );
            println!("{hint} {crop:?} {:?}", start.elapsed());
            for _ in 0..4 {
                update(&mut scanner, pixels, pos, true);
            }
            assert_eq!(scanner.scans_started(), before + 1);
            let stamp = &scanner.cards[0].cached.as_ref().unwrap().stamp;
            assert_eq!(stamp.regions.len(), 6);
            let mut covered = pixels.clone();
            for &(r, _) in &stamp.regions {
                for y in r.y..r.y + r.h {
                    let i = (y as usize * size.0 + r.x as usize) * 4;
                    covered[i..i + r.w as usize * 4].fill(0);
                }
                assert!(!stamp.matches(&covered, size, (0, 0)), "{name} {r:?}");
                covered.copy_from_slice(pixels);
            }
            update(&mut scanner, pixels, (pos.0 + 80, pos.1), false);
            assert!(scanner.views()[0].is_none());

            if name == "topaz" {
                // Isolate matching from the class gate: the public staff
                // plan is Druid, whereas the captured character is Barbarian.
                let druid = selection("25xz-1.json");
                scanner.set_build(&druid, vec![]);
                scanner.select_sockets(&druid, 0);
                let now = Instant::now();
                while scanner.views()[0].is_none() {
                    scanner.set_inventory_y(pos.1);
                    scanner.update(
                        pixels,
                        size,
                        &druid.variants[0].gear_affixes,
                        true,
                        pos.0,
                        true,
                        None,
                    );
                    assert!(now.elapsed() < Duration::from_secs(3));
                    std::thread::sleep(Duration::from_millis(8));
                }
                let view = scanner.views()[0].unwrap();
                assert_eq!(view.rows.len(), 2);
                assert_eq!(view.title, title);
                assert!(view.rows[0].y.abs_diff(745) <= 6 && view.rows[1].y.abs_diff(954) <= 6);
                assert!(view.rune_summary.as_ref().unwrap().contains("法杖 ×2"));
                assert_eq!(scanner.card_status()[0], CardStatus::MarkedOnly);
                scanner.select_sockets(&b, 4);
                assert!(scanner.views()[0].is_none());
            }
        }
    }
}
