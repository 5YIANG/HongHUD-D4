//! Motion with a known ground truth, using the pixels of a real fogged preview.
//! Only the playfield moves. Screen UI, pointer and tooltip are screen-fixed.
use super::*;
use crate::desktop_session::Selection;

#[test]
#[ignore = "requires D4_PARAGON_SELECTION, D4_PARAGON_BOARD and D4_PARAGON_PREVIEW captures"]
fn background_solves_match_the_board_and_preview_replay() {
    let path = |key| PathBuf::from(std::env::var_os(key).unwrap());
    let selection: Selection =
        serde_json::from_slice(&std::fs::read(path("D4_PARAGON_SELECTION")).unwrap()).unwrap();
    let build = Arc::new(selection.build);
    let variant = &build.variants[selection.variant];
    let data = Path::new("../../data");
    let mut guide = ParagonGuide::new(data);
    guide.enable_background(build.clone(), selection.variant).unwrap();
    let mut synchronous = ParagonGuide::new(data);
    for key in ["D4_PARAGON_BOARD", "D4_PARAGON_PREVIEW"] {
        let mut img = image::open(path(key)).unwrap().to_rgba8();
        for pixel in img.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let frame = Frame {
            pixels: img.as_raw(),
            width: img.width() as usize,
            height: img.height() as usize,
        };
        let class = crate::ClassFrame::new(frame.pixels, frame.width, frame.height).unwrap();
        let crate::scene::Scene::Paragon(field) = crate::scene::classify(&frame, class) else {
            panic!("expected Paragon in {key}");
        };
        let update = |guide: &mut ParagonGuide| {
            guide.update(&frame, field, &build, variant, true, (640., 420.), false)
        };
        let expected = update(&mut synchronous);
        assert!(!expected.marks.is_empty(), "reference must contain marks for {key}");
        let started = Instant::now();
        let mut view = update(&mut guide);
        let dispatched = started.elapsed();
        assert!(view.marks.is_empty(), "{key} should wait for the worker");
        while view.marks.is_empty() {
            assert!(started.elapsed() < Duration::from_secs(5), "{key}");
            thread::sleep(Duration::from_millis(3));
            guide.poll_background();
            if guide.needs_update() {
                view = update(&mut guide);
            }
        }
        assert!(view == expected, "{key} should match the synchronous pose");
        println!(
            "{key}: marks={} caller_ms={:.2} delivery_ms={:.2}",
            view.marks.len(), dispatched.as_secs_f64() * 1000.0, started.elapsed().as_secs_f64() * 1000.0
        );
    }
    crate::telemetry::flush();
}

// Optional diagnostics contain the exact visible mark coordinates from the overlay.
fn export_frame(name: &str, frame: &Frame<'_>, view: &ParagonView) {
    let Some(path) = std::env::var_os("D4_PARAGON_REPLAY_OUT").map(PathBuf::from) else {
        return;
    };
    let marks: Vec<_> = view
        .visible_marks(frame.width as i32, frame.height as i32)
        .map(|(m, (x, y))| (x, y, m.pitch, format!("{:?}", m.kind)))
        .collect();
    std::fs::write(
        path.join(format!("{name}.json")),
        serde_json::to_vec(&marks).unwrap(),
    )
    .unwrap();
    let rgb: Vec<_> = frame
        .pixels
        .chunks_exact(4)
        .flat_map(|p| [p[2], p[1], p[0]])
        .collect();
    image::save_buffer(
        path.join(format!("{name}.jpg")),
        &rgb,
        frame.width as u32,
        frame.height as u32,
        image::ColorType::Rgb8,
    )
    .unwrap();
}

#[test]
#[ignore = "requires D4_PARAGON_SELECTION and D4_PARAGON_PANNED (25BM fogged preview at 2560x1440)"]
fn drag_fogged_preview() {
    let path = |key| PathBuf::from(std::env::var_os(key).unwrap());
    let selection: Selection =
        serde_json::from_slice(&std::fs::read(path("D4_PARAGON_SELECTION")).unwrap()).unwrap();
    let build = &selection.build;
    let variant = &build.variants[selection.variant];
    let mut img = image::open(path("D4_PARAGON_PANNED")).unwrap().to_rgba8();
    for p in img.pixels_mut() {
        p.0.swap(0, 2);
    }
    let (w, h) = (img.width() as usize, img.height() as usize);
    assert_eq!((w, h), (2560, 1440));
    let original = img.as_raw();
    let source = Frame {
        pixels: original,
        width: w,
        height: h,
    };
    let mut guide = ParagonGuide::new(Path::new("../../data"));
    let mut reference = Vec::new();
    let mut worst = [0.0f32; 3];
    let mut dropped = 0;
    let mut elapsed = Vec::new();
    let mut first_recovery = None;
    // Hold still under changing light, pan, reverse, crop, lose all evidence, recover.
    for (i, (dx, dy)) in [
        (0, 0),
        (0, 0),
        (0, 0),
        (0, 0),
        (7, -4),
        (19, -13),
        (40, -24),
        (75, -41),
        (126, -67),
        (180, -95),
        (236, -125),
        (310, -160),
        (398, -201),
        (480, -238),
        (440, -210),
        (385, -176),
        (331, -153),
        (300, -140),
        (300, -140),
        (275, -130),
        (244, -118),
        (188, -86),
        (120, -55),
        (60, -29),
        (0, 0),
    ]
    .into_iter()
    .enumerate()
    {
        let mut pixels = original.clone();
        if i > 0 {
            for y in 100..1360i32 {
                for x in 14..2545i32 {
                    if preview_title_covers(&source, x as f32, y as f32) {
                        continue;
                    }
                    let (sx, sy) = (x - dx, y - dy);
                    let dest = (y as usize * w + x as usize) * 4;
                    let fog = 8 + ((x / 85 + y / 79 + i as i32 * 3).rem_euclid(34) - 17).abs();
                    let sample = (14..2545).contains(&sx)
                        && (100..1360).contains(&sy)
                        && i != 18
                        && !preview_title_covers(&source, sx as f32, sy as f32);
                    for c in 0..3 {
                        pixels[dest + c] = if sample {
                            let v = original[(sy as usize * w + sx as usize) * 4 + c] as i32;
                            ((v * (75 + (i as i32 % 5) * 4)) / 100 + fog).min(255) as u8
                        } else {
                            20
                        };
                    }
                }
            }
        }
        let card = (6..=16).contains(&i);
        if card {
            for y in 360..790usize {
                for x in 1150..1750usize {
                    let p = (y * w + x) * 4;
                    let v = if x < 1156 || x >= 1744 { 95 } else { 36 };
                    pixels[p..p + 3].fill(v);
                }
            }
        }
        let cursor = if card {
            (1760., 580.)
        } else {
            (900. + (i % 4) as f32 * 12., 800.)
        };
        // Pointer motion is independent of both the board and the tooltip.
        for row in 0..22 {
            for col in 0..=row / 2 {
                let off = ((cursor.1 as usize + row) * w + cursor.0 as usize + col) * 4;
                pixels[off..off + 3].fill(if col == 0 || col == row / 2 { 10 } else { 220 });
            }
        }
        let frame = Frame {
            pixels: &pixels,
            width: w,
            height: h,
        };
        let field = ParagonGuide::modal_field(&frame).unwrap();
        let now = Instant::now();
        let view = guide.update(
            &frame,
            field,
            build,
            variant,
            true,
            cursor,
            (4..=21).contains(&i),
        );
        elapsed.push(now.elapsed().as_secs_f32() * 1000.);
        export_frame(&format!("drag-{i:02}"), &frame, &view);
        if i == 0 {
            assert_eq!(
                view.marks.len(),
                81,
                "source capture must show 65 child and 16 parent cells"
            );
            reference.extend(view.marks.iter().map(|m| (m.x, m.y, m.kind)));
        }
        if i == 18 {
            assert!(
                view.marks.is_empty(),
                "stale highlights on a fully obscured board"
            );
            continue;
        }
        if card {
            assert!(
                view.hover_rect.is_some() || view.marks.is_empty(),
                "tooltip not detected"
            )
        }
        if view.marks.is_empty() {
            dropped += 1;
            continue;
        }
        if i > 18 {
            first_recovery.get_or_insert(i - 18);
        }
        // Test the displayed coordinates of every still-visible reference node.
        // Ignore nodes near the card perimeter, where the label can also be clipped.
        let visible: Vec<_> = view.visible_marks(w as i32, h as i32).collect();
        if card {
            assert!(visible
                .iter()
                .all(|(_, (x, y))| !(1150.0..1750.0).contains(x) || !(360.0..790.0).contains(y)));
        }
        let mut checked = [0; 2];
        for &(x, y, kind) in &reference {
            let (tx, ty) = (x + dx as f32, y + dy as f32);
            if !preview_field(&frame).covers(tx, ty, &frame)
                || preview_title_covers(&frame, tx, ty)
                || (card && (1040.0..1860.0).contains(&tx) && (270.0..880.0).contains(&ty))
            {
                continue;
            }
            let err = visible
                .iter()
                .filter(|(m, _)| m.kind == kind)
                .map(|(_, (cx, cy))| (cx - tx).hypot(cy - ty))
                .fold(f32::INFINITY, f32::min);
            assert!(
                err <= 3.0,
                "frame {i}: missing reference node ({tx},{ty}), error {err}"
            );
            checked[usize::from(y > 1005.)] += 1;
        }
        assert!(
            checked.iter().all(|&n| n > 0),
            "frame {i} must check both boards"
        );
        // Also check the internal pose at both seam gates when the card hides them.
        for &(_, sy) in &[(1251., 981.), (1251., 1026.)] {
            let base = reference
                .iter()
                .find(|(x, y, k)| {
                    (*x - 1251.).abs() < 6.
                        && (*y - sy).abs() < 6.
                        && *k == super::super::MarkKind::Gate
                })
                .unwrap();
            let (tx, ty) = (base.0 + dx as f32, base.1 + dy as f32);
            let error = view
                .marks
                .iter()
                .filter(|m| m.kind == base.2)
                .map(|m| (m.x - tx).hypot(m.y - ty))
                .fold(f32::INFINITY, f32::min);
            let bucket = if i <= 3 {
                0
            } else if i <= 18 {
                1
            } else {
                2
            };
            worst[bucket] = worst[bucket].max(error);
        }
    }
    elapsed.sort_by(f32::total_cmp);
    println!("capture processing median={:.2}ms p95={:.2}ms; max relative gate error stationary/drag/recovery={worst:?}px; missing frames={dropped}; recovery={first_recovery:?}",elapsed[elapsed.len()/2],elapsed[elapsed.len()*95/100]);
    assert_eq!(dropped, 0);
    assert!(worst.iter().all(|&e| e <= 3.0));
    assert_eq!(first_recovery, Some(1));
}

#[test]
#[ignore = "requires D4_PARAGON_SELECTION, D4_PARAGON_PREVIEW and D4_PARAGON_PANNED, the two 2560x1440 Blood Rage captures"]
fn preview_pan_between_game_captures() {
    let path = |key| PathBuf::from(std::env::var_os(key).unwrap());
    let selection: Selection =
        serde_json::from_slice(&std::fs::read(path("D4_PARAGON_SELECTION")).unwrap()).unwrap();
    let build = &selection.build;
    let variant = &build.variants[selection.variant];
    let mut guide = ParagonGuide::new(Path::new("../../data"));
    // Start on the more exposed parent, then jump to the other real screenshot.
    for (key, center) in [
        ("D4_PARAGON_PANNED", (1251., 981.)),
        ("D4_PARAGON_PREVIEW", (1273., 1162.)),
        ("D4_PARAGON_PANNED", (1251., 981.)),
    ] {
        let mut img = image::open(path(key)).unwrap().to_rgba8();
        for p in img.pixels_mut() {
            p.0.swap(0, 2);
        }
        let frame = Frame {
            pixels: img.as_raw(),
            width: 2560,
            height: 1440,
        };
        let field = ParagonGuide::modal_field(&frame).unwrap();
        let view = guide.update(&frame, field, build, variant, true, center, true);
        export_frame(key, &frame, &view);
        // Centers of the two gate diamonds read independently from the screenshots.
        for y in [center.1, center.1 + 45.] {
            let error = view
                .visible_marks(2560, 1440)
                .filter(|(m, _)| m.kind == super::super::MarkKind::Gate)
                .map(|(_, (cx, cy))| (cx - center.0).hypot(cy - y))
                .fold(f32::INFINITY, f32::min);
            assert!(error <= 3.0, "{key} gate y={y} offset {error}");
            println!("{key} gate y={y} offset {error:.2}px");
        }
    }
    // Rotate just the preview board by 90 degrees while the parent remains fixed.
    let mut img = image::open(path("D4_PARAGON_PREVIEW")).unwrap().to_rgba8();
    for p in img.pixels_mut() {
        p.0.swap(0, 2);
    }
    let mut rotated = img.clone();
    for y in 242..1183 {
        for x in 803..1744 {
            let source = img.get_pixel(803 + y - 242, 242 + 1743 - x);
            rotated.put_pixel(x, y, *source);
        }
    }
    for (n, pixels) in [img.as_raw(), rotated.as_raw()].into_iter().enumerate() {
        let frame = Frame {
            pixels,
            width: 2560,
            height: 1440,
        };
        let field = ParagonGuide::modal_field(&frame).unwrap();
        let v = guide.update(&frame, field, build, variant, true, (500., 800.), false);
        assert_eq!(
            v.marks.iter().any(|m| m.y < 1183.),
            n == 0,
            "stale child marks after rotation"
        );
    }
}
