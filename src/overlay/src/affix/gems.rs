//! Socket rows on a single equipment tooltip. The card shows an icon and
//! an effect, not the gem's name or grade. Never count this as an affix.
use super::{letters, matches_slot, translated, weapon_type, BuildData, Line, RectI, ScanJob};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Icon {
    Ruby,
    Skull,
}

// Only compare literals. The game uses × where the catalog uses x. Never
// strip ranges, change previews, percentages, decimal points or signs.
fn compact(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if matches!(c, '×' | 'X') { 'x' } else { c })
        .collect()
}

#[derive(Debug)]
pub(crate) struct GemTarget {
    slot: String,
    requested: Vec<(u32, String)>,
    catalog: HashMap<String, Option<(u32, Icon)>>,
}

impl BuildData {
    // Resolve once when the selection changes, never in the frame loop.
    pub(crate) fn gem_target(&self, variant: usize, target: usize) -> Option<GemTarget> {
        let sockets = self.gear_sockets(variant, target)?;
        if sockets.gems.is_empty() || sockets.unresolved != 0 {
            return None;
        }
        let requested = sockets
            .gems
            .iter()
            .map(|g| (g.gem.id, format!("{} {}", g.gem.name, compact(g.line))))
            .collect();
        let mut catalog = HashMap::new();
        for gem in self.gem_catalog() {
            let Some(line) = gem.line(sockets.host) else {
                continue;
            };
            let icon = if gem.key.starts_with("Item_Gem_Ruby_") {
                Icon::Ruby
            } else if gem.key.starts_with("Item_Gem_Skull_") {
                Icon::Skull
            } else {
                continue;
            };
            // Two rows with the same description cannot prove a grade.
            catalog
                .entry(compact(line))
                .and_modify(|entry| *entry = None)
                .or_insert(Some((gem.id, icon)));
        }
        Some(GemTarget {
            slot: self.variants[variant].gear_affixes[target].slot.clone(),
            requested,
            catalog,
        })
    }
}

#[derive(Default)]
pub(super) struct Observed {
    pub start: Option<i32>,
    kind: String,
    entries: Vec<(usize, Icon, String)>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct GemEvidence {
    // Indices in this card's OCR lines. Only exact effects earn a marker.
    pub rows: Vec<usize>,
    pub observed: Vec<usize>,
    pub details: Vec<String>,
}

fn describe(lines: &mut Vec<String>, prefix: &str, labels: &[&str]) {
    if let [a, b] = labels {
        if a == b {
            lines.push(format!("{prefix} · {a} ×2"));
            return;
        }
    }
    lines.extend(labels.iter().map(|label| format!("{prefix} · {label}")));
}

impl Observed {
    pub(super) fn compare(&self, target: &GemTarget) -> GemEvidence {
        let mut result = GemEvidence::default();
        let same_slot = if let Some((wanted, _)) = weapon_type(&target.slot) {
            weapon_type(&self.kind).is_some_and(|(actual, _)| actual == wanted)
        } else {
            matches_slot(&self.kind, &target.slot)
        };
        let mut matched = Vec::new();
        let mut different = Vec::new();
        let mut extra = Vec::new();
        let mut used = [false; 2];
        if same_slot {
            for (row, shape, text) in &self.entries {
                let Some(Some((id, icon))) = target.catalog.get(text) else {
                    continue;
                };
                if shape != icon {
                    continue;
                }
                result.observed.push(*row);
                // Duplicate gems need two independent rows. Array order does
                // not identify a physical socket in this tooltip.
                if let Some((i, _)) = target
                    .requested
                    .iter()
                    .enumerate()
                    .find(|(i, (wanted, _))| !used[*i] && id == wanted)
                {
                    matched.push(text.as_str());
                    result.rows.push(*row);
                    used[i] = true;
                } else if target.requested.iter().any(|(wanted, _)| id == wanted) {
                    extra.push(text.as_str());
                } else {
                    different.push(text.as_str());
                }
            }
        }
        result.details = target.labels();
        describe(&mut result.details, "宝石效果相符", &matched);
        describe(&mut result.details, "宝石效果不同", &different);
        describe(&mut result.details, "额外同效宝石", &extra);
        if result.observed.len() < target.requested.len() {
            result.details.push(
                if result.observed.is_empty() {
                    "卡内宝石待确认"
                } else {
                    "其余宝石待确认"
                }
                .into(),
            );
        }
        result
    }
}

// The first empty socket ends the affix body. Only claim the explicitly
// visible rows. In particular an unknown gem is not evidence of an empty hole.
pub(super) fn empty_rows(
    job: &ScanJob,
    lines: &[Line],
    header: RectI,
    end: i32,
    slot: &str,
) -> Vec<usize> {
    let mut rows = Vec::new();
    if job.height != 1440
        || job.crop.w <= 0
        || job.crop.h <= 0
        || job.pixels.len() != job.crop.w as usize * job.crop.h as usize * 4
        || !lines
            .iter()
            .any(|l| l.rect.y == end && l.text.trim() == "空插槽")
        || !lines.iter().any(|l| {
            l.rect.y == header.y
                && (l.rect.x - header.x).abs() <= 48
                && matches_slot(&letters(&l.text), slot)
        })
    {
        return rows;
    }
    let mut last = None;
    for (i, line) in lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.text.trim() == "空插槽")
    {
        let r = line.rect;
        if r.y < header.y + header.h
            || (last.is_none() && r.y != end)
            || !(27..=39).contains(&(r.x - header.x))
            || !(76..=94).contains(&r.w)
            || !(28..=40).contains(&r.h)
            || r.x + r.w > job.crop.x + job.crop.w
            || r.y < job.crop.y
            || r.y + r.h > job.crop.y + job.crop.h
        {
            return Vec::new();
        }
        let Some((x, y, None)) = socket(job, header.x, r) else {
            return Vec::new();
        };
        if rows.len() == 2
            || last.is_some_and(|(px, py): (i32, i32)| {
                (x - px).abs() > 2 || !(37..=45).contains(&(y - py))
            })
        {
            return Vec::new();
        }
        let pixel = |x: i32, y: i32| {
            let k = 4 * ((y - job.crop.y) * job.crop.w + x - job.crop.x) as usize;
            &job.pixels[k..k + 3]
        };
        // A filled or obscured centre fails even with an old OCR label.
        let dark = (y - 8..=y + 8)
            .all(|yy| (x - 8..=x + 8).all(|xx| pixel(xx, yy).iter().all(|&v| v < 28)));
        let label = (0..3).all(|n| {
            let mut grey = 0;
            for xx in r.x + n * r.w / 3..r.x + (n + 1) * r.w / 3 {
                for yy in r.y..r.y + r.h {
                    let p = pixel(xx, yy);
                    if (90..=168).contains(&p[1])
                        && p[0].abs_diff(p[1]) < 10
                        && p[2].abs_diff(p[1]) < 10
                    {
                        grey += 1;
                        if grey >= 32 {
                            return true;
                        }
                    }
                }
            }
            false
        });
        if !dark || !label {
            return Vec::new();
        }
        last = Some((x, y));
        rows.push(i);
    }
    rows
}

impl GemTarget {
    pub(super) fn labels(&self) -> Vec<String> {
        let mut lines = Vec::new();
        let wanted: Vec<_> = self
            .requested
            .iter()
            .map(|(_, label)| label.as_str())
            .collect();
        describe(&mut lines, "攻略宝石", &wanted);
        lines
    }
}

// Search the gutter relative to the *current* OCR row, not screen coordinates.
// The four metal tips distinguish the socket rim from a regular bullet, star,
// blue tempering glyph or stray red text. Only the two measured native icons
// have a positive test for their interior. Other interiors stay unverified.
fn socket(job: &ScanJob, left: i32, line: RectI) -> Option<(i32, i32, Option<Icon>)> {
    let crop = job.crop;
    let mid = line.y + line.h / 2;
    for y in mid + 4..=mid + 12 {
        for x in left + 8..=left + 20 {
            if x - 15 < crop.x
                || x + 15 > crop.x + crop.w
                || y - 16 < crop.y
                || y + 16 > crop.y + crop.h
                || !((0..=26).contains(&(line.x - x))
                    || (line.h >= 32 && (-26..0).contains(&(line.x - x))))
            {
                continue;
            }
            let rgb = |dx: i32, dy: i32| {
                let k = ((y + dy - crop.y) * crop.w + x + dx - crop.x) as usize * 4;
                let p = &job.pixels[k..];
                (p[2], p[1], p[0])
            };
            // Large gems cover the inner arcs. Both silver ends and both
            // copper edges with a dark outline must survive on the same ring.
            let silver = [(-3, -16), (2, -16), (-3, 15), (2, 15)]
                .into_iter()
                .all(|(dx, dy)| {
                    let (r, g, b) = rgb(dx, dy);
                    b >= if dy < 0 { 110 } else { 80 } && r.abs_diff(g) <= 12 && g.abs_diff(b) <= 12
                });
            if !silver
                || ![-15, 14].into_iter().all(|dx| {
                    let (r, g, b) = rgb(dx, 2);
                    r >= 115
                        && g >= 80
                        && b >= 58
                        && r.saturating_sub(g) >= 24
                        && g.saturating_sub(b) >= 12
                        && rgb(dx, 3).0 < 18
                })
            {
                continue;
            }
            let red = [-6, -3, 0, 3, 6]
                .into_iter()
                .filter(|&dx| {
                    let (r, g, b) = rgb(dx, 0);
                    r > 90 && r.saturating_sub(g.max(b)) > 45
                })
                .count();
            let bone = [-6, -3, 0, 3, 6]
                .into_iter()
                .filter(|&dx| {
                    let (r, g, b) = rgb(dx, -7);
                    b >= 90 && r.abs_diff(g) < 40 && g.abs_diff(b) < 40
                })
                .count()
                >= 4;
            let eyes = [-6, -3, 3, 6].into_iter().all(|dx| rgb(dx, 0).0 < 48);
            let icon = if red >= 4 {
                Some(Icon::Ruby)
            } else if bone && eyes && rgb(0, 0).1 >= 110 {
                Some(Icon::Skull)
            } else {
                None
            };
            return Some((x, y, icon));
        }
    }
    None
}

// Don't revive a stale OCR label under a pointer, a lost line or a red
// change preview. Probe the actual text, excluding the icon in the gutter.
fn visible(job: &ScanJob, r: RectI) -> bool {
    let r = translated(r, (-job.crop.x, -job.crop.y));
    let w = job.crop.w as usize;
    if r.x < 0
        || r.y < 0
        || r.x + r.w > job.crop.w
        || r.y + r.h > job.crop.h
        || [false, true]
            .into_iter()
            .any(|gain| crate::native_ocr::change_ink(&job.pixels, w, r, gain))
    {
        return false;
    }
    (0..6).all(|i| {
        let mut ink = 0;
        for x in (r.x + i * r.w / 6..r.x + (i + 1) * r.w / 6).step_by(2) {
            for y in (r.y + 2..r.y + r.h - 2).step_by(2) {
                let k = (y as usize * w + x as usize) * 4;
                let p = &job.pixels[k..];
                if p[0] >= 116 && p[1] >= 136 && p[2] >= 148 && p[2].abs_diff(p[0]) <= 65 {
                    ink += 1;
                    if ink >= 4 {
                        return true;
                    }
                }
            }
        }
        false
    })
}

pub(super) fn inspect(job: &ScanJob, lines: &[Line], header: RectI, end: Option<i32>) -> Observed {
    let mut found = Observed::default();
    if job.height != 1440
        || job.crop.w <= 0
        || job.crop.h <= 0
        || job.pixels.len() != job.crop.w as usize * job.crop.h as usize * 4
    {
        return found;
    }
    let mut previous = None;
    for (index, line) in lines.iter().enumerate() {
        let r = line.rect;
        // The detector sometimes includes the entire 32 px socket rim
        // in the value box. Keep the normal inset for shorter text-only
        // boxes. Both shapes still need the same metal tips and outline.
        let inset = r.x - header.x;
        let text_box = (8..=46).contains(&inset) && (19..=40).contains(&r.h);
        let with_rim = (-10..=15).contains(&inset) && (32..=46).contains(&r.h);
        if r.y < header.y + header.h
            || r.y + r.h > end.unwrap_or(job.crop.y + job.crop.h)
            || !(text_box || with_rim)
            || r.w < 60
            || line.number_x.is_none()
        {
            continue;
        }
        let Some((x, y, icon)) = socket(job, header.x, r) else {
            continue;
        };
        // Stop ordinary affix/aspect matching even if the grade is unreadable.
        // Require the footer and one text box per distinct icon to compare.
        found.start.get_or_insert(r.y);
        if previous.is_some_and(|(px, py): (i32, i32)| {
            (x - px).abs() > 2 || !(37..=45).contains(&(y - py))
        }) {
            found.entries.clear();
            break;
        }
        previous = Some((x, y));
        let Some(icon) = icon.filter(|_| end.is_some()) else {
            continue;
        };
        // A detector crop can include part or all of the gem in the
        // text box. Only after all four rim tips and the interior
        // agree, exclude that ring from text-color and ink checks. Keep
        // the original OCR string, right edge, row identity and cache stamp.
        let overlap = (x + 15 - r.x).max(0);
        let text = RectI {
            x: r.x + overlap,
            w: r.w - overlap,
            ..r
        };
        if text.w < 60 || !visible(job, text) {
            continue;
        }
        if found.entries.len() == 2 {
            found.entries.clear();
            break;
        }
        found.entries.push((index, icon, compact(&line.text)));
    }
    if !found.entries.is_empty() {
        if let Some(kind) = lines
            .iter()
            .find(|l| l.rect.y == header.y && (l.rect.x - header.x).abs() <= 48)
        {
            found.kind = letters(
                kind.text
                    .split(['(', '（', '[', '［', '【'])
                    .next()
                    .unwrap_or_default(),
            );
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::affix::{tests::empty_job, tooltip_end, CardLocator, OcrWorker};
    use std::path::{Path, PathBuf};

    fn image(file: &str) -> Vec<u8> {
        let mut img = image::open(Path::new("../../test/fixtures/equipment").join(file))
            .unwrap()
            .into_rgba8();
        assert_eq!(img.dimensions(), (2560, 1440));
        for px in img.pixels_mut() {
            px.0.swap(0, 2);
        }
        img.into_raw()
    }

    fn line(text: &str, x: i32, y: i32, w: i32, h: i32) -> Line {
        Line {
            text: text.into(),
            rect: RectI { x, y, w, h },
            number_x: text.chars().any(|c| c.is_ascii_digit()).then_some(x),
        }
    }

    #[test]
    #[ignore = "requires ORT and 25xA from D4_IMPORT_EXPORT"]
    fn empty_socket_cards() {
        use crate::affix::{finish_scan, AffixScanner};
        let root = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let sel: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(root.join("25xA-5.json")).unwrap()).unwrap();
        let build = sel.build.with_item_power();
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        scanner.set_build(&build, vec![]);
        scanner.select_sockets(&build, sel.variant);
        let mut worker = OcrWorker::start(Path::new("../../data/assets/ocr")).unwrap();
        for (file, cursor, count, stats, labels) in [
            ("we-leoric", 1990, 2, 3, &["巨型蓝宝石 +90点意力 ×2"][..]),
            (
                "we-amulet",
                2479,
                1,
                2,
                &["巨型黄宝石 +2,625点闪电抗性"][..],
            ),
            (
                "we-ring",
                2475,
                1,
                1,
                &[
                    "巨型红宝石 +2,625点火焰抗性",
                    "巨型头骨宝石 +2,625点物理抗性",
                ][..],
            ),
        ] {
            let img = image(&format!("../gems/{file}.png"));
            let mut job = empty_job(1440);
            let cards = CardLocator::default()
                .find::<false>(&img, (2560, 1440), cursor)
                .unwrap();
            let crop = cards.hovered;
            job.crop = crop;
            job.vocabulary = scanner.vocabulary.clone();
            job.targets = build.variants[sel.variant].gear_affixes.clone();
            for y in crop.y..crop.y + crop.h {
                let start = (y * 2560 + crop.x) as usize * 4;
                job.pixels
                    .extend_from_slice(&img[start..start + crop.w as usize * 4]);
            }
            let response = worker
                .read_crop(crop, 1440, &job.pixels, true)
                .unwrap()
                .unwrap();
            let out = finish_scan(&job, Some(response)).unwrap().unwrap();
            assert_eq!(out.views.len(), labels.len());
            assert!(out.stamp.matches(&img, (2560, 1440), (0, 0)));
            for (v, label) in out.views.iter().zip(labels) {
                let details = v.sockets.group("焦点");
                println!("{file} {} {details:?}", v.slot);
                assert_eq!(
                    details,
                    [
                        format!("焦点 · 攻略宝石 · {label}"),
                        format!("可见空插槽 ×{count}")
                    ]
                );
                assert!(v.sockets.marks.is_empty());
                assert_eq!(v.stats.len(), stats);
                assert_eq!(v.sockets.runes, [false; 2]);
            }
            if file == "we-leoric" {
                for (x1, x2, y1, y2, tone) in [
                    (1450, 1467, 757, 774, 210),
                    (1450, 1467, 797, 814, 210),
                    (1478, 1559, 784, 813, 0),
                ] {
                    let mut changed = img.clone();
                    for y in y1..y2 {
                        changed[(y * 2560 + x1) * 4..(y * 2560 + x2) * 4].fill(tone);
                    }
                    assert!(
                        !out.stamp.matches(&changed, (2560, 1440), (0, 0)),
                        "{x1} {y1}"
                    );
                }
                scanner.select_sockets(&build, 0);
                job.vocabulary = scanner.vocabulary.clone();
                job.targets = build.variants[0].gear_affixes.clone();
                let response = worker
                    .read_crop(crop, 1440, &job.pixels, true)
                    .unwrap()
                    .unwrap();
                let switched = finish_scan(&job, Some(response)).unwrap().unwrap();
                let hints = &switched.views[0].sockets;
                let details = hints.group("焦点");
                println!("changed {details:?}");
                assert!(details[0].starts_with("焦点 · 目标符文 "));
                assert_eq!(details[1], "可见空插槽 ×2");
                assert_eq!(hints.runes, [false; 2]);
                assert!(hints.marks.is_empty());
                scanner.select_sockets(&build, sel.variant);
            }
        }
    }

    #[test]
    fn empty_socket_needs_label_rim_and_dark_centre() {
        let mut job = empty_job(1440);
        job.crop = RectI {
            x: 0,
            y: 0,
            w: 2560,
            h: 1440,
        };
        job.pixels = image("../gems/we-leoric.png");
        let header = RectI {
            x: 1443,
            y: 232,
            w: 163,
            h: 63,
        };
        let mut lines = vec![
            line("暗金头盔", 1444, 232, 107, 29),
            line("空插槽", 1477, 739, 84, 34),
            line("空插槽", 1475, 781, 86, 33),
        ];
        let read = |j: &ScanJob, l: &[Line]| empty_rows(j, l, header, 739, "头盔");
        assert_eq!(read(&job, &lines), [1, 2]);
        assert!(empty_rows(&job, &lines, header, 739, "裤子").is_empty());
        assert!(empty_rows(&job, &lines, header, 706, "头盔").is_empty());
        lines.push(line("空插槽", 1475, 781, 86, 33));
        assert!(read(&job, &lines).is_empty());
        lines.pop();
        lines[1].text = "锁定插槽".into();
        assert!(read(&job, &lines).is_empty());
        lines[1].text = "空插槽".into();
        for (x1, x2, y1, y2, tone) in [
            (1450, 1467, 797, 814, 100),
            (1440, 1476, 745, 783, 0),
            (1480, 1560, 784, 813, 0),
        ] {
            for y in y1..y2 {
                job.pixels[(y * 2560 + x1) * 4..(y * 2560 + x2) * 4].fill(tone);
            }
            assert!(read(&job, &lines).is_empty());
            job.pixels = image("../gems/we-leoric.png");
        }
        job.height = 1152;
        assert!(read(&job, &lines).is_empty());
    }

    #[test]
    fn two_physical_rubies_are_not_one_row_twice() {
        let mut job = empty_job(1440);
        job.pixels = image("pants-rubies.png");
        job.crop = RectI {
            x: 0,
            y: 0,
            w: 2560,
            h: 1440,
        };
        // Frozen PP-OCRv6 boxes. +30 maps to Item_Gem_Ruby_04 in armor.
        // A deliberate matching target exercises both positions and a miss.
        let target = GemTarget {
            slot: "裤子".into(),
            requested: vec![(315736, "红宝石 +30点力量".into()); 2],
            catalog: HashMap::from([("+30点力量".into(), Some((315736, Icon::Ruby)))]),
        };
        let header = RectI {
            x: 1084,
            y: 474,
            w: 163,
            h: 63,
        };
        let mut lines = vec![
            line("传奇裤子", 1086, 474, 107, 29),
            line("+3怒气回复+[2-3]", 1118, 641, 231, 31),
            line("已刻印:主要资源高于50时,造成", 1119, 714, 398, 29),
            line("+30点力量", 1116, 837, 129, 32),
            line("+30点力量", 1117, 876, 128, 35),
            line("需要等级:63", 1408, 933, 134, 30),
        ];
        let end = tooltip_end(&lines, header, 1440);
        let seen = inspect(&job, &lines, header, end);
        assert_eq!(seen.start, Some(837));
        assert_eq!(seen.compare(&target).rows, [3, 4]);
        assert!(inspect(&job, &lines, header, None)
            .compare(&target)
            .observed
            .is_empty());
        assert!(inspect(&job, &lines, header, Some(815)).start.is_none());
        lines[0].text = "传奇胸甲".into();
        assert!(inspect(&job, &lines, header, end)
            .compare(&target)
            .rows
            .is_empty());
        lines[0].text = "传奇裤子".into();
        lines[3].text = "+30点力量[20-30]".into();
        assert_eq!(
            inspect(&job, &lines, header, end).compare(&target).observed,
            [4]
        );
        lines[3].text = "+30点力量".into();
        lines.insert(4, line("+30点力量", 1116, 837, 129, 32));
        assert!(inspect(&job, &lines, header, end)
            .compare(&target)
            .rows
            .is_empty());
        lines.remove(4);
        // One text line and then the second icon are obscured.
        for y in 837..869 {
            job.pixels[(y * 2560 + 1116) * 4..(y * 2560 + 1245) * 4].fill(0);
        }
        let partial = inspect(&job, &lines, header, end).compare(&target);
        assert_eq!(partial.rows, [4]);
        assert!(partial.details.iter().any(|d| d == "其余宝石待确认"));
        for y in 895..909 {
            job.pixels[(y * 2560 + 1093) * 4..(y * 2560 + 1107) * 4].fill(0);
        }
        assert!(inspect(&job, &lines, header, end)
            .compare(&target)
            .observed
            .is_empty());
    }

    #[test]
    fn a_single_ocr_box_can_enclose_the_whole_skull_and_its_value() {
        let mut job = empty_job(1440);
        job.pixels = image("eternal-flail.png");
        job.crop = RectI {
            x: 0,
            y: 0,
            w: 2560,
            h: 1440,
        };
        let header = RectI {
            x: 718,
            y: 176,
            w: 163,
            h: 65,
        };
        let lines = [
            line("先祖 神话暗金剑(劈砍)", 717, 176, 259, 31),
            line("x31%暴击伤害增倍[13-25]%", 746, 555, 354, 29),
            line("×20%物理伤害增倍", 710, 784, 271, 41),
        ];
        let read = |job: &ScanJob| inspect(job, &lines, header, Some(970));
        let full = read(&job);
        assert_eq!(full.start, Some(784));
        assert_eq!(full.entries, [(2, Icon::Skull, "x20%物理伤害增倍".into())]);
        assert!(inspect(&job, &lines, header, None).entries.is_empty());

        // A covered center still bounds the affix list but proves no effect.
        for y in 802..818 {
            job.pixels[(y * 2560 + 725) * 4..(y * 2560 + 739) * 4].fill(0);
        }
        let hidden = read(&job);
        assert_eq!(hidden.start, Some(784));
        assert!(hidden.entries.is_empty());
        for y in 794..826 {
            job.pixels[(y * 2560 + 717) * 4..(y * 2560 + 747) * 4].fill(0);
        }
        assert_eq!(read(&job).start, None);
    }

    #[test]
    fn skull_multiplier_excludes_the_adjacent_rolls_and_wrong_icon() {
        let mut job = empty_job(1440);
        job.pixels = image("set-damage.png");
        job.crop = RectI {
            x: 0,
            y: 0,
            w: 2560,
            h: 1440,
        };
        let header = RectI {
            x: 719,
            y: 179,
            w: 163,
            h: 63,
        };
        let lines = [
            line("稀有双手锤(钝击)", 719, 179, 198, 29),
            line("×18%全伤害增倍[12-20]%", 751, 453, 323, 29),
            line("x28%暴击伤害增倍[26-50]%", 751, 489, 349, 29),
            line("×18%物理伤害增倍", 750, 524, 229, 31),
            line("a", 720, 533, 24, 24),
            line("×18%物理伤害增倍", 745, 564, 231, 31),
            line("需要等级:70", 1039, 619, 134, 31),
        ];
        let end = tooltip_end(&lines, header, 1440);
        let seen = inspect(&job, &lines, header, end);
        assert_eq!(seen.start, Some(524));
        let mut target = GemTarget {
            slot: "双手锤".into(),
            requested: vec![(632887, "头骨宝石 x18%物理伤害增倍".into()); 2],
            catalog: HashMap::from([("x18%物理伤害增倍".into(), Some((632887, Icon::Skull)))]),
        };
        assert_eq!(seen.compare(&target).rows, [3, 5]);
        target.requested.truncate(1);
        let extra = seen.compare(&target);
        assert_eq!(extra.rows, [3]);
        assert_eq!(extra.observed, [3, 5]);
        assert!(extra.details[2].contains("额外同效宝石"));
        target.catalog.insert("x18%物理伤害增倍".into(), None);
        assert!(seen.compare(&target).observed.is_empty());
        target
            .catalog
            .insert("x18%物理伤害增倍".into(), Some((632887, Icon::Ruby)));
        assert!(seen.compare(&target).observed.is_empty());
        job.height = 1152;
        assert!(inspect(&job, &lines, header, end).start.is_none());
    }

    #[test]
    fn a_large_ruby_can_cover_the_inner_rim_without_hiding_the_outer_tips() {
        let mut job = empty_job(1440);
        job.pixels = image("eternal-pants.png");
        job.crop = RectI {
            x: 0,
            y: 0,
            w: 2560,
            h: 1440,
        };
        let lines = [
            line("先祖暗金裤子", 1444, 179, 158, 27),
            line("+141点力量+[100 -121]", 1471, 380, 288, 28),
            line("+2,524护甲值[1,250-2,000]", 1476, 558, 326, 29),
            line("+120点力量", 1477, 717, 140, 32),
            line("+90点力量", 1474, 756, 132, 35),
            line("需要等级:70", 1766, 914, 133, 28),
        ];
        let header = RectI {
            x: 1445,
            y: 179,
            w: 163,
            h: 62,
        };
        let end = tooltip_end(&lines, header, 1440);
        let seen = inspect(&job, &lines, header, end);
        assert_eq!(seen.start, Some(717));
        let plan = GemTarget {
            slot: "裤子".into(),
            requested: vec![(315740, "赫拉迪姆红宝石 +120点力量".into()); 2],
            catalog: HashMap::from([
                ("+120点力量".into(), Some((315740, Icon::Ruby))),
                ("+90点力量".into(), Some((315739, Icon::Ruby))),
            ]),
        };
        let evidence = seen.compare(&plan);
        assert_eq!(evidence.rows, [3]);
        assert_eq!(evidence.observed, [3, 4]);
        // The second detector box from the same 1440p item, with the
        // left rail four pixels farther right, includes the red gemstone.
        let mut shifted = lines;
        shifted[4] = line("+90点力量", 1463, 757, 143, 35);
        let header = RectI { x: 1446, ..header };
        assert!(!visible(&job, shifted[4].rect));
        let mixed = inspect(&job, &shifted, header, end).compare(&plan);
        assert_eq!(mixed, evidence);
        assert_eq!(mixed.details[2], "宝石效果不同 · +90点力量");
        // Never borrow a value from the first gem or discard a real
        // negative change in the remaining text area.
        shifted[4].text = "+90点力量[60-120]".into();
        assert_eq!(
            inspect(&job, &shifted, header, end).compare(&plan).observed,
            [3]
        );
        shifted[4].text = "+90点力量".into();
        let lines = shifted;
        // A covered socket cannot be replaced by an overlapping ordinary
        // strength row or the other gem on the card.
        for y in 724..757 {
            job.pixels[(y * 2560 + 1441) * 4..(y * 2560 + 1475) * 4].fill(0);
        }
        let covered = inspect(&job, &lines, header, end).compare(&plan);
        assert!(covered.rows.is_empty());
        assert_eq!(covered.observed, [4]);
        for y in 763..785 {
            let start = (y * 2560 + 1494) * 4;
            job.pixels[start..start + 4].copy_from_slice(&[20, 20, 220, 255]);
        }
        assert!(inspect(&job, &lines, header, end)
            .compare(&plan)
            .observed
            .is_empty());
    }

    #[test]
    #[ignore = "requires ORT, 25BM-5 D4_IMPORT_EXPORT and D4_RUBY_REPEAT WGC image"]
    fn shifted_card_crop_keeps_mixed_ruby_grades_separate() {
        use crate::affix::{finish_scan, AffixScanner};
        let root = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let sel: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(root.join("25BM-5.json")).unwrap()).unwrap();
        let build = sel.build.with_item_power();
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        scanner.set_build(&build, vec![]);
        scanner.select_sockets(&build, sel.variant);
        let mut worker = OcrWorker::start(Path::new("../../data/assets/ocr")).unwrap();
        let mut im = image::open(std::env::var_os("D4_RUBY_REPEAT").unwrap())
            .unwrap()
            .into_rgba8();
        assert_eq!(im.dimensions(), (2560, 1440));
        for pixel in im.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        // Same right edge. The second crop and detector input come from
        // the live scan trace, the first from the stable screenshot.
        let live = RectI {
            x: 1387,
            y: 0,
            w: 540,
            h: 1158,
        };
        let stable = CardLocator::default()
            .find::<false>(im.as_raw(), (2560, 1440), 1991)
            .unwrap()
            .hovered;
        for crop in [stable, live] {
            let mut job = empty_job(1440);
            job.crop = crop;
            job.vocabulary = scanner.vocabulary.clone();
            job.targets = build.variants[sel.variant].gear_affixes.clone();
            for y in crop.y..crop.y + crop.h {
                let start = (y * 2560 + crop.x) as usize * 4;
                job.pixels
                    .extend_from_slice(&im.as_raw()[start..start + crop.w as usize * 4]);
            }
            let response = worker
                .read_crop_with_trace(crop, 1440, &job.pixels, true, true)
                .unwrap()
                .unwrap();
            if crop == live {
                let timing = response.timing.as_ref().unwrap();
                assert_eq!(
                    timing["detector_crop"],
                    serde_json::json!([7, 0, 526, 1158])
                );
                assert_eq!(timing["detector_input"], serde_json::json!([480, 1024]));
                assert_eq!(timing["full_fallback"], false);
            }
            let result = finish_scan(&job, Some(response)).unwrap().unwrap();
            let view = &result.views[0];
            let details = view.sockets.group("焦点");
            println!("{crop:?} {:?} {details:?}", view.sockets.marks);
            assert_eq!(view.sockets.marks.len(), 1);
            assert!(view.sockets.marks[0].0.y.abs_diff(720) <= 5);
            assert_eq!(
                &details[1..],
                ["宝石效果相符 · +120点力量", "宝石效果不同 · +90点力量"]
            );
            assert_eq!(view.stats.len(), 4);
        }
    }

    #[test]
    #[ignore = "requires ORT, 25BM-5 D4_IMPORT_EXPORT and the 1440p WGC fixtures"]
    fn real_cards_compare_each_effect_without_counting_rolls_or_losses() {
        use crate::affix::{finish_scan, match_tooltip};
        let mut ocr = OcrWorker::start(Path::new("../../data/assets/ocr")).unwrap();
        let path = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let sel: crate::desktop_session::Selection =
            serde_json::from_slice(&std::fs::read(path.join("25BM-5.json")).unwrap()).unwrap();
        let b = sel.build.with_item_power();
        assert_eq!(sel.variant, 4);
        let variant = &b.variants[sel.variant];
        for (file, cursor, slot, want, current) in [
            ("pants-rubies.png", 2180, "3", "+120点力量", "+30点力量"),
            (
                "set-damage.png",
                1870,
                "5",
                "x28%物理伤害增倍",
                "x18%物理伤害增倍",
            ),
            ("eternal-pants.png", 1992, "3", "+120点力量", "+90点力量"),
            (
                "eternal-hammer.png",
                1992,
                "5",
                "x28%物理伤害增倍",
                "x20%物理伤害增倍",
            ),
        ] {
            let img = image(file);
            let cards = CardLocator::default()
                .find::<false>(&img, (2560, 1440), cursor)
                .unwrap();
            let single = file.starts_with("eternal-");
            assert_eq!(cards.equipped.is_none(), single);
            for (card, crop) in std::iter::once(cards.hovered)
                .chain(cards.equipped)
                .enumerate()
            {
                let mut job = empty_job(1440);
                job.card = card;
                job.crop = crop;
                job.targets = variant.gear_affixes.clone();
                job.core = vec!["物理伤害增倍".into(), "点力量".into()];
                for y in crop.y..crop.y + crop.h {
                    let start = (y * 2560 + crop.x) as usize * 4;
                    job.pixels
                        .extend_from_slice(&img[start..start + crop.w as usize * 4]);
                }
                let response = ocr
                    .read_crop(crop, 1440, &job.pixels, true)
                    .unwrap()
                    .unwrap();
                let lines: Vec<_> = response
                    .lines
                    .iter()
                    .map(|r| line(&r.text, r.x + crop.x, r.y + crop.y, r.w, r.h))
                    .collect();
                let view = match_tooltip(&lines, &job.targets, 1440).unwrap().unwrap();
                let target = b.gem_target(sel.variant, view.target_index).unwrap();
                assert_eq!(variant.gear_source(view.target_index).unwrap().0, slot);
                let seen = inspect(
                    &job,
                    &lines,
                    view.header,
                    tooltip_end(&lines, view.header, 1440),
                );
                let evidence = seen.compare(&target);
                println!("{file} side={card} {evidence:?}");
                assert!(evidence.details[0].contains(&format!("{want} ×2")));
                let result = finish_scan(&job, Some(response)).unwrap().unwrap();
                let resolved = &result.views[0];
                if single {
                    assert_eq!(evidence.observed.len(), 2);
                    assert_eq!(evidence.details[2], format!("宝石效果不同 · {current}"));
                    let rolls: Vec<_> = resolved
                        .stats
                        .iter()
                        .map(|(row, name, _)| (name.as_str(), resolved.rows[*row].y))
                        .collect();
                    if slot == "3" {
                        assert_eq!(evidence.rows, [evidence.observed[0]]);
                        assert_eq!(lines[evidence.rows[0]].text, "+120点力量");
                        assert_eq!(evidence.details[1], "宝石效果相符 · +120点力量");
                        assert_eq!(
                            rolls,
                            [
                                ("点力量", 377),
                                ("怒气回复", 412),
                                ("点全元素抗性", 449),
                                ("护甲值", 555)
                            ]
                        );
                    } else {
                        assert!(evidence.rows.is_empty());
                        assert_eq!(evidence.details[1], "宝石效果不同 · x24%物理伤害增倍");
                        let physical: Vec<_> = rolls
                            .iter()
                            .filter_map(|(name, y)| (*name == "物理伤害增倍").then_some(*y))
                            .collect();
                        // The exported hammer has physical damage on its gems only.
                        // A core preference must not promote the unrelated equipment roll.
                        assert!(!job.targets[resolved.target_index].labels.iter()
                            .any(|label| label == "物理伤害增倍"));
                        assert!(physical.is_empty());

                        // Configure that roll explicitly and verify only the real
                        // affix lights up, never either of the two socket effects.
                        job.targets[resolved.target_index].labels.push("物理伤害增倍".into());
                        let response = ocr.read_crop(crop, 1440, &job.pixels, true).unwrap().unwrap();
                        let result = finish_scan(&job, Some(response)).unwrap().unwrap();
                        let configured = &result.views[0];
                        let marked: Vec<_> = configured.stats.iter()
                            .filter(|(_, name, core)| *core && name == "物理伤害增倍")
                            .map(|(row, _, _)| configured.rows[*row].y).collect();
                        assert_eq!(marked, [731]);
                    }
                } else if card == 0 {
                    assert!(seen.start.is_none());
                    assert!(evidence.observed.is_empty());
                    assert!(resolved.stats.iter().any(|(_, name, _)| name == "点力量"));
                    assert!(lines.iter().any(|l| l.text == "插槽(2)"));
                } else {
                    assert_eq!(evidence.observed.len(), 2);
                    assert!(evidence.rows.is_empty());
                    assert_eq!(evidence.details[1], format!("宝石效果不同 · {current} ×2"));
                    let stats: Vec<_> = resolved
                        .stats
                        .iter()
                        .map(|(_, name, _)| name.as_str())
                        .collect();
                    if slot == "5" {
                        assert_eq!(stats, ["武器伤害", "点力量", "暴击伤害增倍"]);
                    } else {
                        assert_eq!(stats, ["怒气回复"]);
                    }
                }
            }
        }
    }
}
