use super::*;
use std::{fs, path::PathBuf, time::Duration};
use terrain::Scan;

fn layer() -> Layer {
    let mut layer = Layer::default();
    layer.worker = Some(Background::new("hellwyrm-search").unwrap());
    layer
}

fn finish(layer: &mut Layer, frame: &Frame<'_>) -> bool {
    let start = Instant::now();
    let mut changed = false;
    while layer.active() && !layer.worker.as_ref().unwrap().ready() {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "map search timed out"
        );
        changed |= layer.poll(frame, Instant::now());
        std::thread::yield_now();
    }
    changed
}

#[test]
fn absent_atlas_skips_map_work() {
    let mut layer = Layer::default();
    layer
        .start(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("absent-hellwyrm-test-data"))
        .unwrap();
    assert!(!layer.enabled());
    assert!(layer.worker.is_none());
    assert_eq!(layer.capture_interval(false), None);
}

#[test]
fn map_switches_use_the_desktop_settings_document() {
    use crate::diagnostics_settings::Settings;
    let mut layer = layer();
    let options = Settings::from_document(&serde_json::json!({
        "hellwyrm_minimap": false, "always_show_affix_details": true
    }));
    assert!(layer.set_options(options.hellwyrm));
    assert!(!layer.options.minimap && layer.options.world);
    assert!(!layer.set_options(options.hellwyrm));
    assert!(layer.set_options(Settings::default().hellwyrm));
    assert!(layer.options.minimap && layer.options.world);
}

#[test]
fn late_results_never_survive_switches() {
    let (width, height) = (1920, 1080);
    let (pixels, _) = replay(Map::Mini, 0, 4, 2.0, width, height);
    let frame = Frame {
        pixels: &pixels,
        width,
        height,
    };
    let now = Instant::now();
    let mut l = layer();
    assert!(!l.observe(&frame, Scene::Idle, true, now));
    assert!(!l.worker.as_ref().unwrap().ready());
    let blank = vec![0; width * height * 4];
    let covered = Frame {
        pixels: &blank,
        width,
        height,
    };
    assert!(!finish(&mut l, &covered));
    assert!(l.lock.is_none() && l.marks.points.is_empty());
    l.observe(&frame, Scene::Idle, true, now);
    l.set_options(Options {
        minimap: false,
        world: true,
    });
    assert!(!l.poll(&frame, now));
    assert!(l.marks.points.is_empty());
    l.set_options(Options::default());
    let (full, _) = replay(Map::World, 0, 4, 0.99, width, height);
    let world = Frame {
        pixels: &full,
        width,
        height,
    };
    l.observe(&world, Scene::Unknown, false, now);
    // No fresh capture follows the switch. Even a late cancellation must
    // let the stationary world map acquire its own pose.
    assert!(finish(&mut l, &world));
    assert!(!l.marks.mini && !l.marks.points.is_empty());
    assert!(l.observe(&frame, Scene::Idle, true, now));
    assert!(l.marks.points.is_empty());
    assert!(finish(&mut l, &frame));
    assert!(l.marks.mini && !l.marks.points.is_empty());
    l.clear();
    assert!(!l.poll(&frame, now));
    assert!(l.marks.points.is_empty());
}

#[test]
fn seven_zones_with_only_hellwyrms() {
    let zones = &atlas().zones;
    assert_eq!(
        zones.iter().map(|z| z.points.len()).collect::<Vec<_>>(),
        [41, 44, 38, 36, 52, 35, 23]
    );
    assert_eq!(zones.len(), 7);
    for z in zones {
        let mut seen = std::collections::HashSet::new();
        for &[x, y] in &z.points {
            assert!(seen.insert((x, y)));
            assert!((0..z.size[0]).contains(&(x - z.origin[0])));
            assert!((0..z.size[1]).contains(&(y - z.origin[1])));
        }
    }
}

#[test]
#[ignore = "local 400x300 HUD crops listed in D4_MINI_CASES"]
fn live_minimap_crops() {
    let cases = std::env::var("D4_MINI_CASES").unwrap();
    let (width, height) = (1920, 1080);
    let mut failed = Vec::new();
    for sample in cases.split(';') {
        let (sample, expected) = sample.split_once('|').unwrap();
        let raw = image::open(sample).unwrap().to_rgba8();
        assert_eq!(raw.dimensions(), (400, 300));
        let mut pixels = vec![0; width * height * 4];
        for (x, y, rgba) in raw.enumerate_pixels() {
            let [r, g, b, a] = rgba.0;
            let i = (y as usize * width + width - 400 + x as usize) * 4;
            pixels[i..i + 4].copy_from_slice(&[b, g, r, a]);
        }
        let frame = Frame {
            pixels: &pixels,
            width,
            height,
        };
        let mut l = layer();
        let start = Instant::now();
        let vp = Viewport::new(Map::Mini, width, height);
        let probe = Scan::new(&frame, vp).is_some();
        l.observe(&frame, Scene::Idle, false, start);
        finish(&mut l, &frame);
        eprintln!(
            "crop {sample} probe={probe} framed={} {:?} {:?} {:?}",
            Viewport::framed_minimap(&frame),
            start.elapsed(),
            l.lock,
            l.marks
        );
        if expected == "empty" {
            assert!(
                l.lock.is_none() && !l.marks.visible(),
                "false positive on {sample}"
            );
            continue;
        }
        let [zone, x, y, scale]: [f32; 4] = serde_json::from_str(expected).unwrap();
        let Some((Map::Mini, p)) = l.lock else {
            failed.push(sample);
            continue;
        };
        let (sx, sy) = p.screen(x, y);
        if !l.marks.visible()
            || !l.marks.mini
            || p.zone != zone as usize
            || (sx - 1752.).abs().max((sy - 152.).abs()) > 5.
            || (p.scale - scale).abs() > 0.16
        {
            failed.push(sample);
        }
        let reference = project(
            Pose {
                zone: zone as usize,
                scale,
                tx: 1752. - x * scale,
                ty: 152. - y * scale,
            },
            vp,
            height,
        );
        assert_eq!(
            l.marks.points.len(),
            reference.points.len(),
            "extra or missing candidates on {sample}"
        );
        for (a, b) in reference.points {
            assert!(
                l.marks
                    .points
                    .iter()
                    .any(|&(u, v)| (a - u).abs().max((b - v).abs()) <= 6),
                "missing candidate on {sample}"
            );
        }
        if let Some([_, (a, b), _]) = reference.arrow {
            let [_, (u, v), _] = l.marks.arrow.expect("missing direction");
            assert!(
                (a - u).abs().max((b - v).abs()) <= 7,
                "wrong direction on {sample}"
            );
        }
        crate::overlay::Direct2DOverlay::check_minimap_pixels(l);
    }
    assert!(failed.is_empty(), "unlocated crops {failed:?}");
}

fn render(vp: Viewport, pose: Pose, width: usize, height: usize) -> Vec<u8> {
    let mut data = vec![0; width * height * 4];
    let z = &atlas().zones[pose.zone];
    for y in vp.top..vp.bottom {
        for x in vp.left..vp.right {
            let u = ((x as f32 - pose.tx) / pose.scale).round() as i32;
            let v = ((y as f32 - pose.ty) / pose.scale).round() as i32;
            let color = match (z.dark(u, v), vp.map) {
                (true, Map::Mini) => [84, 104, 121, 255],
                (true, Map::World) => [23, 38, 95, 255],
                _ => [114, 138, 155, 255],
            };
            let i = (y as usize * width + x as usize) * 4;
            data[i..i + 4].copy_from_slice(&color);
        }
    }
    data
}

fn replay(
    map: Map,
    zone: usize,
    point: usize,
    scale: f32,
    width: usize,
    height: usize,
) -> (Vec<u8>, Pose) {
    let vp = Viewport::new(map, width, height);
    let [x, y] = atlas().zones[zone].points[point];
    let pose = Pose {
        zone,
        scale,
        tx: (vp.left + vp.right) as f32 * 0.5 - x as f32 * scale + 13.,
        ty: (vp.top + vp.bottom) as f32 * 0.5 - y as f32 * scale - 11.,
    };
    (render(vp, pose, width, height), pose)
}

// Compare each new pose with its ground truth, even after a rejected frame.
#[test]
fn motion_replay() {
    let (width, height) = (1280, 720);
    for (map, scale, shifts) in [
        (
            Map::Mini,
            2.2,
            [
                (26., 10., 1.),
                (45., -6., 1.),
                (11., 18., 1.),
                (-21., -8., 1.),
                (-39., -12., 1.),
                (-9., 9., 1.),
            ],
        ),
        (
            Map::World,
            0.84,
            [
                (46., 20., 1.),
                (97., 12., 1.),
                (103., -24., 1.),
                (54., -16., 1.16),
                (35., -25., 1.32),
                (5., 9., 1.),
            ],
        ),
    ] {
        let vp = Viewport::new(map, width, height);
        let mut good = 0;
        let mut elapsed = Vec::new();
        for (zone, pt) in [4, 22, 6, 32, 30, 11, 15].into_iter().enumerate() {
            let (_, base) = replay(map, zone, pt, scale, width, height);
            let (cx, cy) = (
                (vp.left + vp.right) as f32 / 2.,
                (vp.top + vp.bottom) as f32 / 2.,
            );
            let mut previous = base;
            for (dx, dy, zoom) in shifts {
                let pose = Pose {
                    zone,
                    scale: scale * zoom,
                    tx: cx + (base.tx - cx) * zoom + dx,
                    ty: cy + (base.ty - cy) * zoom + dy,
                };
                let pixels = render(vp, pose, width, height);
                let frame = Frame {
                    width,
                    height,
                    pixels: &pixels,
                };
                let now = Instant::now();
                let result = Scan::new(&frame, vp).and_then(|s| s.track(previous));
                elapsed.push(now.elapsed());
                let correct = result.is_some_and(|p| {
                    p.zone == zone
                        && [(cx, cy), (cx + (vp.right - vp.left) as f32 * 0.2, cy)]
                            .iter()
                            .all(|&(x, y)| {
                                let (sx, sy) = p
                                    .screen((x - pose.tx) / pose.scale, (y - pose.ty) / pose.scale);
                                (sx - x).abs().max((sy - y).abs()) < 5.0
                            })
                });
                if correct {
                    good += 1;
                    previous = result.unwrap();
                } else {
                    eprintln!("miss {map:?} {zone} {dx} {dy} {zoom} got {result:?}");
                    // Give the next transition an accurate starting pose after a miss.
                    previous = pose;
                }
            }
        }
        elapsed.sort();
        eprintln!(
            "motion {map:?}: {good}/{} median={:?} p95={:?}",
            elapsed.len(),
            elapsed[elapsed.len() / 2],
            elapsed[elapsed.len() * 95 / 100]
        );
        assert_eq!(
            good,
            elapsed.len(),
            "{map:?}: lost a position during movement"
        );
    }
}

#[test]
fn reopen_requires_current_terrain_and_no_worker_round_trip() {
    let (width, height) = (1280, 720);
    let mut l = layer();
    let (world, _) = replay(Map::World, 0, 4, 0.99, width, height);
    let (mini, _) = replay(Map::Mini, 0, 4, 2.2, width, height);
    let a = Frame {
        width,
        height,
        pixels: &world,
    };
    let b = Frame {
        width,
        height,
        pixels: &mini,
    };
    let now = Instant::now();
    l.observe(&a, Scene::Unknown, false, now);
    finish(&mut l, &a);
    assert!(l.marks.visible() && !l.marks.mini);
    assert_eq!(l.capture_interval(false), Some(Duration::from_millis(24)));
    assert_eq!(l.capture_interval(true), Some(Duration::from_millis(16)));
    l.observe(&b, Scene::Idle, true, now);
    finish(&mut l, &b);
    assert!(l.marks.mini);
    assert_eq!(l.capture_interval(false), Some(Duration::from_millis(32)));
    for _ in 0..4 {
        let t = Instant::now();
        assert!(l.observe(&a, Scene::Unknown, false, t));
        assert!(!l.marks.mini && !l.marks.points.is_empty());
        eprintln!("reopen World: {:?}", t.elapsed());
        assert!(l.observe(&b, Scene::Idle, true, Instant::now()));
        assert!(l.marks.mini && !l.marks.points.is_empty());
    }
    let (different, _) = replay(Map::World, 4, 30, 0.96, width, height);
    let other = Frame {
        width,
        height,
        pixels: &different,
    };
    l.observe(&other, Scene::Unknown, false, Instant::now());
    assert!(!l.marks.visible(), "stale cached pose was drawn");
    finish(&mut l, &other);
    assert_eq!(l.lock.unwrap().1.zone, 4);
    l.clear();
    assert_eq!(l.capture_interval(false), None);
    assert!(l.hints.iter().all(Option::is_none));
}

#[test]
fn changed_crop_bypasses_retry_cooldown() {
    let (width, height) = (1280, 720);
    let (pixels, _) = replay(Map::World, 0, 4, 0.99, width, height);
    let vp = Viewport::new(Map::World, width, height);
    let frame = Frame {
        width,
        height,
        pixels: &pixels,
    };
    let stamp = Scan::new(&frame, vp).unwrap().stamp();
    let now = Instant::now();
    let mut l = layer();
    l.view = Some(vp);
    l.requested = Some(stamp);
    l.retry_at = Some(now + Duration::from_millis(120));
    assert!(!l.moved(&stamp));
    assert!(l.moved(&stamp.map(|x| !x)));
    l.requested = Some(stamp.map(|x| !x));
    l.observe(&frame, Scene::Unknown, false, now);
    finish(&mut l, &frame);
    assert!(l.marks.visible());
}

#[test]
fn edge_arrow_is_clipped_and_only_shown_for_an_empty_minimap() {
    for (width, height) in [(640, 360), (1920, 1080), (3440, 1440)] {
        let vp = Viewport::new(Map::Mini, width, height);
        let (_, p) = replay(Map::Mini, 0, 4, 5.9, width, height);
        assert!(project(p, vp, height).arrow.is_none());
        for (dx, dy) in [(2000., 0.), (-2000., 0.), (0., 2000.), (0., -2000.)] {
            let pose = Pose {
                tx: p.tx + dx * 10.,
                ty: p.ty + dy * 10.,
                ..p
            };
            let m = project(pose, vp, height);
            let arrow = m.arrow.unwrap();
            assert!(m.points.is_empty());
            assert!(arrow.iter().all(|&(x, y)| vp.contains(x, y, 2)));
            let (x, y) = arrow[1];
            assert!(
                (x - (vp.left + vp.right) / 2) as f32 * dx
                    + (y - (vp.top + vp.bottom) / 2) as f32 * dy
                    > 0.
            );
            assert!(!project(pose, Viewport::new(Map::World, width, height), height).visible());
        }
    }
}

#[test]
fn nearby_minimap_without_waypoints() {
    let (width, height) = (1920, 1080);
    let vp = Viewport::new(Map::Mini, width, height);
    let mut failed = Vec::new();
    for (zone, point) in [4, 22, 6, 32, 30, 11, 15].into_iter().enumerate() {
        let (mut pixels, expected) = replay(Map::Mini, zone, point, 5.91, width, height);
        let (cx, cy) = ((vp.left + vp.right) / 2, (vp.top + vp.bottom) / 2);
        for y in cy - 8..=cy + 8 {
            for x in cx - 8..=cx + 8 {
                if (x - cx).abs() + (y - cy).abs() > 8 {
                    continue;
                }
                let i = (y as usize * width + x as usize) * 4;
                pixels[i..i + 4].copy_from_slice(&[125, 47, 56, 255]);
            }
        }
        let frame = Frame {
            pixels: &pixels,
            width,
            height,
        };
        let actual = Scan::new(&frame, vp).and_then(|s| s.locate(|| false));
        let [x, y] = atlas().zones[zone].points[point];
        let (u, v) = expected.screen(x as f32, y as f32);
        if !actual.is_some_and(|p| {
            let (a, b) = p.screen(x as f32, y as f32);
            p.zone == zone && (u - a).abs().max((v - b).abs()) <= 5.
        }) {
            failed.push((zone, actual));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn replay_mini_and_world_across_seven_zones() {
    let mut failed = Vec::new();
    for (map, width, height, base) in [(Map::World, 1280, 720, 0.69), (Map::Mini, 1920, 1080, 2.0)]
    {
        for (zone, pt) in [4, 22, 6, 32, 30, 11, 15].into_iter().enumerate() {
            let (pixels, expected) = replay(
                map,
                zone,
                pt,
                base * (1. + zone as f32 * 0.1),
                width,
                height,
            );
            let vp = Viewport::new(map, width, height);
            let frame = Frame {
                width,
                height,
                pixels: &pixels,
            };
            let scan = Scan::new(&frame, vp).unwrap();
            let start = Instant::now();
            let actual = scan.locate(|| false);
            let elapsed = start.elapsed();
            let wanted = project(expected, vp, height);
            let visible = actual
                .map(|pose| project(pose, vp, height))
                .unwrap_or_default();
            let correct = actual.is_some_and(|p| p.zone == zone)
                && wanted.points.iter().all(|&(x, y)| {
                    visible
                        .points
                        .iter()
                        .any(|&(u, v)| (x - u).abs().max((y - v).abs()) <= 5)
                });
            eprintln!(
                "{map:?} {zone} {elapsed:?} {} / {} {expected:?} {actual:?}",
                visible.points.len(),
                wanted.points.len()
            );
            if !correct {
                failed.push((map, zone));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn clear_on_occlusion_scene_change_and_disabling() {
    let (width, height) = (1280, 720);
    let (pixels, pose) = replay(Map::World, 0, 4, 0.997, width, height);
    let frame = Frame {
        pixels: &pixels,
        width,
        height,
    };
    let now = Instant::now();
    let mut layer = layer();
    assert!(!layer.observe(&frame, Scene::Unknown, false, now));
    assert!(finish(&mut layer, &frame));
    let vp = Viewport::new(Map::World, width, height);
    assert!(layer
        .marks
        .points
        .iter()
        .all(|&(x, y)| vp.contains(x, y, layer.marks.radius + 3)));
    let moved = Pose {
        tx: pose.tx + 7.,
        ty: pose.ty + 3.,
        ..pose
    };
    let pixels = render(vp, moved, width, height);
    let shifted = Frame {
        pixels: &pixels,
        width,
        height,
    };
    assert!(layer.observe(&shifted, Scene::Unknown, false, now));
    assert!(!layer.marks.points.is_empty());
    assert!(layer.observe(&frame, Scene::Equipment, false, now));
    assert!(layer.marks.points.is_empty());
    assert!(!layer.observe(&frame, Scene::Unknown, false, now));
    assert!(finish(&mut layer, &frame));
    let blank = vec![0; width * height * 4];
    assert!(layer.observe(
        &Frame {
            pixels: &blank,
            width,
            height
        },
        Scene::Unknown,
        false,
        now
    ));
    assert!(layer.marks.points.is_empty());
    assert!(!layer.observe(
        &Frame {
            pixels: &[],
            width,
            height
        },
        Scene::Unknown,
        false,
        now
    ));
    layer.set_options(Options {
        minimap: true,
        world: false,
    });
    assert!(!layer.observe(&frame, Scene::Unknown, false, now));
    assert!(layer.options.minimap);
    assert!(!layer.options.world);
    layer.set_options(Options {
        minimap: false,
        world: false,
    });
    assert!(!layer.options.minimap);
    assert!(!layer.options.world);
}

#[test]
#[ignore = "set D4_HELLWYRM_REPLAY to the local map sample directory"]
fn replay_external_map_samples() {
    let path = std::env::var_os("D4_HELLWYRM_REPLAY").expect("missing sample directory");
    let path = PathBuf::from(path);
    for entry in fs::read_dir(path).unwrap().flatten() {
        let file = entry.path();
        if !matches!(
            file.extension().and_then(|e| e.to_str()),
            Some("webp" | "png" | "jpg")
        ) {
            continue;
        }
        let mut raw = image::open(&file).unwrap().into_rgba8();
        // Small HUD crops are replayed in their original client coordinates separately.
        if raw.height() < 360 {
            continue;
        }
        for pixel in raw.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let (width, height) = (raw.width() as usize, raw.height() as usize);
        let frame = Frame {
            pixels: raw.as_raw(),
            width,
            height,
        };
        let mini = file
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("mini");
        let mut layer = layer();
        let start = Instant::now();
        let class = crate::character_class::ClassFrame::new(frame.pixels, width, height).unwrap();
        let scene = crate::scene::classify(&frame, class);
        let hud = scene == Scene::Idle && class.hud_center().is_some();
        let live = matches!(
            file.file_name().unwrap().to_str(),
            Some("world-real.jpg" | "mini-real.jpg")
        );
        layer.observe(
            &frame,
            if live { scene } else { Scene::Idle },
            if live { hud } else { mini },
            start,
        );
        eprintln!("{scene:?} hud={hud} posted in {:?}", start.elapsed());
        finish(&mut layer, &frame);
        let name = file.file_name().unwrap().to_string_lossy();
        eprintln!(
            "{name} {:?} {:?} {:?} marks={}",
            start.elapsed(),
            layer.lock,
            layer.marks.zone,
            layer.marks.points.len()
        );
        if matches!(name.as_ref(), "world-real.jpg" | "mini-real.jpg") {
            let (_, pose) = layer.lock.expect("Hawezar terrain should be registered");
            assert_eq!(pose.zone, 1);
            let (x, y) = pose.screen(689., 379.);
            let (wx, wy) = if mini { (652., 22.) } else { (312., 282.) };
            assert!((x - wx).abs().max((y - wy).abs()) < 4.);
            assert_eq!(layer.marks.points.is_empty(), mini);
            assert_eq!(layer.marks.arrow.is_some(), mini);
        }
        if name.ends_with(".webp") && !mini {
            assert!(
                layer
                    .lock
                    .is_some_and(|(_, pose)| (pose.scale - 1.0).abs() < 0.01
                        && pose.tx.abs() < 4.
                        && pose.ty.abs() < 4.),
                "{name}"
            );
        }
        if matches!(
            name.as_ref(),
            "11101.jpg" | "1181.jpg" | "1365.jpg" | "1549.jpg" | "1733.jpg" | "1917.jpg"
        ) {
            assert!(
                layer.marks.points.is_empty(),
                "decoration mistaken for map in {name}"
            );
        }
    }
}
