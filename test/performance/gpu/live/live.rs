
// Private session for two 25BM/5 chest cards. No raw image or OCR text leaves the child.
#[test]
#[ignore = "manual 25BM/5 live capture"]
fn live() {
    let case = manifest().into_iter().find(|c| c.id == "smith").unwrap();
    assert_eq!(case.target.slot, "胸甲");
    send(json!({"ready":true}));
    let mut input = std::io::stdin().lock();
    let mut line = String::new();
    loop {
        line.clear();
        if input.read_line(&mut line).unwrap() == 0 { break; }
        let Request { id, side, crop: [x, y, w, h] } = serde_json::from_str(&line).unwrap();
        assert_eq!(id, case.id);
        assert!(side < 2 && x >= 0 && y >= 0 && w > 0 && h > 0);
        assert!(x + w <= 2560 && y + h <= 1440);
        let crop = RectI { x, y, w, h };
        let mut pixels = vec![0; (w * h * 4) as usize];
        input.read_exact(&mut pixels).unwrap();
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        hash.write(&pixels);
        let (area, size) = crate::native_ocr::resident_detector(crop, 1440, &pixels);
        send(json!({"bgra":format!("{:016x}",hash.finish()),"area":area,"input":size}));
        line.clear();
        input.read_line(&mut line).unwrap();
        let rows: Vec<(String, [i32; 4])> = serde_json::from_str(&line).unwrap();
        let lines = rows.into_iter().map(|(text,[x,y,w,h])| affix::OcrLine {text,x,y,w,h}).collect();
        let start = Instant::now();
        let (view, issue) = affix::resident_finish(side, crop, 1440, pixels, case.target.clone(), lines);
        let elapsed = rounded(start.elapsed().as_secs_f64() * 1000.0);
        let chest = view.as_ref().is_some_and(|v| v.slot == "胸甲");
        let marks: Vec<_> = view.iter().flat_map(|v| &v.rows).map(|r| [r.x,r.y,r.w,r.h]).collect();
        let stats: Vec<_> = view.iter().flat_map(|v| &v.stats).map(|(_,label,_)| label).collect();
        send(json!({"rows":marks,"stats":stats,"chest":chest,"match_ms":elapsed,
                    "issue":issue.map(|i| format!("{i:?}"))}));
    }
}
