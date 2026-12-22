//! Exercise production routing, scanning and publication with no HWND or game.
//! The extra reader receives borrowed evidence only; it never owns a scanner.
use super::*;
use crate::affix::{CardReadings, CardStatus};
use crate::runtime::{
    schedule::{CardTask, Observations},
    Page, Plans, Publication,
};

fn score(readings: CardReadings<'_>) -> [Option<(usize, usize)>; 2] {
    readings.status.map(|status| match status {
        CardStatus::Matched {
            hits,
            total,
            uncertain: false,
        } => Some((hits, total)),
        // A missing field or uncertain verdict is not a zero score.
        _ => None,
    })
}

#[test]
fn score_uses_only_confirmed_evidence() {
    let mut r = CardReadings::default();
    assert_eq!(score(r), [None, None]);
    r.status = [
        CardStatus::Matched {
            hits: 2,
            total: 4,
            uncertain: false,
        },
        CardStatus::Matched {
            hits: 1,
            total: 4,
            uncertain: true,
        },
    ];
    assert_eq!(score(r), [Some((2, 4)), None]);
}

#[derive(PartialEq, Debug)]
struct ResultSet {
    sides: [CardStatus; 2],
    marks: [Vec<matcher::RectI>; 2],
    scans: u64,
    frames: usize,
}

fn run(
    case: &Case,
    frame: &paragon::Frame<'_>,
    scanner: &mut affix::AffixScanner,
    enabled: bool,
) -> ResultSet {
    let mut build: BuildData = serde_json::from_value(
        json!({"bd":"test","title":"test","variants":[{"name":"test","totalPoints":0,"nodes":[]}]}),
    )
    .unwrap();
    build.variants[0].gear_affixes = vec![case.target.clone()];
    let plans = Plans::new(&build, 0);
    assert!(plans.has_targets);
    let mut observed = Observations::default();
    let mut page = Page::default();
    let mut pace = CapturePace::default();
    scanner.clear();
    let initial = scanner.scans_started();
    let mut sides: Vec<_> = case.cards.iter().map(|_| Observation::default()).collect();
    let mut frames = 0;
    let mut extra_reads = 0;
    let mut scored = 0;
    let start = Instant::now();
    let mut next = start;
    let mut stable = None;
    let mut last = None;
    // Feed a fixed count of real captures. Poll cached ticks between frames;
    // the scanner can finish asynchronously without another screenshot.
    while frames < 24 {
        let now = Instant::now();
        let status = if now >= next {
            next = now + Duration::from_millis(30);
            CaptureStatus::NewFrame
        } else {
            CaptureStatus::Unchanged
        };
        let (fresh, usable) = observed.capture(status, true);
        if fresh {
            frames += 1;
            let class = ClassFrame::new(frame.pixels, frame.width, frame.height).unwrap();
            let scene = scene::classify(frame, class);
            assert_eq!(scene, Scene::Equipment);
            observed.scenes.observe_frame(scene, Some(class));
            page.mode = page.mode.next(&observed.scenes, usable, || false);
        }
        let task = CardTask::select(page.mode, &build.variants[0].gear_affixes, None);
        let active = matches!(task, CardTask::Equipment(_));
        assert_eq!(active, frames >= 2);
        // Historical fixtures contain X only. Use a neutral Y outside bag cells.
        let update = task.run(
            scanner,
            frame,
            (case.cursor_x, 0),
            fresh,
            None,
            &mut pace,
            now,
        );
        let (readings, feedback, issue) =
            page.feedback(scanner, active, update.hover_x, false, now);
        assert_ne!(issue, Some(affix::AffixIssue::OcrUnavailable));
        let publication = Publication::compose(
            &page,
            &plans,
            &observed.scenes,
            usable,
            false,
            feedback,
            readings.views,
        );
        if enabled && publication.guidance {
            let scores = std::hint::black_box(score(readings));
            extra_reads += 1;
            scored += scores.iter().flatten().count();
        }
        let views = publication.content.affixes;
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        for (i, side) in sides.iter_mut().enumerate() {
            side.observe(views[i], &case.cards[i], &case.target.slot, ms);
        }
        if sides.len() == 1 {
            assert!(views[1].is_none());
        }
        if sides.iter().enumerate().all(|(i, side)| {
            if case.cards[i].rows.is_empty() {
                readings.status[i] == CardStatus::NoTarget
            } else {
                side.ready_ms.is_some()
            }
        }) {
            stable.get_or_insert(ms);
        }
        if frames == 24 {
            last = Some((
                readings.status,
                views.map(|v| v.map(|v| v.rows.clone()).unwrap_or_default()),
            ));
        }
        scanner.wait_for_reply(Duration::from_millis(3));
    }
    let (status, marks) = last.unwrap();
    let scans = scanner.scans_started() - initial;
    println!(
        "RUNTIME {}",
        json!({
            "id":case.id,"consumer":enabled,"frames":frames,"scans":scans,
            "ready_ms":stable.map(rounded),"reads":extra_reads,"scores":scored,
        })
    );
    assert!(stable.is_some(), "{}: {status:?}", case.id);
    assert_eq!(extra_reads > 0, enabled);
    for (i, side) in sides.iter().enumerate() {
        assert_eq!(
            side.matched.len(),
            case.cards[i].rows.len(),
            "{} side {i}",
            case.id
        );
        assert_eq!(
            status[i] == CardStatus::NoTarget,
            case.cards[i].rows.is_empty()
        );
        assert!(
            side.extra.is_empty() && side.flickers == 0,
            "{} side {i}",
            case.id
        );
    }
    assert_eq!(
        scans,
        case.cards.len() as u64,
        "{} must scan once per card",
        case.id
    );
    if enabled
        && status.iter().any(|s| {
            matches!(
                s,
                CardStatus::Matched {
                    uncertain: false,
                    ..
                }
            )
        })
    {
        assert!(scored > 0, "{} did not exercise the reader", case.id);
    } else {
        assert_eq!(scored, 0);
    }
    ResultSet {
        sides: status,
        marks,
        scans,
        frames,
    }
}

#[test]
#[ignore = "requires packaged onnxruntime.dll next to the release test executable"]
fn shared_readings_off_on_off() {
    let mut scanner = affix::AffixScanner::new(Path::new("../../data"), false);
    for case in manifest() {
        let img = screenshot(&case.fixture);
        let frame = paragon::Frame {
            pixels: img.as_raw(),
            width: img.width() as usize,
            height: img.height() as usize,
        };
        let original = run(&case, &frame, &mut scanner, false);
        assert_eq!(
            original,
            run(&case, &frame, &mut scanner, true),
            "{} enabled",
            case.id
        );
        assert_eq!(
            original,
            run(&case, &frame, &mut scanner, false),
            "{} restored",
            case.id
        );
    }
}
