//! One immutable set of targets per selection, and one set of observations
//! per side. Socket lines never become ordinary stats or comparison rolls.
use super::{
    content_stamp, gems, translated, AffixScanner, AffixView, BuildData, Line, RectI, ScanJob,
    TextStamp,
};
use crate::build_data::gear_runes::{RuneKind, RuneTarget};
use std::sync::Arc;

pub(super) enum Target {
    Runes(RuneTarget),
    Gems(gems::GemTarget),
}

impl AffixScanner {
    pub(crate) fn select_sockets(&mut self, build: &BuildData, variant: usize) {
        // Any in-flight read keeps its previous vocabulary until discarded
        // by the scanner's generation check.
        self.clear();
        self.set_rune_targets(build, variant);
        let targets = build
            .variants
            .get(variant)
            .map(|v| {
                (0..v.gear_affixes.len())
                    .map(|i| {
                        build
                            .rune_target(variant, i)
                            .map(Target::Runes)
                            .or_else(|| build.gem_target(variant, i).map(Target::Gems))
                    })
                    .collect()
            })
            .unwrap_or_default();
        Arc::make_mut(&mut self.vocabulary).sockets = targets;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Rune(RuneKind),
    Gem,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Hints {
    pub marks: Vec<(RectI, Kind)>,
    pub runes: [bool; 2],
    gem_lines: Vec<usize>,
    details: Vec<String>,
}

impl Hints {
    pub(crate) fn group(&self, role: &str) -> Vec<String> {
        let mut details = self.details.clone();
        if let Some(first) = details.first_mut() {
            *first = format!("{role} · {first}");
        }
        details
    }
}

impl AffixView {
    pub(super) fn read_sockets(
        &mut self,
        job: &ScanJob,
        lines: &[Line],
        gems: &gems::Observed,
        heading: Option<i32>,
        end: Option<i32>,
    ) {
        let Some(end) = end else { return };
        if self
            .weapon_type
            .as_ref()
            .is_some_and(|kind| !kind.matched())
        {
            return;
        }
        let Some(Some(target)) = job.vocabulary.sockets.get(self.target_index) else {
            return;
        };
        if heading.is_none() && gems.start.is_none() {
            if let Some(gear) = job.targets.get(self.target_index) {
                let empty = gems::empty_rows(job, lines, self.header, end, &gear.slot);
                if !empty.is_empty() {
                    self.sockets.details = match target {
                        Target::Runes(plan) => vec![plan.goal()],
                        Target::Gems(plan) => plan.labels(),
                    };
                    self.sockets.details.push(format!("可见空插槽 ×{}", empty.len()));
                    self.sockets.gem_lines = empty;
                    return;
                }
            }
        }
        let scaled = |n: f32| (n * job.height as f32 / 1152.).round() as i32;
        let left = self.header.x;
        let marker = |r: RectI| {
            let x = left - scaled(7.);
            let bottom = (r.y + r.h - 2).min(end);
            let mark = RectI {
                x,
                y: r.y + 2,
                w: scaled(3.).max(2),
                h: bottom - r.y - 2,
            };
            (mark.h > 4 && x >= job.crop.x && x + mark.w <= job.crop.x + job.crop.w).then_some(mark)
        };
        match target {
            Target::Runes(plan) => {
                let Some(top) = heading else { return };
                let body: Vec<_> = lines
                    .iter()
                    .filter(|line| {
                        let inset = line.rect.x - left;
                        (top..end).contains(&line.rect.y)
                            && (-scaled(8.)..=scaled(58.)).contains(&inset)
                            && !(inset < scaled(18.)
                                && line.rect.w <= scaled(14.)
                                && line.rect.h <= scaled(14.))
                    })
                    .collect();
                let text: Vec<_> = body.iter().map(|l| l.text.as_str()).collect();
                let evidence = plan.inspect(&text);
                self.sockets.runes = evidence.matched;
                self.sockets.details = evidence.details;
                self.sockets
                    .marks
                    .extend(evidence.rows.into_iter().filter_map(|(index, kind)| {
                        Some((marker(body[index].rect)?, Kind::Rune(kind)))
                    }));
            }
            Target::Gems(plan) => {
                let evidence = gems.compare(plan);
                if evidence.observed.is_empty() {
                    return;
                }
                self.sockets.gem_lines = evidence.observed;
                self.sockets.details = evidence.details;
                self.sockets.marks.extend(
                    evidence
                        .rows
                        .into_iter()
                        .filter_map(|index| Some((marker(lines[index].rect)?, Kind::Gem))),
                );
            }
        }
    }
}

// A gem's icon is part of the evidence. It sits outside the ordinary
// text stamp, so a covered/replaced socket must invalidate the cache too.
impl TextStamp {
    pub(super) fn include_gem_icons(&mut self, job: &ScanJob, views: &[AffixView], lines: &[Line]) {
        let mut seen = Vec::new();
        for v in views {
            for &index in &v.sockets.gem_lines {
                if seen.contains(&index) {
                    continue;
                }
                seen.push(index);
                let r = lines[index].rect;
                // The validated 1440p metal ring spans x=8..20 ±15 from the
                // header and y=4..12 ±16 from the center of the effect.
                let icon = RectI {
                    x: v.header.x - 7,
                    y: r.y + r.h / 2 - 12,
                    w: 43,
                    h: 41,
                };
                // The first empty label terminates the normal text stamp.
                // Stamp each additional label as well as the hole itself.
                if lines[index].text.trim() == "空插槽" {
                    let local = translated(r, (-job.crop.x, -job.crop.y));
                    let label = content_stamp(&job.pixels, job.crop.w as usize,
                        job.crop.h as usize, local, job.height);
                    self.regions.push((r, label));
                }
                let local = translated(icon, (-job.crop.x, -job.crop.y));
                let stamp = content_stamp(
                    &job.pixels,
                    job.crop.w as usize,
                    job.crop.h as usize,
                    local,
                    job.height,
                );
                if !stamp.0.is_empty() {
                    self.regions.push((icon, stamp));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::affix::{CardStatus, GearAffixes};
    use crate::desktop_session::Selection;
    use std::{
        path::{Path, PathBuf},
        thread,
        time::{Duration, Instant},
    };

    fn load(name: &str) -> (BuildData, usize) {
        let root = PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let s: Selection =
            serde_json::from_slice(&std::fs::read(root.join(name)).unwrap()).unwrap();
        (s.build.with_item_power(), s.variant)
    }

    fn replay(
        scan: &mut AffixScanner,
        targets: &[GearAffixes],
        name: &str,
        x: i32,
        double: bool,
    ) -> Vec<u8> {
        let mut frame =
            image::open(Path::new("../../test/fixtures/equipment").join(format!("{name}.png")))
                .unwrap()
                .into_rgba8();
        assert_eq!(frame.dimensions(), (2560, 1440));
        for px in frame.pixels_mut() {
            px.0.swap(0, 2);
        }
        let start = Instant::now();
        let scans = scan.scans_started();
        loop {
            scan.update(frame.as_raw(), (2560, 1440), targets, true, x, true, None);
            if scan.scans_started() > scans
                && scan.views().map(|v| v.is_some()) == [true, double]
                && scan.in_flight.is_none()
            {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "{name} {:?} {:?}",
                scan.issue(),
                scan.card_status()
            );
            thread::sleep(Duration::from_millis(25));
        }

        for (side, view) in scan.views().into_iter().enumerate() {
            let Some(v) = view else { continue };
            println!(
                "{name} side={side} status={:?} stats={} marks={:?} details={:?}",
                v.status(),
                v.stats.len(),
                v.sockets.marks,
                v.sockets.details
            );
            for &(r, _) in &v.sockets.marks {
                assert!(r.x + r.w < v.header.x && r.y >= v.header.y + v.header.h);
                assert!(v
                    .rows
                    .iter()
                    .all(|row| row.y + row.h <= r.y || r.y + r.h <= row.y));
            }
        }
        frame.into_raw()
    }

    #[test]
    #[ignore = "requires packaged ORT and D4_IMPORT_EXPORT 25BM/2"]
    fn equipped_sword_skull_never_fills_the_physical_roll() {
        let (build, i) = load("25BM-2.json");
        let variant = &build.variants[i];
        let targets = &variant.gear_affixes;
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        scanner.set_build(&build, vec![]);
        scanner.select_sockets(&build, i);
        let mut pixels = replay(&mut scanner, targets, "eternal-flail", 1783, true);
        let mut checked = Vec::new();
        for _ in 0..2 {
            let [Some(focus), Some(equipped)] = scanner.views() else { panic!("missing pair") };
            let (slot, _) = variant.gear_source(equipped.target_index).unwrap();
            checked.push(slot);
            assert_eq!(focus.target_index, equipped.target_index);
            assert_eq!(focus.sockets, Hints::default());
            assert_eq!(equipped.title, "拉玛兰迪的杰作");
            println!("sword {slot} stats={:?} missing={:?} sockets={:?}",
                equipped.stats, equipped.missing, equipped.sockets.details);
            assert!(equipped.missing.contains(&"物理伤害增倍".to_owned()));
            assert!(equipped.rows.iter().all(|r| r.y + r.h <= 784));
            assert_eq!(equipped.stats.len(), if slot == "13" { 4 } else { 3 });
            assert_eq!(equipped.sockets.gem_lines.len(), 1);
            assert!(equipped.sockets.marks.is_empty());
            assert_eq!(equipped.sockets.details, [
                "攻略宝石 · 赫拉迪姆头骨宝石 x28%物理伤害增倍", "宝石效果不同 · x20%物理伤害增倍"
            ]);
            assert!(scanner.cycle_comparison());
        }
        checked.sort();
        assert_eq!(checked, ["13", "6"]);
        assert_eq!(scanner.scans_started(), 2);
        for y in 794..826 {
            pixels[(y * 2560 + 717) * 4..(y * 2560 + 747) * 4].fill(0);
        }
        scanner.update(&pixels, (2560, 1440), targets, true, 1783, true, None);
        assert!(scanner.views()[1].is_none());
    }

    #[test]
    #[ignore = "requires packaged ORT and D4_IMPORT_EXPORT 25BM/5"]
    fn elemental_sword_includes_its_final_paragraph_but_not_the_socket() {
        let (build, i) = load("25BM-5.json");
        let variant = &build.variants[i];
        let targets = &variant.gear_affixes;
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        scanner.set_build(&build, vec![]);
        scanner.select_sockets(&build, i);
        scanner.set_inventory_y(805);
        let mut frame = replay(&mut scanner, targets, "../gems/equipped-socket-main", 2196, false);
        let v = scanner.views()[0].unwrap();
        let (slot, item) = variant.gear_source(v.target_index).unwrap();
        println!("main {slot} {} {:?} {:?}", v.title, v.item_power(), v.effect_details);
        assert_eq!(slot, "13");
        assert_eq!(item["key"], "Affix_legendary_generic_114");
        assert_eq!(v.title, "元素命运之皇家骨剑");
        assert_eq!(v.item_power(), Some((850, 900)));
        assert_eq!(v.effect_details[0], "元素命运之威能 48%  目录 40–60%");
        assert_eq!(v.stats.len(), 3);
        let rows: Vec<_> = v.rows.iter().filter(|r| r.y >= 645).collect();
        assert_eq!(rows.len(), 9);
        for (row, y) in rows.iter().zip([666, 696, 726, 756, 786, 816, 876, 906, 936]) {
            assert!((row.y..row.y + row.h).contains(&y));
            assert!(row.y + row.h <= 955);
        }
        assert_eq!(v.sockets.gem_lines.len(), 1);
        assert!(v.sockets.marks.is_empty());

        // The last three lines belong to the same catalog entry despite
        // the blank line. Neither a partial paragraph nor a near match proves it.
        let effects = build.gear_effects(i, v.target_index).unwrap();
        let text = ["已刻印:其中一组伤害类型的伤害", "提高48%[x] [40-60]%,持续7",
            "秒。该效果会在 2组伤害类型之间", "随机交替:", "·火焰、闪电、神圣和物理。",
            "·冰霜、毒素和暗影。", "命运可能眷顾你,给予至少一次相",
            "同的加成,最多叠加6次。达到最", "大值时,今天就是你的幸运日!!"];
        assert_eq!(effects.inspect(&text, true, false).0.len(), 9);
        for bad in [&text[..6], &text[6..], &text[..8]] {
            assert!(effects.inspect(bad, true, false).0.is_empty());
        }
        let mut altered = text;
        altered[7] = "同的加成,最多叠加5次。达到最";
        assert!(effects.inspect(&altered, true, false).0.is_empty());

        assert!(scanner.cycle_comparison());
        let other = scanner.views()[0].unwrap();
        assert_eq!(variant.gear_source(other.target_index).unwrap().0, "6");
        assert!(other.rows.iter().all(|r| r.y < 645));
        assert!(scanner.cycle_comparison());
        assert_eq!(scanner.scans_started(), 1);
        for y in 919..949 {
            frame[(y * 2560 + 1680) * 4..(y * 2560 + 2040) * 4].fill(0);
        }
        scanner.update(&frame, (2560, 1440), targets, true, 2196, true, None);
        assert!(scanner.views()[0].is_none());
    }

    #[test]
    fn details_do_not_cross_sides_or_modify_the_cache() {
        let h = Hints {
            details: vec!["符文".into(), "条件".into()],
            ..Default::default()
        };
        assert_eq!(h.group("已装"), ["已装 · 符文", "条件"]);
        assert_eq!(h.group("焦点"), ["焦点 · 符文", "条件"]);
        assert!(Hints::default().group("焦点").is_empty());
    }

    #[test]
    #[ignore = "requires ORT, 09 D4_IMPORT_EXPORT, and 1440p WGC equipment cards"]
    fn real_runes_and_gems_per_side() {
        use RuneKind::*;
        let (build, i) = load("25BM-5.json");
        let mut scanner = AffixScanner::new(Path::new("../../data"), false);
        scanner.set_build(&build, vec!["物理伤害增倍".into(), "点力量".into()]);
        scanner.select_sockets(&build, i);
        let targets = &build.variants[i].gear_affixes;
        for (file, cursor, double, ys) in [
            ("helm-combo", 1871, true, [564, 598, 629, 658, 689, 718]),
            ("helm-equipped", 1992, false, [618, 652, 682, 712, 743, 772]),
        ] {
            replay(&mut scanner, targets, file, cursor, double);
            let views = scanner.views();
            let v = views[usize::from(double)].unwrap();
            if double {
                let right = views[0].unwrap();
                assert_eq!(right.sockets, Hints::default());
                assert_eq!(right.stats.len(), 2);
            }
            assert_eq!(v.sockets.runes, [true, true]);
            assert_eq!(v.sockets.marks.len(), 6);
            let kinds = [Pair, Condition, Condition, Effect, Effect, Overflow];
            for ((r, kind), (y, wanted)) in v.sockets.marks.iter().zip(ys.into_iter().zip(kinds)) {
                assert_eq!(*kind, Kind::Rune(wanted));
                assert!(r.y <= y && y < r.y + r.h);
            }
            let f8 = v.sockets.group(if double { "已装" } else { "焦点" });
            assert!(f8[0].ends_with("策尔 + 加尔 · 供品 300/25"));
            assert!(f8[2].contains("24%") && f8[3].contains("基础 2%"));
            assert!(v.effect_details[0].starts_with("主宰的威能 100%"));
            assert_eq!((v.stats.len(), v.rows.len()), (1, 5));
            let mut shifted = v.clone();
            shifted.translate((-140, 17));
            for ((a, _), (b, _)) in shifted.sockets.marks.iter().zip(&v.sockets.marks) {
                assert_eq!(*a, translated(*b, (-140, 17)));
            }
        }
        for (file, x, expected) in [
            ("pants-rubies", 2180, "+30点力量"),
            ("set-damage", 1870, "x18%物理伤害增倍"),
        ] {
            replay(&mut scanner, targets, file, x, true);
            let [focus, equipped] = scanner.views().map(Option::unwrap);
            assert_eq!(focus.sockets, Hints::default());
            assert_eq!(equipped.sockets.gem_lines.len(), 2);
            assert!(equipped.sockets.marks.is_empty());
            let f8 = equipped.sockets.group("已装");
            assert!(f8[0].starts_with("已装 · 攻略宝石"));
            assert_eq!(f8[1], format!("宝石效果不同 · {expected} ×2"));
        }
        let mut pants = replay(&mut scanner, targets, "eternal-pants", 1992, false);
        let v = scanner.views()[0].unwrap();
        assert_eq!(v.sockets.gem_lines.len(), 2);
        let [(r, Kind::Gem)] = v.sockets.marks.as_slice() else {
            panic!("exactly one ruby")
        };
        assert!(r.y <= 733 && 733 < r.y + r.h);
        assert_eq!(
            &v.sockets.details[1..],
            ["宝石效果相符 · +120点力量", "宝石效果不同 · +90点力量"]
        );
        assert_eq!(v.stats.len(), 4);
        // Obscure only the gem, leaving the captured words intact. A cached
        // positive must be gone by the first changed frame.
        for y in 724..757 {
            pants[(y * 2560 + 1441) * 4..(y * 2560 + 1475) * 4].fill(0);
        }
        scanner.update(&pants, (2560, 1440), targets, true, 1992, true, None);
        assert!(scanner.views()[0].is_none());
        replay(&mut scanner, targets, "eternal-hammer", 1992, false);
        let v = scanner.views()[0].unwrap();
        assert_eq!(v.sockets.gem_lines.len(), 2);
        assert!(v.sockets.marks.is_empty());
        assert_eq!(
            &v.sockets.details[1..],
            [
                "宝石效果不同 · x24%物理伤害增倍",
                "宝石效果不同 · x20%物理伤害增倍"
            ]
        );
        assert_eq!(
            v.stats
                .iter()
                .filter_map(|(i, n, _)| (n == "物理伤害增倍").then_some(v.rows[*i].y))
                .collect::<Vec<_>>(),
            [731]
        );
        scanner.select_sockets(&build, 2);
        assert_eq!(scanner.card_status(), [CardStatus::Absent; 2]);
        replay(
            &mut scanner,
            &build.variants[2].gear_affixes,
            "helm-equipped",
            1992,
            false,
        );
        let h = &scanner.views()[0].unwrap().sockets;
        assert_eq!(h.runes, [true, false]);
        assert_eq!(
            h.marks.iter().map(|(_, kind)| *kind).collect::<Vec<_>>(),
            [Condition, Condition].map(Kind::Rune)
        );
        let (other, j) = load("25Cq-5.json");
        scanner.set_build(&other, vec![]);
        scanner.select_sockets(&other, j);
        replay(
            &mut scanner,
            &other.variants[j].gear_affixes,
            "helm-equipped",
            1992,
            false,
        );
        let v = scanner.views()[0].unwrap();
        assert_eq!(v.sockets.runes, [false, true]);
        assert_eq!(v.status(), CardStatus::MarkedOnly);
        assert_eq!(
            v.sockets
                .marks
                .iter()
                .map(|(_, kind)| *kind)
                .collect::<Vec<_>>(),
            [Effect, Effect, Overflow].map(Kind::Rune)
        );
        scanner.select_sockets(&other, 3);
        replay(
            &mut scanner,
            &other.variants[3].gear_affixes,
            "helm-equipped",
            1992,
            false,
        );
        let v = scanner.views()[0].unwrap();
        assert_eq!(v.sockets.runes, [false, false]);
        assert!(v.sockets.marks.is_empty());
        assert_eq!(v.status(), CardStatus::NoMatch);
        // 25I3/7 calls for this pair on pants, while this card is a helm.
        let (wrong, k) = load("25I3-7.json");
        scanner.set_build(&wrong, vec![]);
        scanner.select_sockets(&wrong, k);
        replay(
            &mut scanner,
            &wrong.variants[k].gear_affixes,
            "helm-equipped",
            1992,
            false,
        );
        assert_eq!(scanner.views()[0].unwrap().sockets, Hints::default());
        assert!(scanner.clear());
        assert!(scanner.views().iter().all(Option::is_none));
    }
}
