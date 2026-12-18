//! Private test process. Input is JSON header, tightly packed BGRA, OCR rows.
//! The production classifier, matcher and the 02 scorer stay in Rust.
use super::*;
use crate::matcher::RectI;
use std::hash::Hasher;
use std::io::{BufRead, Read, Write};

#[derive(Deserialize)]
struct Request {
    id: String,
    side: usize,
    crop: [i32; 4],
}

fn send(value: Value) {
    println!("RESIDENT {}", value);
    std::io::stdout().flush().unwrap();
}

#[test]
#[ignore = "manual static GPU replay"]
fn bridge() {
    let cases = manifest();
    let folder = std::env::var_os("D4_RESIDENT_FRAMES").unwrap();
    let mut frames = std::collections::HashMap::new();
    for c in &cases {
        if frames.contains_key(&c.fixture) {
            continue;
        }
        let image = screenshot(&c.fixture);
        let [width, height] = c.size;
        let pixels = image.as_raw();
        assert_eq!(pixels.len(), width * height * 4);
        let class = ClassFrame::new(pixels, width, height).unwrap();
        let frame = paragon::Frame { pixels, width, height };
        assert_eq!(scene::classify(&frame, class), Scene::Equipment);
        let path = Path::new(&folder).join(format!("{}.bgra", c.fixture));
        std::fs::write(path, pixels).unwrap();
        frames.insert(c.fixture.clone(), image);
    }
    send(json!({"ready":frames.len()}));

    let mut input = std::io::stdin().lock();
    let mut line = String::new();
    loop {
        line.clear();
        if input.read_line(&mut line).unwrap() == 0 {
            break;
        }
        let Request { id, side, crop: [x, y, w, h] } = serde_json::from_str(&line).unwrap();
        let case = cases.iter().find(|c| c.id == id).unwrap();
        let [width, height] = case.size;
        let card = &case.cards[side];
        assert!(x >= 0 && y >= 0 && w > 0 && h > 0);
        assert!(x + w <= width as i32 && y + h <= height as i32);
        let crop = RectI { x, y, w, h };
        let mut pixels = vec![0; (w * h * 4) as usize];
        input.read_exact(&mut pixels).unwrap();

        // Check every returned channel against the original decoded fixture.
        let source = frames[&case.fixture].as_raw();
        for (row, bytes) in pixels.chunks_exact(w as usize * 4).enumerate() {
            let start = ((y as usize + row) * width + x as usize) * 4;
            assert!(bytes == &source[start..start + bytes.len()], "readback mismatch");
        }
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        hash.write(&pixels);
        let (area, size) = crate::native_ocr::resident_detector(crop, height, &pixels);
        send(json!({"bgra":format!("{:016x}",hash.finish()), "area":area, "input":size}));

        line.clear();
        input.read_line(&mut line).unwrap();
        let rows: Vec<(String, [i32; 4])> = serde_json::from_str(&line).unwrap();
        let lines = rows.into_iter().map(|(text, [lx, ly, lw, lh])| {
            assert!(lx >= 0 && ly >= 0 && lw > 0 && lh > 0 && lx + lw <= w && ly + lh <= h);
            affix::OcrLine { text, x: lx, y: ly, w: lw, h: lh }
        }).collect();
        let target = case.target.clone();
        let start = Instant::now();
        let (view, issue) = affix::resident_finish(side, crop, height, pixels, target, lines);
        let elapsed = rounded(start.elapsed().as_secs_f64() * 1000.0);
        let mut score = Observation::default();
        score.observe(view.as_ref(), card, &case.target.slot, elapsed);
        let miss: Vec<_> = card.rows.iter().map(|r| r.0).filter(|y| !score.matched.contains(y)).collect();
        let marks: Vec<_> = view.iter().flat_map(|v| &v.rows).map(|r| [r.x, r.y, r.w, r.h]).collect();
        send(json!({"rows":marks, "issue":issue.map(|i| format!("{i:?}")),
            "miss_y":miss, "extra":score.extra, "match_ms":elapsed}));
    }
}
