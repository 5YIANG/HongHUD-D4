use super::{Entry, History, OcrLine, RectI};

const CELL: (i32, i32) = (3, 1);
const WIDTH: usize = 260;
const PITCH: usize = WIDTH * 4;

// A real WGC glove header, plus blank space for a row not covered by the
// original OCR boxes. Seed directly to test identity independently of OCR.
fn glove() -> (History, RectI, Vec<u8>) {
    let mut img = image::open("../../test/fixtures/equipment/horadric-a.png")
        .unwrap()
        .into_rgba8();
    assert_eq!(img.dimensions(), (WIDTH as u32, 156));
    for p in img.pixels_mut() {
        p.0.swap(0, 2);
    }
    let crop = RectI { x: 1420, y: 264, w: WIDTH as i32, h: 240 };
    let mut pixels = img.into_raw();
    pixels.resize(PITCH * crop.h as usize, 32);
    let mut history = History::default();
    let start = 5 * PITCH;
    history.0.push_back(Entry {
        cell: CELL,
        crop,
        region: RectI { y: crop.y + 5, h: 219, ..crop },
        pixels: pixels[start..224 * PITCH].to_vec(),
        lines: vec![OcrLine { text: "836物品强度".into(), x: 24, y: 95, w: 154, h: 31 }],
    });
    assert!(history.lookup(CELL, crop, &pixels).is_some());
    (history, crop, pixels)
}

#[test]
fn repeat_rejects_one_changed_power_digit() {
    let (history, crop, mut pixels) = glove();
    let shifted = RectI { y: crop.y + 4, h: crop.h - 4, ..crop };
    assert_eq!(history.lookup(CELL, shifted, &pixels[4 * PITCH..]).unwrap()[0].y, 91);
    // Replace just the 8 with a copy of the adjacent 3.
    for y in 98..123 {
        let x = y * PITCH + 26 * 4;
        pixels.copy_within(x + 13 * 4..x + 26 * 4, x);
    }
    assert!(history.lookup(CELL, crop, &pixels).is_none());
    // A slight change to the top rail cannot bypass the same rejection.
    let shifted = RectI { y: crop.y + 4, h: crop.h - 4, ..crop };
    assert!(history.lookup(CELL, shifted, &pixels[4 * PITCH..]).is_none());
}

#[test]
fn repeat_rejects_color_only_and_extra_unrecorded_text() {
    let (history, crop, mut pixels) = glove();
    let mut recolored = pixels.clone();
    for y in 98..123 {
        for x in 26..65 {
            let i = y * PITCH + 4 * x;
            if recolored[i + 1] > 120 {
                recolored[i + 2] = 0;
            }
        }
    }
    assert!(history.lookup(CELL, crop, &recolored).is_none());
    pixels.copy_within(95 * PITCH..126 * PITCH, 166 * PITCH);
    assert!(history.lookup(CELL, crop, &pixels).is_none());
}

#[test]
fn repeat_rejects_other_cell_and_truncated_input() {
    let (history, crop, pixels) = glove();
    assert!(history.lookup((4, 1), crop, &pixels).is_none());
    assert!(history.lookup(CELL, crop, &pixels[..120 * PITCH]).is_none());
}
