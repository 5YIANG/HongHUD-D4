use super::{Frame, RectI};

// A compact socket tooltip has a warm inner bevel and a separate footer.
// The normal cool rails can each be interrupted for most of its height.
// Check a narrow band next to the cursor for a *pair* of warm rails,
// a flat title area and the metal top and bottom edges, on the same card.
pub(super) fn compact_card(frame: &Frame<'_>, cx: i32, cy: i32) -> Option<RectI> {
    let h = frame.height as i32;
    let w = frame.width as i32;
    let unit = (h / 280).max(2);
    if !(0..h).contains(&cy) {
        return None;
    }
    let y = cy - h * 8 / 100;
    if h < 720 || y < h / 18 || !(0..w).contains(&cx) {
        return None;
    }
    let rail = |x: i32, side: i32| {
        if x < unit || x >= w - unit {
            return false;
        }
        let check = |yy: i32| {
            let (r, g, b) = frame.rgb(x as usize, yy as usize);
            let (a, c, d) = frame.rgb((x + side * unit) as usize, yy as usize);
            g > 44.0 && (r - g).abs() <= 10.0 && (g - b).abs() < 23.0 && g - a.max(c).max(d) > 18.0
        };
        (check(y) || check(y + 1)) && (-3..=6).filter(|i| check(y + i * unit * 2)).count() >= 6
    };
    for dir in [-1, 1] {
        for distance in h / 60..=h / 32 {
            let near = cx + dir * distance;
            if !rail(near, -dir) {
                continue;
            }
            for width in h * 37 / 100..=h * 39 / 100 {
                let far = near + dir * width;
                if !rail(far, dir) {
                    continue;
                }
                let l = near.min(far);
                let row = |j: i32, yy: i32| frame.rgb((l + width * j / 18) as usize, yy as usize).1;
                if (-2..=3)
                    .filter(|i| {
                        (5..=16)
                            .filter(|&j| (23.0..=40.0).contains(&row(j, y + i * unit)))
                            .count()
                            >= 10
                    })
                    .count()
                    < 4
                {
                    continue;
                }
                let edge = |yy: i32| (1..=17).filter(|&j| row(j, yy) >= 49.0).count() >= 13;
                let top = (y - h / 26..=y - h / 50).find(|&yy| edge(yy));
                let bottom = (cy - h / 31..=cy - h / 95).rev().find(|&yy| edge(yy));
                if let (Some(t), Some(b)) = (top, bottom) {
                    if (h * 8 / 100..=h / 10).contains(&(b - t)) {
                        let pad = unit * 3;
                        return Some(RectI {
                            x: l - pad,
                            y: t - unit,
                            w: width + 2 * pad,
                            h: b - t + 2 * unit,
                        });
                    }
                }
            }
        }
    }
    None
}
