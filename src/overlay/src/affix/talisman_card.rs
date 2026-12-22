//! The wheel gate and the existing equipment worker supply one card at
//! a time. Read its own evidence first, independent of any target list.
use super::{
    content_stamp, read_item_power, translated, AffixIssue, AffixView, Line, RectI, ScanJob,
    ScanOutcome, ScanResult, TextStamp,
};
use crate::talisman::Plan;

fn compact(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '（' => '(',
            '）' => ')',
            '／' => '/',
            c => c,
        })
        .collect()
}

fn one<T>(mut iter: impl Iterator<Item = T>) -> Option<T> {
    let value = iter.next()?;
    iter.next().is_none().then_some(value)
}

fn digit(s: &str) -> Option<u8> {
    match s.as_bytes() {
        [d @ b'0'..=b'6'] => Some(*d - b'0'),
        _ => None,
    }
}

fn set_count(text: &str) -> Option<(&str, u8, u8)> {
    let (name, rest) = text.strip_suffix(')')?.split_once('(')?;
    let (n, total) = rest.split_once('/')?;
    let (n, total) = (digit(n)?, digit(total)?);
    (total >= 2 && n <= total && !name.is_empty() && name.chars().all(char::is_alphabetic))
        .then_some((name, n, total))
}

// zhCN catalog set members use <set>之<two characters>. The glyph after
// the title can OCR as one extra character. Remove it only if an independent
// member row repeats the same name under this exact set heading.
fn member(text: &str, group: &str) -> Option<String> {
    let suffix = text.strip_prefix(group)?.strip_prefix('之')?;
    let mut chars = suffix.chars();
    let (a, b) = (chars.next()?, chars.next()?);
    ([a, b].iter().all(|c| ('\u{4e00}'..='\u{9fff}').contains(c)) && chars.count() <= 1)
        .then(|| format!("{group}之{a}{b}"))
}

fn plain_charm(role: &str) -> bool {
    matches!(role, "魔法神符" | "稀有神符")
}

fn charm_quality(role: &str) -> Option<&'static str> {
    match role {
        "套装神符" | "先祖套装神符" => Some("Set"),
        "暗金神符" => Some("Unique"),
        _ => None,
    }
}

struct Reading {
    name: String,
    role: String,
    power: u32,
    equipped: bool,
    detail: String,
    title_rect: RectI,
    role_rect: RectI,
    evidence: Vec<RectI>,
}

fn read(lines: &[Line]) -> Option<Reading> {
    let power_line = one(lines.iter().filter(|l| l.text.contains("物品强度")))?;
    let power = read_item_power(&power_line.text)?;
    // Locate the role by its relationship to power. A seal's title
    // may have the very same suffix one line above the role.
    let (role, kind) = one(lines.iter().filter_map(|l| {
        if !(22..=48).contains(&(power_line.rect.y - l.rect.y))
            || (power_line.rect.x - l.rect.x).abs() > 18
        {
            return None;
        }
        let text = compact(&l.text);
        (charm_quality(&text).is_some() || plain_charm(&text) || text.ends_with("赫拉迪姆封印"))
            .then_some((text, l.rect))
    }))?;
    let near = |r: RectI| (r.x - kind.x).abs() <= 18;
    let mut titles: Vec<_> = lines
        .iter()
        .filter(|l| near(l.rect) && (32..=109).contains(&(kind.y - l.rect.y)))
        .collect();
    titles.sort_by_key(|l| l.rect.y);
    let title_rect = titles.first()?.rect;
    // A set member's trailing glyph or star may wrap onto a line that
    // OCR correctly omits. The name must still occur in this card's full
    // member list, in addition to its independent heading and count.
    let set = charm_quality(&role) == Some("Set");
    let gap = kind.y - titles.last()?.rect.y;
    let wrapped_icon = set && titles.len() == 1 && (76..=100).contains(&gap);
    if titles.len() > 2
        || (!wrapped_icon && !(36..=66).contains(&gap))
        || (titles.len() == 2 && !(29..=52).contains(&(titles[1].rect.y - title_rect.y)))
    {
        return None;
    }
    let mut name = titles.iter().map(|l| compact(&l.text)).collect::<String>();
    let mut evidence: Vec<_> = titles.iter().map(|l| l.rect).collect();
    evidence.extend([kind, power_line.rect]);
    let mut equipped = false;
    for line in lines
        .iter()
        .filter(|l| l.text.contains('装') && compact(&l.text) == "已装备")
    {
        if equipped
            || !(48..=94).contains(&(title_rect.y - line.rect.y))
            || !(195..=253).contains(&(line.rect.x + line.rect.w / 2 - kind.x))
        {
            return None;
        }
        equipped = true;
        evidence.push(line.rect);
    }

    let detail = if set {
        let count = one(lines.iter().filter(|l| {
            near(l.rect) && l.rect.y > power_line.rect.y && set_count(&compact(&l.text)).is_some()
        }))?;
        let count_text = compact(&count.text);
        let (group, n, total) = set_count(&count_text)?;
        let heading = one(lines.iter().filter(|l| {
            near(l.rect)
                && l.rect.y > power_line.rect.y
                && l.rect.y < count.rect.y
                && compact(&l.text) == group
        }))?;
        let expected = member(&name, group)?;
        let mut members = Vec::new();
        let mut previous = heading.rect.y;
        // The list arrow can form its own short OCR box beside a name.
        // A complete member needs at least four full-width characters.
        for line in lines.iter().filter(|l| {
            l.rect.y > heading.rect.y
                && l.rect.y < count.rect.y
                && (25..=100).contains(&(l.rect.x - kind.x))
                && l.rect.w >= 2 * l.rect.h
        }) {
            let raw = compact(&line.text);
            let raw = if raw.starts_with(group) {
                &raw
            } else {
                // The list arrow can be merged with its bullet (一·).
                raw.strip_prefix("一·")
                    .or_else(|| raw.strip_prefix(['一', '-', '·', '—']))?
            };
            let item = member(raw, group)?;
            if members.contains(&item) || !(21..=55).contains(&(line.rect.y - previous)) {
                return None;
            }
            previous = line.rect.y;
            members.push(item);
            evidence.push(line.rect);
        }
        if members.len() != total as usize
            || !members.contains(&expected)
            || !(21..=55).contains(&(count.rect.y - previous))
        {
            return None;
        }
        name = expected;
        evidence.extend([heading.rect, count.rect]);
        format!("套装 {n}/{total}")
    } else if charm_quality(&role) == Some("Unique") {
        // No member list to corroborate an incomplete or decorated name.
        if name.chars().count() < 2 || !name.chars().all(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
            || name.ends_with("神符") || name.ends_with("封印")
        {
            return None;
        }
        role.clone()
    } else if plain_charm(&role) {
        // No independent member listing. Keep the literal title, quality
        // and item power only. A quality line alone is not a title.
        let prefix = name.strip_suffix("神符")?;
        if prefix.chars().count() < 2
            || !prefix.chars().all(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
            || plain_charm(&name)
            || charm_quality(&name).is_some()
        {
            return None;
        }
        role.clone()
    } else {
        // The seal title has rolled prefixes. Its complete type line,
        // not those prefixes, is the only comparable catalog field.
        if !name.ends_with("赫拉迪姆封印") || !name.chars().all(char::is_alphabetic) {
            return None;
        }
        let unlock = one(lines.iter().filter(|l| {
            (15..=56).contains(&(l.rect.x - kind.x))
                && (40..=85).contains(&(l.rect.y - power_line.rect.y))
                && compact(&l.text).starts_with("解锁")
        }))?;
        let text = compact(&unlock.text);
        let n = digit(text.strip_prefix("解锁")?.strip_suffix("个神符槽位")?).filter(|&n| n > 0)?;
        evidence.push(unlock.rect);
        format!("解锁 {n} 槽")
    };
    Some(Reading {
        name,
        role,
        power,
        equipped,
        detail,
        title_rect,
        role_rect: kind,
        evidence,
    })
}

// Keep the compact evidence bands (including the centered equipped banner
// and count below the red loss list). A normal gear stamp skips both.
fn stamp(job: &ScanJob, reading: &Reading) -> Option<TextStamp> {
    let c = job.crop;
    if c.w <= 0 || c.h <= 0 || job.pixels.len() != c.w as usize * c.h as usize * 4 {
        return None;
    }
    let mut regions = Vec::with_capacity(reading.evidence.len());
    for &rect in &reading.evidence {
        let local = translated(rect, (-c.x, -c.y));
        if local.x < 0 || local.y < 0 || local.x + local.w > c.w || local.y + local.h > c.h {
            return None;
        }
        let stamp = content_stamp(&job.pixels, c.w as usize, c.h as usize, local, job.height);
        if stamp.0.is_empty() {
            return None;
        }
        regions.push((rect, stamp));
    }
    Some(TextStamp { source: c, regions })
}

pub(super) fn finish(job: &ScanJob, lines: &[Line], plan: &Plan) -> ScanOutcome {
    if job.height != 1440 {
        return Err(AffixIssue::ReadFailed);
    }
    let r = read(lines).ok_or(AffixIssue::ReadFailed)?;
    let stamp = stamp(job, &r).ok_or(AffixIssue::Incomplete)?;
    let identity = if r.equipped { "已装" } else { "卡面" };
    let mut summary = format!("{identity} · {} · {} · {}", r.name, r.power, r.detail);
    let mut rows = Vec::new();
    if charm_quality(&r.role).is_some_and(|quality| {
        plan.charms.iter().any(|(name, q)| name == &r.name && q.as_deref() == Some(quality))
    }) {
        rows.push(RectI {
            x: r.title_rect.x - 8,
            w: 4,
            ..r.title_rect
        });
        summary.push_str(" · 攻略同名");
    } else if r.role.ends_with("赫拉迪姆封印") && plan.seal.as_ref() == Some(&r.role) {
        rows.push(RectI {
            x: r.role_rect.x - 8,
            w: 4,
            ..r.role_rect
        });
        summary.push_str(" · 攻略同类");
    } else if plan.partial && !plain_charm(&r.role) {
        summary.push_str(" · 目标待核");
    }
    let view = AffixView {
        slot: r.role,
        title: r.name,
        rows,
        prism_rows: Vec::new(),
        effect_details: vec![summary.clone()],
        talisman_summary: Some(summary),
        stats: vec![],
        rolls: vec![],
        changes: vec![],
        traits: Default::default(),
        rune_summary: None,
        sockets: Default::default(),
        weapon_type: None,
        power_line: None,
        power_target: None,
        missing: vec![],
        unresolved: 0,
        total: 0,
        card: job.crop,
        target_index: usize::MAX,
        choices: vec![],
        kind_rect: r.role_rect,
        title_rect: r.title_rect,
        legendary: false,
        complete: !plan.partial,
        has_affix_body: false,
        header: r.title_rect,
    };
    Ok(Some(ScanResult {
        stamp,
        views: vec![view],
        issue: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::super::{scan_lines, tests::empty_job, CardLocator, OcrWorker};
    use super::*;
    use std::path::{Path, PathBuf};

    fn lines(input: &[(i32, i32, &str)]) -> Vec<Line> {
        input
            .iter()
            .map(|&(x, y, s)| Line {
                text: s.into(),
                rect: RectI {
                    x,
                    y,
                    w: 100,
                    h: 30,
                },
                number_x: None,
            })
            .collect()
    }
    fn members() -> Vec<Line> {
        lines(&[
            (220, 30, "已装备"),
            (50, 100, "甲乙之丙丁亨"),
            (50, 150, "套装神符"),
            (50, 185, "734 物品强度"),
            (50, 254, "装备时损失属性："),
            (50, 284, "甲乙"),
            (100, 323, "一甲乙之丙丁"),
            (100, 357, "甲乙之戊己8"),
            (50, 391, "甲乙（1/2）"),
        ])
    }
    #[test]
    fn ancestral_set_still_needs_all_members_and_a_corroborated_title() {
        let mut card = members();
        card[2].text = "先祖套装神符".into();
        card[6].text = "一·甲乙之丙丁".into();
        let r = read(&card).unwrap();
        assert_eq!(r.name, "甲乙之丙丁");
        assert_eq!(r.role, "先祖套装神符");
        card[0].rect.y -= 28;
        card[1].rect.y -= 37;
        assert_eq!(read(&card).unwrap().name, r.name);
        for (i, bad) in [
            (1, "甲乙之甲乙"),
            (2, "先祖稀有神符"),
            (6, "一·甲乙之戊己"),
            (6, "一··甲乙之丙丁"),
            (8, "甲乙(3/2)"),
        ] {
            let saved = std::mem::replace(&mut card[i].text, bad.into());
            assert!(read(&card).is_none(), "{bad}");
            card[i].text = saved;
        }
    }

    #[test]
    fn wrapped_set_title_requires_its_last_character_on_the_same_card() {
        let mut card = members();
        card[0].rect.y = 0;
        card[1].rect.y = 63;
        card[1].text = "甲乙之丙".into();
        card.insert(2, lines(&[(50, 103, "丁8")]).remove(0));
        assert_eq!(read(&card).unwrap().name, "甲乙之丙丁");
        card[2].rect.x += 535;
        assert!(read(&card).is_none());
        card[2].rect.x -= 535;
        card[2].text = "戊8".into();
        assert!(read(&card).is_none());
    }

    #[test]
    fn unique_charm_needs_a_title_and_a_distinct_quality_line() {
        let mut card = lines(&[
            (50, 100, "甲乙神像"),
            (50, 150, "暗金神符"),
            (50, 185, "850物品强度"),
        ]);
        let r = read(&card).unwrap();
        assert_eq!(r.name, "甲乙神像");
        assert_eq!(r.detail, "暗金神符");
        for name in ["暗金神符", "神符", "套装神符", "甲乙神像8", "甲"] {
            card[0].text = name.into();
            assert!(read(&card).is_none(), "{name}");
        }
        card[0].text = "甲乙神像".into();
        card[1].rect.x += 500;
        assert!(read(&card).is_none());
    }

    #[test]
    fn corroborate_the_membership_without_guessing_from_the_list() {
        let card = members();
        let r = read(&card).unwrap();
        assert_eq!(r.name, "甲乙之丙丁");
        assert_eq!(r.detail, "套装 1/2");
        assert!(r.equipped);
        let mut arrow = members();
        arrow.insert(
            7,
            Line {
                text: "一·".into(),
                rect: RectI {
                    x: 83,
                    y: 326,
                    w: 28,
                    h: 21,
                },
                number_x: None,
            },
        );
        assert_eq!(read(&arrow).unwrap().name, r.name);
        arrow.remove(6);
        assert!(read(&arrow).is_none());
        for i in [1, 2, 3, 5, 6, 7, 8] {
            let mut card = members();
            card.remove(i);
            assert!(read(&card).is_none(), "deleted {i}");
        }
        for (i, bad) in [
            (1, "甲乙之丁丙"),
            (1, "甲乙之丙丁多字"),
            (1, "甲乙之丙"),
            (2, "稀有头盔"),
            (3, "7340 - 750物品强度"),
            (6, "一甲乙之戊己"),
            (8, "甲乙(3/2)"),
            (8, "丙丁(0/2)"),
            (8, "甲乙(0/3)"),
            (8, "甲乙(0/2)损失"),
        ] {
            let mut card = members();
            card[i].text = bad.into();
            assert!(read(&card).is_none(), "{bad}");
        }
        let mut card = members();
        card[0].text = "卸除装备".into();
        assert!(!read(&card).unwrap().equipped);
        card[0].text = "已装备".into();
        card[0].rect.y = 420;
        assert!(read(&card).is_none());
    }
    #[test]
    fn plain_charm_needs_its_own_title_quality_and_power() {
        let input = [
            (1180, 685, "和谐神符"),
            (1186, 734, "魔法神符"),
            (1184, 768, "850物品强度"),
        ];
        let card = lines(&input);
        let r = read(&card).unwrap();
        assert_eq!((r.name.as_str(), r.power, r.detail.as_str()), ("和谐神符", 850, "魔法神符"));
        for (i, text) in [
            (0, "和谐"),
            (0, "和谐神符8"),
            (0, "魔法神符"),
            (1, "稀有头盔"),
            (1, "套装神符"),
            (1, "普通神符"),
            (2, "850-900物品强度"),
        ] {
            let mut bad = lines(&input);
            bad[i].text = text.into();
            assert!(read(&bad).is_none(), "{text}");
        }
        let mut split = card;
        split[0].rect.x -= 510;
        assert!(read(&split).is_none());
    }

    #[test]
    fn seal_header_and_unlock_must_be_on_the_same_card() {
        let mut card = lines(&[
            (50, 60, "耐力之抗性赫拉迪"),
            (50, 100, "姆封印"),
            (50, 150, "稀有赫拉迪姆封印"),
            (50, 185, "476 物品强度"),
            (80, 245, "解锁 4 个神符槽位"),
            (50, 380, "装备时损失属性"),
            (80, 440, "解锁 5 个神符槽位"),
        ]);
        let r = read(&card).unwrap();
        assert_eq!(r.name, "耐力之抗性赫拉迪姆封印");
        assert_eq!(r.detail, "解锁 4 槽");
        card[2].text = "传奇赫拉迪姆封印".into();
        card[4].text = "解锁5个神符槽位".into();
        let alt = read(&card).unwrap();
        assert_eq!(alt.role, "传奇赫拉迪姆封印");
        assert_eq!(alt.detail, "解锁 5 槽");
        card[4].rect.x += 500;
        assert!(read(&card).is_none());
        card[4].rect.x -= 500;
        card[4].text = "解锁14个神符槽位".into();
        assert!(read(&card).is_none());
    }

    #[test]
    #[ignore = "requires packaged ORT and 55 D4_IMPORT_EXPORT selections with charm catalogs"]
    fn native_talisman_cards() {
        let root = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let mut plans = Vec::new();
        let mut count = 0;
        for entry in std::fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|s| s != "json") {
                continue;
            }
            count += 1;
            let s: crate::desktop_session::Selection =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            if let Some(plan) = Plan::new(&s.build, s.variant) {
                plans.push((path.file_stem().unwrap().to_str().unwrap().to_owned(), plan));
            }
        }
        assert_eq!((count, plans.len()), (55, 48));
        let mut ocr = OcrWorker::start(Path::new("../../data/assets/ocr")).unwrap();
        let mut locator = CardLocator::default();
        let seal = "已装 · 灭绝之抗性赫拉迪姆封印 · 548 · 解锁 4 槽";
        let charm = "已装 · 屠戮之弗巴 · 395 · 套装 3/3";
        let control = "卡面 · 掌控之斐尔 · 441 · 套装 0/2";
        for (suffix, x, expected) in [
            ("-seal-clean", 2088, [seal, ""]),
            ("-top", 2088, ["已装 · 屠戮之斐尔 · 734 · 套装 3/3", ""]),
            ("-compare", 2316, [control, charm]),
            (
                "-seals",
                2387,
                ["卡面 · 专精之娴熟赫拉迪姆封印 · 423 · 解锁 4 槽", seal],
            ),
            ("-bag", 2316, [control, ""]),
            ("-wide", 2095, ["卡面 · 生存之秘络 · 654 · 套装 0/3", charm]),
            ("-blue", 1728, ["卡面 · 和谐神符 · 850 · 魔法神符", charm]),
            ("-yellow", 2020, ["卡面 · 绝缘之搏斗神符 · 850 · 稀有神符", charm]),
            ("-bronze", 2266, ["已装 · 黑暗契约之斐尔 · 372 · 套装 1/2", ""]),
            ("-ancestral", 2083, ["已装 · 狂战士炼狱之凌塔 · 900 · 套装 5/5", ""]),
            ("-ancestral-star", 2264, ["已装 · 狂战士炼狱之贝鲁 · 900 · 套装 5/5", ""]),
            ("-unique", 2084, ["已装 · 血狂神像 · 850 · 暗金神符", ""]),
            ("-lock", 2266, ["", ""]),
            ("", 2088, ["", ""]),
        ] {
            let mut image = image::open(format!(
                "../../test/fixtures/talisman/season-talisman{suffix}.png"
            ))
            .unwrap()
            .into_rgba8();
            for px in image.pixels_mut() {
                px.0.swap(0, 2);
            }
            let size = (2560, 1440);
            if suffix == "-blue" {
                let wrong = locator.find_talisman(image.as_raw(), size, 1050).unwrap();
                assert!(wrong.equipped.is_none());
            }
            let cards = locator.find_talisman(image.as_raw(), size, x);
            assert_eq!(cards.is_some(), !expected[0].is_empty(), "{suffix}");
            let Some(cards) = cards else { continue };
            assert_eq!(cards.equipped.is_some(), !expected[1].is_empty());
            // The live rails can shift a few pixels with the background.
            // Re-run the actual dispatch boxes as well as the located pair.
            let live = match suffix {
                "-compare" => Some([(1687, 168, 570, 1058), (1181, 168, 544, 1204)]),
                "-wide" => Some([(1500, 0, 543, 1402), (952, 0, 559, 1155)]),
                "-yellow" => Some([(1391, 221, 574, 1181), (877, 288, 548, 1152)]),
                "-seals" => Some([(1762, 405, 566, 768), (1263, 348, 570, 825)]),
                _ => None,
            };
            let extra = live.map(|pair| pair.map(|(x, y, w, h)| Some(RectI { x, y, w, h })));
            let crops = [Some(cards.hovered), cards.equipped];
            for (i, crop) in crops
                .into_iter()
                .enumerate()
                .chain(extra.into_iter().flat_map(|a| a.into_iter().enumerate()))
            {
                let Some(crop) = crop else { continue };
                let mut job = empty_job(size.1);
                job.crop = crop;
                job.card = i;
                for y in crop.y..crop.y + crop.h {
                    let off = (y as usize * size.0 + crop.x as usize) * 4;
                    job.pixels
                        .extend_from_slice(&image.as_raw()[off..off + 4 * crop.w as usize]);
                }
                let response = ocr.read_crop(crop, size.1, &job.pixels, false).unwrap();
                let lines = scan_lines(&job, response).unwrap();
                let reading = read(&lines).unwrap_or_else(|| panic!("{suffix} {i}: {lines:?}"));
                let is_seal = expected[i].contains("解锁");
                let mut hits = 0;
                for (key, plan) in &plans {
                    let result = finish(&job, &lines, plan).unwrap().unwrap();
                    let view = &result.views[0];
                    let hit = match suffix {
                        "-ancestral" => plan.charms.iter().any(|(n, _)| n == "狂战士炼狱之凌塔"),
                        "-unique" => plan.charms.iter().any(|(n, _)| n == "血狂神像"),
                        _ => is_seal && matches!(key.as_str(), "25Ks-4" | "25xA-1" | "25xz-1"),
                    };
                    hits += usize::from(hit);
                    let tail = if !hit { "" } else if is_seal { " · 攻略同类" } else { " · 攻略同名" };
                    assert_eq!(
                        view.talisman_summary.as_deref().unwrap(),
                        format!("{}{tail}", expected[i]),
                        "{suffix} {key}"
                    );
                    assert_eq!(view.rows.len(), usize::from(hit));
                    if hit {
                        assert_eq!(view.rows[0].y, if is_seal { reading.role_rect.y } else { reading.title_rect.y });
                    }
                    assert!(!view.missing_is_known());
                    assert!(view.item_power().is_none());
                    if key == "25BM-5" {
                        assert!(result.stamp.inside(crop, (0, 0)));
                        assert!(result.stamp.matches(image.as_raw(), size, (0, 0)));
                        let mut hidden = image.as_raw().clone();
                        for &(r, _) in &result.stamp.regions {
                            for y in r.y..r.y + r.h {
                                let p = (y as usize * size.0 + r.x as usize) * 4;
                                hidden[p..p + r.w as usize * 4].fill(0);
                            }
                            assert!(
                                !result.stamp.matches(&hidden, size, (0, 0)),
                                "{suffix} {r:?}"
                            );
                            hidden.copy_from_slice(image.as_raw());
                        }
                    }
                }
                assert_eq!(hits, if is_seal || matches!(suffix, "-ancestral" | "-unique") { 3 } else { 0 });
                if plain_charm(&reading.role) {
                    // Even a synthetic matching name must never mark a plain charm.
                    let plan = &mut plans[0].1;
                    plan.charms.push((reading.name.clone(), Some("Set".into())));
                    let found = finish(&job, &lines, plan).unwrap().unwrap();
                    plan.charms.pop();
                    let v = &found.views[0];
                    assert!(v.rows.is_empty());
                    assert_eq!(v.talisman_summary.as_deref(), Some(expected[i]));
                } else if !is_seal {
                    let plan = &mut plans[0].1;
                    let saved = std::mem::take(&mut plan.charms);
                    let quality = if suffix == "-unique" { "Unique" } else { "Set" };
                    let other = if quality == "Set" { "Unique" } else { "Set" };
                    plan.charms.push((reading.name.clone(), Some(other.into())));
                    assert!(finish(&job, &lines, plan).unwrap().unwrap().views[0].rows.is_empty());
                    plan.charms[0].1 = Some(quality.into());
                    let found = finish(&job, &lines, plan).unwrap().unwrap();
                    plan.charms = saved;
                    let v = &found.views[0];
                    assert_eq!(v.rows.len(), 1);
                    assert!(v.talisman_summary.as_deref().unwrap().ends_with("攻略同名"));
                    assert_eq!(v.rows[0].y, reading.title_rect.y);
                }
                println!("{suffix} #{} {}  hits={hits}", i, expected[i]);
            }
        }
    }
}
