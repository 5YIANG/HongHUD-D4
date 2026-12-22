//! Manual replay at 30 ms per readable frame. No WGC, fade-in, drawing or
//! network. Run each split in its own release test process for a cold start.
use super::*;

mod runtime_replay;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};

const WINDOW: Duration = Duration::from_millis(1200);
const ROLES: [&str; 2] = ["hovered", "equipped"];

#[derive(Deserialize)]
struct Case {
    id: String,
    split: String,
    source: String,
    fixture: String,
    size: [usize; 2],
    cursor_x: i32,
    target: GearAffixes,
    // Ordered by role, not screen x. Stash and inventory open opposite ways.
    cards: Vec<Card>,
}

#[derive(Deserialize)]
struct Card {
    x: [i32; 2],
    // Manual y anchor + normalized stat, G1 weapon type, or G4 aspect line.
    // An empty list requires a positive NoTarget diagnosis for this side.
    rows: Vec<(i32, String)>,
}

fn manifest() -> Vec<Case> {
    serde_json::from_str(include_str!("../../../../test/baselines/equipment-baseline.json")).unwrap()
}

#[test]
fn annotations_are_disjoint_and_linked_to_targets() {
    let mut ids = HashSet::new();
    let cases = manifest();
    let cards: Vec<_> = cases.iter().flat_map(|case| &case.cards).collect();
    assert_eq!(cards.len(), 12);
    assert_eq!(cards.iter().filter(|c| c.rows.is_empty()).count(), 3);
    assert_eq!(cards.iter().map(|c| c.rows.len()).sum::<usize>(), 27);
    for case in &cases {
        assert!(ids.insert(&case.id) && !case.source.is_empty());
        assert!(matches!(case.split.as_str(), "tune" | "holdout"));
        assert!(!cases
            .iter()
            .any(|c| c.split != case.split && c.fixture == case.fixture));
        assert!((1..=2).contains(&case.cards.len()));
        if let [a, b] = &case.cards[..] {
            assert!(a.x[1] < b.x[0] || b.x[1] < a.x[0]);
            assert!((a.x[0] < b.x[0]) == (case.cursor_x < a.x[0]));
        }
        for card in &case.cards {
            assert!(card.x[0] >= 0 && card.x[0] < card.x[1] && card.x[1] < case.size[0] as i32);
            assert!(card.rows.windows(2).all(|pair| pair[0].0 < pair[1].0));
            for (y, label) in &card.rows {
                assert!((0..case.size[1] as i32).contains(y));
                assert!(
                    matches!(label.as_str(), "G1" | "G4") || case.target.labels.contains(label)
                );
            }
        }
    }
}

#[derive(Default)]
struct Observation {
    locate_ms: Option<f64>,
    ready_ms: Option<f64>,
    matched: BTreeSet<i32>,
    extra: BTreeSet<(i32, i32, String)>,
    flickers: usize,
    verdict: bool,
    no_target: bool,
    scans: Vec<Value>,
}

impl Observation {
    fn observe(&mut self, view: Option<&affix::AffixView>, card: &Card, slot: &str, now: f64) {
        self.matched.clear();
        if let Some(view) = view {
            for (i, row) in view.rows.iter().enumerate() {
                let label = view
                    .stats
                    .iter()
                    .find(|stat| stat.0 == i)
                    .map(|stat| stat.1.as_str())
                    .unwrap_or(if view.weapon_type.is_some() && i == 0 {
                        "G1"
                    } else {
                        "G4"
                    });
                let anchor = card
                    .rows
                    .iter()
                    .find(|(y, expected)| expected == label && row.y <= *y && *y < row.y + row.h);
                if view.slot == slot
                    && row.x >= card.x[0]
                    && row.x + row.w <= card.x[1]
                    && anchor.is_some_and(|(y, _)| self.matched.insert(*y))
                {
                    continue;
                }
                self.extra
                    .insert((row.x, row.y + row.h / 2, label.to_owned()));
            }
        }
        if !card.rows.is_empty() && self.matched.len() == card.rows.len() {
            self.ready_ms.get_or_insert(now);
        } else if self.ready_ms.take().is_some() {
            self.flickers += 1;
        }
    }
}

fn rounded(ms: f64) -> f64 {
    (ms * 1000.0).round() / 1000.0
}

fn measure(scanner: &mut affix::AffixScanner, case: &Case) -> Vec<Observation> {
    let image = screenshot(&case.fixture);
    let [width, height] = case.size;
    assert_eq!(image.dimensions(), (width as u32, height as u32));
    let pixels = image.as_raw();
    let frame = paragon::Frame {
        pixels,
        width,
        height,
    };
    let class = ClassFrame::new(pixels, width, height).unwrap();
    assert_eq!(scene::classify(&frame, class), Scene::Equipment);

    scanner.clear();
    let mut sides: Vec<_> = case.cards.iter().map(|_| Observation::default()).collect();
    let mut dispatched = Vec::new();
    let initial_scan = scanner.scans_started();
    let start = Instant::now();
    let mut next = start;
    while start.elapsed() < WINDOW {
        let now = Instant::now();
        let fresh = now >= next;
        if fresh {
            next = now + Duration::from_millis(30);
        }
        scanner.update(
            pixels,
            (width, height),
            std::slice::from_ref(&case.target),
            true,
            case.cursor_x,
            fresh,
            Some(start),
        );
        if start.elapsed() >= WINDOW {
            break;
        }
        assert_ne!(scanner.issue(), Some(affix::AffixIssue::OcrUnavailable));
        let ms = rounded(start.elapsed().as_secs_f64() * 1000.0);
        if scanner.scans_started() > initial_scan + dispatched.len() as u64 {
            dispatched.push(ms);
        }
        if let Some(frame) = scanner.take_frame_timing() {
            for (i, bounds) in [frame.located, frame.equipped].iter().enumerate() {
                if let (Some(side), Some([x, _, w, _])) = (sides.get_mut(i), bounds) {
                    let [left, right] = case.cards[i].x;
                    if (left..right).contains(&(x + w / 2)) {
                        side.locate_ms
                            .get_or_insert(rounded(frame.started_ms + frame.locate_ms.unwrap()));
                    }
                }
            }
        }
        while let Some(t) = scanner.take_scan_trace() {
            let n = t["scan"].as_u64().unwrap();
            let i = t["card"].as_u64().unwrap() as usize;
            if n > initial_scan && i < sides.len() {
                let side = &mut sides[i];
                let [left, right] = case.cards[i].x;
                let x = t["crop"][0].as_i64().unwrap() + t["crop"][2].as_i64().unwrap() / 2;
                let applied = t["current_generation"] == true
                    && t["changed"] == true
                    && (left..right).contains(&(x as i32));
                if applied {
                    side.verdict = true;
                    side.no_target = t["issue"] == "NoTarget";
                }
                let stage = |name: &str| t[name].as_f64().map(rounded);
                side.scans.push(json!({
                    "dispatch": dispatched[(n-initial_scan-1) as usize], "queue":stage("queue_ms"),
                    "init":stage("startup_ms"), "ocr":stage("ocr_ms"), "match":stage("match_ms"),
                    "delivered":ms, "applied":applied, "issue": t["issue"]
                }));
            }
        }
        let views = scanner.views();
        for (i, side) in sides.iter_mut().enumerate() {
            side.observe(views[i], &case.cards[i], &case.target.slot, ms);
        }
        if sides.len() == 1 {
            if let Some(extra) = views[1] {
                for row in &extra.rows {
                    sides[0]
                        .extra
                        .insert((row.x, row.y + row.h / 2, "unexpected side".into()));
                }
            }
        }
        thread::sleep(Duration::from_millis(2));
    }
    sides
}

#[derive(Default)]
struct Stats {
    expected: usize,
    times: Vec<f64>,
}

impl Stats {
    fn report(mut self) -> Value {
        self.times.sort_by(f64::total_cmp);
        let n = self.times.len();
        let rank = |p: usize| {
            self.times
                .get((n * p).div_ceil(100).checked_sub(1)?)
                .copied()
        };
        let slow = self.times.iter().filter(|&&t| t > 300.0).count();
        json!({"expected":self.expected,"exact":n,"over300":slow,
               "over300_pct":rounded(100.0*slow as f64/self.expected as f64),
               "exact_p50_ms":rank(50),"exact_p95_ms":rank(95)})
    }
}

fn replay(split: &str) {
    let mut scanner = affix::AffixScanner::new(Path::new("../../data"), true);
    let (mut cold, mut warm) = (Stats::default(), Stats::default());
    let (mut negative, mut confirmed, mut missed, mut extra, mut timeouts) = (0, 0, 0, 0, 0);
    for (screen, case) in manifest().iter().filter(|c| c.split == split).enumerate() {
        let measurements = measure(&mut scanner, case);
        for (i, side) in measurements.into_iter().enumerate() {
            let card = &case.cards[i];
            let missing: Vec<_> = card
                .rows
                .iter()
                .map(|r| r.0)
                .filter(|y| !side.matched.contains(y))
                .collect();
            let ok = side.verdict
                && side.no_target == card.rows.is_empty()
                && missing.is_empty()
                && side.extra.is_empty()
                && side.flickers == 0;
            missed += missing.len();
            extra += side.extra.len();
            timeouts += usize::from(!side.verdict);
            if card.rows.is_empty() {
                negative += 1;
                confirmed += usize::from(ok);
            } else {
                let stats = if screen == 0 { &mut cold } else { &mut warm };
                stats.expected += 1;
                if ok {
                    stats.times.push(side.ready_ms.unwrap());
                }
            }
            println!(
                "BASELINE {}",
                json!({
                    "split":split, "id":case.id, "role":ROLES[i], "cold":screen == 0,
                    "located_ms":side.locate_ms, "ready_ms":side.ready_ms, "scans_ms":side.scans,
                    "miss_y":missing, "extra":side.extra, "flickers":side.flickers,
                    "timeout":!side.verdict, "ok":ok
                })
            );
        }
    }
    println!(
        "BASELINE {}",
        json!({"split":split,"cold":cold.report(),"warm":warm.report(),
        "no_target":negative,"confirmed":confirmed,"miss_rows":missed,"extra_rows":extra,
        "timeouts":timeouts,"window_ms":WINDOW.as_millis()})
    );
}

#[test]
fn nearest_rank_keeps_misses_in_the_slow_event_denominator() {
    let stats = Stats {
        expected: 22,
        times: (1..=20).rev().map(|n| 15.5 * f64::from(n)).collect(),
    }
    .report();
    assert_eq!(stats["exact_p50_ms"], 155.0);
    assert_eq!(stats["exact_p95_ms"], 294.5);
    assert_eq!(stats["over300_pct"], 4.545);
    assert!(Stats {
        expected: 1,
        times: vec![]
    }
    .report()["exact_p95_ms"]
        .is_null());
}

#[test]
#[ignore = "manual release measurement with the packaged ONNX Runtime"]
fn tune() {
    replay("tune");
}

#[test]
#[ignore = "manual release acceptance set, never tune on these cases"]
fn holdout() {
    replay("holdout");
}
