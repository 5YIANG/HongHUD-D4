//! Inventory socketables use the equipment worker but are not equipment.
//! A white cell border identifies the hover. A title, type and offering
//! identify the loose item. Neither establishes ownership of its partner.
use super::{
    AffixIssue, AffixScanner, AffixView, BuildData, Line, RectI, ScanJob, ScanOutcome, ScanResult,
    TextStamp,
};
use crate::character_class::ClassFrame;
use std::sync::Arc;

mod gem_item;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Focus {
    #[default]
    Equipment,
    Empty,
    // Paper doll above the selected socketables tab. Keep the slot in
    // the identity so moving directly between worn pieces revokes it.
    Worn {
        x: i32,
        y: i32,
        half_w: i32,
        half_h: i32,
    },
    Cell {
        x: i32,
        y: i32,
        gem: Option<RectI>,
    },
}

// Geometry only invalidates a previous hover. Card identity still requires
// a fresh frame and the normal visual checks.
pub(super) fn bag_cells(
    (width, height): (usize, usize), x: i32, y: Option<i32>,
) -> impl Iterator<Item = (i32, i32)> {
    let scale = height as f32 / 1440.;
    let px = move |n: f32| (n * scale).round() as i32;
    let column = (0..11)
        .map(|i| width as i32 - px(98.0 + i as f32 * 73.5))
        .find(|cx| (*cx - x).abs() <= px(37.));
    (0..3).filter_map(move |i| {
        let row = px(1015.5 + 108.5 * i as f32);
        y.is_none_or(|v| (v - row).abs() <= px(55.)).then_some((column?, row))
    })
}

fn white_rail(frame: &[u8], (width, height): (usize, usize)) -> impl Fn(i32, i32, bool, f32) -> bool + '_ {
    let scale = height as f32 / 1440.;
    let px = move |n: f32| (n * scale).round() as i32;
    let bright = move |x: i32, y: i32| {
        if !(0..width as i32).contains(&x) || !(0..height as i32).contains(&y) {
            return false;
        }
        let i = (y as usize * width + x as usize) * 4;
        frame[i] >= 161 && frame[i + 1] >= 178 && frame[i + 2] >= 180
    };
    move |cx: i32, cy: i32, vertical: bool, offset: f32| {
        (-3..=3).any(|d| {
            let a = px(offset + d as f32);
            (-3..=3)
                .filter(|&k| {
                    let b = px(k as f32 * if vertical { 12. } else { 8. });
                    if vertical {
                        bright(cx + a, cy + b)
                    } else {
                        bright(cx + b, cy + a)
                    }
                })
                .count()
                >= 5
        })
    }
}

pub(super) fn highlighted(frame: &[u8], size: (usize, usize), (x, y): (i32, i32)) -> bool {
    let rail = white_rail(frame, size);
    [-53., 53.].into_iter().all(|d| rail(x, y, false, d))
        && [-36., 36.].into_iter().all(|d| rail(x, y, true, d))
}

impl Focus {
    pub(super) fn detect(
        frame: &[u8],
        (width, height): (usize, usize),
        x: i32,
        y: Option<i32>,
    ) -> Self {
        if !ClassFrame::new(frame, width, height).is_some_and(ClassFrame::socketables_visible) {
            return Self::Equipment;
        }
        let scale = height as f32 / 1440.;
        let px = |n: f32| (n * scale).round() as i32;
        let rail = white_rail(frame, (width, height));
        // The tab changes only the bag. Worn slots have different spacing
        // and larger rims. The top edge can be split by a socket ornament.
        // Require both white sides and the base, never just cursor position.
        if let Some(y) = y.filter(|&y| y < px(900.)) {
            if (width, height) == (2560, 1440) {
                let armor = (0..5).map(|i| (1993, 163 + i * 126, 42., 61.));
                let jewelry = (0..3).map(|i| (2478, 295 + i * 126, 42., 61.));
                let weapons = [
                    (1999, 806, 49., 70.),
                    (2197, 805, 41., 61.),
                    (2273, 805, 41., 61.),
                    (2471, 806, 49., 70.),
                ];
                for (cx, cy, half_w, half_h) in armor.chain(jewelry).chain(weapons) {
                    if (x - cx).abs() <= half_w as i32
                        && (y - cy).abs() <= half_h as i32
                        && rail(cx, cy, true, -half_w)
                        && rail(cx, cy, true, half_w)
                        && rail(cx, cy, false, half_h)
                    {
                        return Self::Worn {
                            x: cx,
                            y: cy,
                            half_w: half_w as i32,
                            half_h: half_h as i32,
                        };
                    }
                }
            }
            return Self::Empty;
        }
        // Same right-anchored 11-column grid as the equipment bag. Never
        // infer a rune from a drawn icon alone, including the selected tab.
        for (column, row) in bag_cells((width, height), x, y) {
            if highlighted(frame, (width, height), (column, row)) {
                return Self::Cell {
                    x: column,
                    y: row,
                    gem: gem_item::locate(frame, (width, height), column, row),
                };
            }
        }
        Self::Empty
    }

    pub(super) fn left_cell(self, cursor_x: i32, cursor_y: Option<i32>, height: usize) -> bool {
        if let Self::Worn {
            x,
            y,
            half_w,
            half_h,
        } = self
        {
            return (cursor_x - x).abs() > half_w
                || cursor_y.is_none_or(|v| (v - y).abs() > half_h);
        }
        let Self::Cell { x, y, .. } = self else {
            return false;
        };
        (cursor_x - x).abs() > (height as i32 * 37 / 1440)
            || cursor_y.is_some_and(|v| (v - y).abs() > height as i32 * 55 / 1440)
    }

    // The rails of a loose card can continue straight into the equipment
    // rows behind it. For magic items use the horizontal blue trim instead,
    // but only in a confirmed, hovered socketables cell. Both tips must be at
    // this cell's offset; a neighbouring card can cover most of the middle.
    pub(super) fn magic_card(self, frame: &[u8], (width, height): (usize, usize)) -> Option<RectI> {
        if let Self::Cell {
            gem: Some(card), ..
        } = self
        {
            return Some(card);
        }
        let Self::Cell { x, y, .. } = self else {
            return None;
        };
        let px = |n: i32| (height as i32 * n + 720) / 1440;
        let left = x - px(596);
        let right = x - px(44);
        if left < 0 || right > width as i32 || height < 480 || frame.len() < width * height * 4 {
            return None;
        }
        let pixel = |offset, row: i32| {
            let i = (row as usize * width + (x - px(offset)) as usize) * 4;
            [frame[i], frame[i + 1], frame[i + 2]]
        };
        let trim = |offset, row| {
            let [b, g, r] = pixel(offset, row);
            b >= 90
                && g >= 54
                && b.saturating_sub(r) >= 30
                && pixel(offset, row - px(3)).into_iter().all(|v| v < 44)
        };
        let top = (px(74)..y.min(height as i32) - px(90)).rev().find(|&row| {
            trim(557, row)
                && trim(79, row)
                && [500, 440, 380, 320, 260, 200, 140]
                    .into_iter()
                    .filter(|&d| trim(d, row))
                    .count()
                    >= 6
                && (20..61)
                    .step_by(4)
                    .filter(|&dy| {
                        (470..550).step_by(4).any(|dx| {
                            let [b, g, r] = pixel(dx, row + px(dy));
                            r > 170 && g > 123 && r.saturating_sub(b) > 56
                        })
                    })
                    .count()
                    >= 4
        })?;
        // Use only the verified header, role and offering area. The normal
        // worker still has to prove all three text lines before publication.
        let top = top - px(74);
        Some(RectI {
            x: left,
            y: top,
            w: right - left,
            h: px(340).min(height as i32 - top),
        })
    }

    pub(super) fn bounds(self, card: RectI, height: usize) -> Option<RectI> {
        let (Self::Cell { x, .. } | Self::Worn { x, .. }) = self else {
            return None;
        };
        let gap = x - card.x - card.w;
        // The tooltip sits immediately left of this cell. Reject a stale
        // neighbour's card and the opposite side of an equipment comparison.
        (gap >= height as i32 / 56 && gap <= height as i32 / 17).then_some(card)
    }

    pub(super) fn crop(self, card: RectI, height: usize) -> RectI {
        if !matches!(self, Self::Cell { gem: None, .. }) {
            return card;
        }
        // Title through the first offering line, excluding footer, shortcuts,
        // most description text and inventory. No second detector pass.
        RectI {
            w: card.w.min((height * 390 / 1440) as i32),
            h: card.h.min((height * 340 / 1440) as i32),
            ..card
        }
    }
}

#[derive(Debug)]
struct Entry {
    id: u32,
    name: String,
    role: &'static str,
    action: &'static str,
    value: u32,
    uses: Vec<String>,
}

#[derive(Debug)]
pub(super) struct Plan {
    catalog: Vec<Entry>,
    gems: gem_item::Catalog,
    incomplete: bool,
}

impl Plan {
    fn new(build: &BuildData, index: usize) -> Option<Self> {
        let variant = build.variants.get(index)?;
        let source = variant.source.as_ref()?;
        let gear = source.fields.get("gear")?.as_object()?;
        let mut catalog: Vec<_> = build
            .rune_catalog()
            .map(|r| {
                let (role, action) = if r.kind == "ConditionRune" {
                    ("仪祭符文", "获得")
                } else {
                    ("祈告符文", "需要")
                };
                Entry {
                    id: r.id,
                    name: r.name.clone(),
                    role,
                    action,
                    value: r.value,
                    uses: Vec::new(),
                }
            })
            .collect();
        let mut gems = gem_item::Catalog::new(build);
        let mut incomplete = false;
        for (slot, item) in gear {
            if item["sockets"].is_null() || item["sockets"].as_array().is_some_and(Vec::is_empty) {
                continue;
            }
            let Some(s) = build.sockets_for_slot(index, slot) else {
                incomplete = true;
                continue;
            };
            if s.unresolved != 0 {
                incomplete = true;
                continue;
            }
            let Some((_, target)) = variant
                .gear_affixes
                .iter()
                .enumerate()
                .find(|(i, _)| variant.gear_source(*i).is_some_and(|(key, _)| key == slot))
            else {
                incomplete = true;
                continue;
            };
            for gem in &s.gems {
                gems.add(gem.gem.id, s.host, &target.slot);
            }
            let Some(pair) = s.pair else {
                continue;
            };
            for (rune, mate) in [(pair.condition, pair.effect), (pair.effect, pair.condition)] {
                if let Some(entry) = catalog.iter_mut().find(|e| e.id == rune.id) {
                    entry
                        .uses
                        .push(format!("{} · 搭配{}", target.slot, mate.name));
                }
            }
        }
        (gems.has_targets() || catalog.iter().any(|r| !r.uses.is_empty())).then_some(Self {
            catalog,
            gems,
            incomplete,
        })
    }

    fn identify<'a, 'b>(
        &'a self,
        lines: &'b [Line],
        height: usize,
    ) -> Option<(&'a Entry, Option<u32>, [&'b Line; 3])> {
        let scaled = |n: i32| n * height as i32 / 1440;
        let mut roles = lines.iter().filter_map(|l| {
            let raw = compact(&l.text);
            let kind = raw
                .strip_prefix("魔法")
                .or_else(|| raw.strip_prefix("稀有"))
                .or_else(|| raw.strip_prefix("传奇"))
                .unwrap_or(&raw);
            match kind {
                "仪祭符文" => Some((l, "获得")),
                "祈告符文" => Some((l, "需要")),
                _ => None,
            }
        });
        let (role, action) = roles.next()?;
        if roles.next().is_some() {
            return None;
        }
        let header = |r: RectI| {
            (r.x - role.rect.x).abs() <= scaled(30)
                && (scaled(27)..=scaled(84)).contains(&(role.rect.y - r.y))
        };
        let mut headers = lines.iter().filter(|l| header(l.rect));
        let title = headers.next()?;
        if headers.next().is_some() {
            return None;
        }
        let raw = compact(&title.text);
        let (name, quantity) = stack(&raw)?;
        let mut evidence = lines.iter().filter_map(|l| {
            if !(scaled(45)..=scaled(142)).contains(&(l.rect.y - role.rect.y))
                || !(-scaled(12)..=scaled(86)).contains(&(l.rect.x - role.rect.x))
            {
                return None;
            }
            let text = compact(&l.text);
            let digits = text
                .strip_prefix(action)?
                .strip_prefix(':')?
                .strip_suffix("份供品")?;
            digits
                .bytes()
                .all(|d| d.is_ascii_digit())
                .then_some((l, digits.parse::<u32>().ok()?))
        });
        let (offer, value) = evidence.next()?;
        if evidence.next().is_some() {
            return None;
        }
        // Search non-targets as well. A target never wins an ambiguous read.
        let mut candidates = self
            .catalog
            .iter()
            .filter(|r| r.name == name && r.action == action && r.value == value);
        let rune = candidates.next()?;
        if candidates.next().is_some() {
            return None;
        }
        Some((rune, quantity, [title, role, offer]))
    }
}

fn stack(raw: &str) -> Option<(&str, Option<u32>)> {
    if let Some((name, n)) = raw.split_once('(') {
        let digits = n.strip_suffix(')')?;
        if !digits.bytes().all(|v| v.is_ascii_digit()) {
            return None;
        }
        Some((name, Some(digits.parse::<u32>().ok().filter(|v| *v > 0)?)))
    } else {
        Some((raw, None))
    }
}

fn compact(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '（' => '(',
            '）' => ')',
            '：' => ':',
            x => x,
        })
        .collect()
}

impl AffixScanner {
    pub(crate) fn set_rune_targets(&mut self, build: &BuildData, index: usize) {
        self.runes = Plan::new(build, index).map(Arc::new);
        self.focus = Focus::Equipment;
    }
    pub(crate) fn set_inventory_y(&mut self, y: i32) {
        self.inventory_y = Some(y);
    }
}

pub(super) fn finish(job: &ScanJob, lines: &[Line], plan: &Plan) -> ScanOutcome {
    let Some((rune, quantity, [title, role, offer])) = plan.identify(lines, job.height) else {
        return gem_item::finish(job, lines, plan);
    };
    let label = quantity.map_or_else(|| rune.name.clone(), |n| format!("{} × {n}", rune.name));
    let mut details = vec![
        format!("背包 · {label} · {}", rune.role),
        format!("{} {} 份供品", rune.action, rune.value),
    ];
    let mut rows = Vec::new();
    let summary = if let Some(target) = rune.uses.first() {
        // Same cyan recommendation brush, confined to the empty gutter.
        for line in [title, offer] {
            let w = (job.height as i32 / 360).max(2);
            rows.push(RectI {
                x: line.rect.x - 2 * w,
                w,
                ..line.rect
            });
        }
        details.extend(rune.uses.iter().map(|s| format!("方案 · {s}")));
        details.push("仅确认背包单枚 · 镶嵌状态未知".into());
        format!("背包 · {label}  |  方案 · {target}")
    } else if plan.incomplete {
        details.push("方案插孔资料不全".into());
        format!("背包 · {label}  |  方案插孔待确认")
    } else {
        details.push("本方案未指定该符文".into());
        format!("背包 · {label}  |  本方案未指定")
    };
    // Reuse the normal positional/content validation. Moving a stack or
    // replacing this card invalidates the result before it is drawn.
    let stamp = TextStamp::new(job, title.rect, lines, 0);
    publish(
        job,
        plan,
        [title, role],
        Caption {
            slot: rune.role,
            label,
            rows,
            summary,
            details,
        },
        stamp,
    )
}

struct Caption {
    slot: &'static str,
    label: String,
    rows: Vec<RectI>,
    details: Vec<String>,
    summary: String,
}

fn publish(
    job: &ScanJob,
    plan: &Plan,
    [title, role]: [&Line; 2],
    caption: Caption,
    stamp: TextStamp,
) -> ScanOutcome {
    let Caption {
        slot,
        label,
        rows,
        summary,
        details,
    } = caption;
    let view = AffixView {
        slot: slot.into(),
        title: label,
        rows,
        prism_rows: Vec::new(),
        rune_summary: Some(summary),
        talisman_summary: None,
        effect_details: details,
        stats: Vec::new(),
        rolls: Vec::new(),
        changes: Vec::new(),
        traits: Default::default(),
        sockets: Default::default(),
        weapon_type: None,
        power_line: None,
        power_target: None,
        missing: Vec::new(),
        unresolved: 0,
        total: 0,
        card: job.crop,
        target_index: usize::MAX,
        choices: Vec::new(),
        kind_rect: role.rect,
        title_rect: title.rect,
        legendary: false,
        complete: !plan.incomplete,
        has_affix_body: false,
        header: title.rect,
    };
    Ok(Some(ScanResult {
        stamp,
        views: vec![view],
        issue: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::super::CardStatus;
    use super::*;
    use std::{
        path::{Path, PathBuf},
        time::{Duration, Instant},
    };

    fn text(s: &str, x: i32, y: i32) -> Line {
        Line {
            text: s.into(),
            rect: RectI {
                x,
                y,
                w: 148,
                h: 32,
            },
            number_x: None,
        }
    }

    #[test]
    fn requires_title_type_and_offering_in_one_header() {
        let entry = || Entry {
            id: 1,
            name: "莫尼".into(),
            role: "仪祭符文",
            action: "获得",
            value: 100,
            uses: vec!["双手剑 · 搭配夸".into()],
        };
        let mut plan = Plan {
            catalog: vec![entry()],
            gems: Default::default(),
            incomplete: false,
        };
        let sample =
            |a: &str, b: &str, c: &str| vec![text(a, 55, 80), text(b, 60, 136), text(c, 96, 225)];
        let positive = sample("莫尼（2）", "魔法仪祭符文", "获得：100 份供品");
        assert_eq!(plan.identify(&positive, 1440).unwrap().1, Some(2));
        for bad in [
            sample("莫尼(0)", "魔法仪祭符文", "获得:100份供品"),
            sample("莫尼", "魔法祈告符文", "获得:100份供品"),
            sample("莫尼", "魔法仪祭符文", "需要:100份供品"),
            sample("莫尼", "魔法仪祭符文", "获得:200份供品"),
            sample("莫尼夸", "魔法仪祭符文", "获得:100份供品"),
            sample("莫尼", "符文小帽", "获得:100份供品"),
            sample("莫尼", "魔法仪祭符文", "获得:100份供号"),
        ] {
            assert!(plan.identify(&bad, 1440).is_none());
        }
        assert!(plan.identify(&positive[..2], 1440).is_none());
        let mut ambiguous = entry();
        ambiguous.id = 2;
        ambiguous.uses.clear();
        plan.catalog.push(ambiguous);
        assert!(plan.identify(&positive, 1440).is_none());
    }

    fn load(file: &str) -> image::RgbaImage {
        let root = PathBuf::from(std::env::var_os("D4_RUNE_REPLAY").unwrap());
        let mut im = image::open(root.join(file)).unwrap().into_rgba8();
        for p in im.pixels_mut() {
            p.0.swap(0, 2);
        }
        im
    }

    fn build(id: &str) -> BuildData {
        let root = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join(id)).unwrap()).unwrap();
        serde_json::from_value::<BuildData>(raw["build"].clone())
            .unwrap()
            .with_item_power()
    }

    fn equipped_frame(slot: &str) -> image::RgbaImage {
        let path = format!("../../test/fixtures/gems/equipped-socket-{slot}.png");
        let mut img = image::open(path).unwrap().into_rgba8();
        for p in img.pixels_mut() {
            p.0.swap(0, 2);
        }
        img
    }

    #[test]
    fn adjacent_weapon_rims_require_the_hovered_white_border() {
        for (name, x, other) in [("main", 2197, 2273), ("offhand", 2273, 2197)] {
            let image = equipped_frame(name);
            let detect = |x| Focus::detect(&image, (2560, 1440), x, Some(805));
            let focus = detect(x);
            assert!(matches!(focus, Focus::Worn { x: cx, .. } if x == cx));
            assert_eq!(detect(other), Focus::Empty);
            assert!(focus.left_cell(other, Some(805), 1440));
        }
    }

    #[test]
    fn selected_socketables_do_not_disable_the_worn_column() {
        for (name, cy) in [("helm", 163), ("pants", 541)] {
            let mut image = equipped_frame(name);
            let detect =
                |img: &image::RgbaImage, x, y| Focus::detect(img, (2560, 1440), x, Some(y));
            let focus = detect(&image, 1995, cy);
            assert_eq!(
                focus,
                Focus::Worn {
                    x: 1993,
                    y: cy,
                    half_w: 42,
                    half_h: 61
                },
                "{name}"
            );
            assert_eq!(detect(&image, 1995, cy + 126), Focus::Empty);
            assert_eq!(detect(&image, 2200, cy), Focus::Empty);
            assert_eq!(detect(&image, 1995, 1230), Focus::Empty);
            assert!(focus.left_cell(1873, Some(1012), 1440));
            assert!(focus.left_cell(1995, Some(cy + 126), 1440));
            let card = RectI {
                x: 1390,
                y: 80,
                w: 550,
                h: 1050,
            };
            assert_eq!(focus.bounds(card, 1440), Some(card));
            assert_eq!(focus.crop(card, 1440), card);
            assert!(focus.bounds(RectI { x: 1200, ..card }, 1440).is_none());
            for y in cy - 44..=cy + 44 {
                for x in 1944..1960 {
                    image.put_pixel(x, y as u32, image::Rgba([0; 4]));
                }
            }
            assert_eq!(detect(&image, 1995, cy), Focus::Empty);
        }
    }

    #[test]
    #[ignore = "requires D4_IMPORT_EXPORT and bundled onnxruntime.dll"]
    fn hovering_above_gems_reads_equipment_and_clears_on_exit() {
        let b = build("25BM-5.json");
        let mut scanner = AffixScanner::new(Path::new("../../data"), true);
        scanner.set_build(&b, vec![]);
        scanner.select_sockets(&b, 4);
        let size = (2560, 1440);
        for (name, x, y, power, rows, detail) in [
            ("helm", 1995, 166, 789, 5, "策尔 + 加尔 · 供品 300/25"),
            ("pants", 1988, 542, 762, 1, "宝石效果不同 · +30点力量 ×2"),
            ("sword-panel", 2472, 802, 850, 3, "莫尼 + 夸 · 供品 100/50"),
        ] {
            let img = equipped_frame(name);
            let update = |s: &mut AffixScanner, x, y, fresh| {
                s.set_inventory_y(y);
                s.update(
                    &img,
                    size,
                    &b.variants[4].gear_affixes,
                    true,
                    x,
                    fresh,
                    None,
                )
            };
            let before = scanner.scans_started();
            let start = Instant::now();
            while scanner.views()[0].is_none() {
                update(&mut scanner, x, y, true);
                assert!(
                    start.elapsed() < Duration::from_secs(3),
                    "{name} {:?} {:?} {:?}",
                    scanner.focus,
                    scanner.card_bounds(),
                    scanner.issue()
                );
                std::thread::sleep(Duration::from_millis(8));
            }
            let v = scanner.views()[0].unwrap();
            println!(
                "{name} {} {:?} {} {:?}",
                v.slot,
                v.rows,
                v.sockets.marks.len(),
                v.sockets.group("")
            );
            assert_eq!(v.power_line.map(|p| p.0), Some(power));
            assert!(v.rune_summary.is_none());
            assert_eq!(v.rows.len(), rows);
            assert!(v.sockets.group("").iter().any(|line| line.contains(detail)));
            match name {
                "helm" => assert_eq!(v.sockets.marks.len(), 6),
                "pants" => assert!(v.sockets.marks.is_empty()),
                "sword-panel" => {
                    assert_eq!(v.sockets.marks.len(), 6);
                    let lines = v.sockets.group("");
                    assert!(lines.iter().any(|line| line.contains("实读 移动速度提高10%，持续10秒，最多可提高50%")));
                    assert!(lines.iter().any(|line| line.contains("目录基础持续5秒 · 冷却1秒")));
                }
                _ => unreachable!(),
            }
            assert_eq!(scanner.scans_started(), before + 1);
            if name != "sword-panel" {
                update(&mut scanner, 1873, 1012, false);
                assert!(scanner.views()[0].is_none());
            }
            scanner.clear();
        }
    }

    #[test]
    #[ignore = "requires D4_RUNE_REPLAY, D4_IMPORT_EXPORT and bundled onnxruntime.dll"]
    fn loose_runes_reuse_one_worker_and_clear_across_cell_and_variant_changes() {
        let b = build("25BM-5.json");
        let mut scanner = AffixScanner::new(Path::new("../../data"), true);
        scanner.set_build(&b, vec![]);
        scanner.select_sockets(&b, 4);
        let idle = load("eternal-sockets.png");
        let moni = load("eternal-moni.png");
        let yax = load("eternal-yax.png");
        let tzic = load("eternal-tzic.png");
        for im in [&moni, &yax, &tzic, &idle] {
            let frame = crate::paragon::Frame {
                pixels: im.as_raw(),
                width: im.width() as _,
                height: im.height() as _,
            };
            let category = ClassFrame::new(frame.pixels, frame.width, frame.height).unwrap();
            assert_eq!(
                crate::scene::classify(&frame, category),
                crate::scene::Scene::Equipment
            );
        }
        let update = |s: &mut AffixScanner,
                      frame: &image::RgbaImage,
                      pos: (i32, i32),
                      i: usize,
                      fresh: bool| {
            s.set_inventory_y(pos.1);
            s.update(
                frame.as_raw(),
                (frame.width() as _, frame.height() as _),
                &b.variants[i].gear_affixes,
                true,
                pos.0,
                fresh,
                None,
            )
        };
        let one = |s: &mut AffixScanner, f: &image::RgbaImage, pos, i, name: &str, marked| {
            let now = Instant::now();
            let start = s.scans_started();
            update(s, f, pos, i, true);
            assert!(s.views()[0].is_none());
            assert!(matches!(s.focus, Focus::Cell { .. }), "{:?}", s.focus);
            loop {
                std::thread::sleep(Duration::from_millis(8));
                update(s, f, pos, i, true);
                if s.views()[0].is_some() {
                    break;
                }
                assert!(
                    now.elapsed() < Duration::from_millis(1200),
                    "{} {:?} {:?} {:?}",
                    name,
                    s.issue(),
                    s.focus,
                    s.card_bounds()
                );
            }
            let v = s.views()[0].unwrap();
            let hint = v.rune_summary.as_deref().unwrap();
            assert!(hint.contains(name), "{hint}");
            assert_eq!(v.rows.len(), if marked { 2 } else { 0 });
            if marked {
                assert!(hint.contains("双手剑") && hint.contains("搭配夸"));
                assert!(v.rows[0].x + v.rows[0].w < v.title_rect.x);
                assert!(v.rows[1].x + v.rows[1].w < 1582);
                assert!(v.rows[0].y.abs_diff(759) <= 8 && v.rows[1].y.abs_diff(903) <= 8);
            }
            assert_eq!(
                s.card_status()[0],
                if marked {
                    CardStatus::MarkedOnly
                } else {
                    CardStatus::NoMatch
                }
            );
            assert!(s.views()[1].is_none());
            println!(
                "{hint} {:.1}ms {:?}",
                now.elapsed().as_secs_f64() * 1000.,
                v.rows
            );
            for _ in 0..4 {
                update(s, f, pos, i, true);
            }
            assert_eq!(s.scans_started() - start, 1);
        };
        for _ in 0..4 {
            update(&mut scanner, &idle, (2095, 1015), 4, true);
        }
        assert_eq!(scanner.focus, Focus::Empty);
        assert_eq!(scanner.scans_started(), 0);
        one(&mut scanner, &moni, (2095, 1015), 4, "莫尼 × 2", true);
        update(&mut scanner, &moni, (2168, 1015), 4, false);
        assert!(scanner.views()[0].is_none());
        one(&mut scanner, &yax, (2168, 1015), 4, "雅克斯 × 3", false);
        one(&mut scanner, &tzic, (2168, 1124), 4, "兹克 × 4", false);
        update(&mut scanner, &idle, (2168, 1124), 4, true);
        assert!(scanner.views()[0].is_none());
        scanner.select_sockets(&b, 5);
        one(&mut scanner, &moni, (2095, 1015), 5, "莫尼 × 2", false);
        scanner.select_sockets(&b, 4);
        assert!(scanner.views()[0].is_none());
        one(&mut scanner, &moni, (2095, 1015), 4, "莫尼 × 2", true);
        update(&mut scanner, &idle, (2095, 1015), 4, true);
        assert!(scanner.views()[0].is_none());
    }

    #[test]
    #[ignore = "requires desktop 09 sessions in D4_IMPORT_EXPORT"]
    fn effects_are_resolved_only_for_the_selected_plan() {
        let b = build("25At-4.json");
        let plan = Plan::new(&b, 3).unwrap();
        let lines = [
            text("兹克(4)", 55, 80),
            text("魔法祈告符文", 60, 136),
            text("需要:200份供品", 96, 225),
        ];
        let (rune, count, _) = plan.identify(&lines, 1440).unwrap();
        assert_eq!(count, Some(4));
        assert_eq!(rune.uses, ["裤子 · 搭配莫尼"]);
        let b = build("25BM-5.json");
        let plan = Plan::new(&b, 4).unwrap();
        assert!(plan.identify(&lines, 1440).unwrap().0.uses.is_empty());
    }

    #[test]
    #[ignore = "requires D4_RUNE_REPLAY/eternal-moni-rails.png, D4_IMPORT_EXPORT and bundled onnxruntime.dll"]
    fn loose_rune_under_an_equipment_rail_tracks_both_live_positions() {
        let frame = load("eternal-moni-rails.png");
        let pixels = frame.as_raw();
        let size = (frame.width() as usize, frame.height() as usize);
        let b = build("25BM-5.json");
        let mut scanner = AffixScanner::new(Path::new("../../data"), true);
        scanner.set_build(&b, vec![]);
        scanner.select_sockets(&b, 4);
        let targets = &b.variants[4].gear_affixes;
        for (x, y) in [(2091, 1010), (2096, 1016)] {
            let focus = Focus::detect(pixels, size, x, Some(y));
            let card = focus.magic_card(pixels, size).unwrap();
            assert!(focus.bounds(card, size.1).is_some());
            assert_eq!((card.w, card.h), (552, 340));
            // Most of the stripe still lies under either adjacent column.
            for neighbor in [2021, 2168] {
                let other = Focus::Cell {
                    x: neighbor,
                    y,
                    gem: None,
                };
                assert!(other.magic_card(pixels, size).is_none());
            }
            assert!(Focus::Equipment.magic_card(pixels, size).is_none());
            assert!(Focus::Empty.magic_card(pixels, size).is_none());
            let start = scanner.scans_started();
            let now = Instant::now();
            scanner.set_inventory_y(y);
            scanner.update(pixels, size, targets, true, x, true, Some(now));
            let first = scanner.take_frame_timing().unwrap();
            assert_eq!(first.located, Some([card.x, card.y, card.w, card.h]));
            while scanner.views()[0].is_none() {
                assert!(
                    now.elapsed() < Duration::from_millis(1200),
                    "{:?}",
                    scanner.issue()
                );
                std::thread::sleep(Duration::from_millis(8));
                scanner.update(pixels, size, targets, true, x, true, None);
            }
            let view = scanner.views()[0].unwrap();
            assert_eq!((view.card.w, view.card.h), (390, 340));
            let summary = view.rune_summary.as_deref().unwrap();
            assert!(
                summary.contains("莫尼 × 2")
                    && summary.contains("双手剑")
                    && summary.contains("搭配夸")
            );
            assert_eq!(view.rows.len(), 2);
            assert!(view.rows[0].y.abs_diff(759) <= 8 && view.rows[1].y.abs_diff(903) <= 8);
            assert!(view.rows[0].x + view.rows[0].w < view.title_rect.x);
            assert!(view.rows[1].x + view.rows[1].w < 1582);
            println!(
                "({x},{y}) locate={:?} crop={:?} {summary} {:?}",
                first.located, view.card, view.rows
            );
            for _ in 0..4 {
                scanner.update(pixels, size, targets, true, x, true, None);
            }
            assert_eq!(scanner.scans_started() - start, 1);
            scanner.update(pixels, size, targets, true, 2168, false, None);
            assert!(scanner.views()[0].is_none());
        }
    }
}
