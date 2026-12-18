//! Measure cold highlight latency on a fixed, manually identified in-game square.
//! Arguments: private A/B session directory, native x and y, bezel half-width, repetitions.
//! On a 2560 × 1440 desktop, append panel or full to audit newly drawn squares in the
//! visible tree. Append negative on a decoy scene where no build skill should be drawn.
use serde_json::Value;
use std::{
    fs,
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::HWND,
    Graphics::Gdi::*,
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

fn game_in_front() -> bool {
    let mut name = [0u16; 128];
    let n = unsafe { GetWindowTextW(GetForegroundWindow(), &mut name) };
    matches!(
        String::from_utf16_lossy(&name[..n as usize]).as_str(),
        "Diablo IV" | "暗黑破坏神IV"
    )
}

fn select(dir: &Path, visible: bool) -> std::io::Result<()> {
    let path = dir.join("selection.json");
    let mut val: Value = serde_json::from_slice(&fs::read(&path)?)?;
    val["visible"] = visible.into();
    let temp = dir.join("probe-selection.tmp");
    fs::write(&temp, serde_json::to_vec(&val)?)?;
    fs::rename(temp, path)
}

fn inactive(dir: &Path) -> bool {
    fs::read(dir.join("status.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .is_some_and(|s| s["visible"] == false && s["game_class"] == "Barbarian")
}

// Find long gold strokes on all four sides. Only count pixels which changed
// since the clean reference to exclude native gold borders and the icon art.
struct Screen<'a> {
    frame: &'a [u8],
    clean: &'a [u8],
    width: i32,
    height: i32,
}

impl Screen<'_> {
    fn gold(&self, x: i32, y: i32) -> bool {
        let i = ((y * self.width + x) * 4) as usize;
        let (b, g, r) = (self.frame[i], self.frame[i + 1], self.frame[i + 2]);
        r > 190
            && g > 145
            && b < 125
            && r.saturating_sub(b) > 110
            && r.abs_diff(self.clean[i + 2]) > 35
    }

    fn square(&self, x: i32, y: i32, radius: i32) -> Option<(f32, f32)> {
        let margin = radius + 14;
        if x < margin || y < margin || x + margin >= self.width || y + margin >= self.height {
            return None;
        }
        let side = |axis: bool, sign: i32| {
            (radius - 14..=radius + 14)
                .map(|d| {
                    let line = if axis { x } else { y } + sign * d;
                    let votes = (-radius / 2..=radius / 2)
                        .filter(|&t| {
                            if axis {
                                self.gold(line, y + t)
                            } else {
                                self.gold(x + t, line)
                            }
                        })
                        .count();
                    (votes, line)
                })
                .max()
                .filter(|(v, _)| *v as i32 > radius / 2)
                .map(|(_, p)| p)
        };
        let (l, r, t, b) = (
            side(true, -1)?,
            side(true, 1)?,
            side(false, -1)?,
            side(false, 1)?,
        );
        Some(((l + r) as f32 / 2.0, (t + b) as f32 / 2.0))
    }

    // Look for the top or bottom stroke of a new square, then require all four
    // sides. Labels, circular upgrade markers and diagonal strokes cannot pass.
    fn misplaced(&self, target: (i32, i32), radius: i32, negative: bool) -> Option<(f32, f32)> {
        for y in 0..self.height {
            let mut x = 0;
            while x < self.width {
                if !self.gold(x, y) {
                    x += 3;
                    continue;
                }
                let start = x;
                while x < self.width && self.gold(x, y) {
                    x += 1;
                }
                if !(2 * radius - 30..=2 * radius + 30).contains(&(x - start)) {
                    continue;
                }
                let cx = (start + x) / 2;
                for cy in [y - radius, y + radius] {
                    if !negative && (cx - target.0).abs() <= 6 && (cy - target.1).abs() <= 6 {
                        continue;
                    }
                    if let Some((a, b)) = self.square(cx, cy, radius) {
                        if negative || (a - target.0 as f32).hypot(b - target.1 as f32) > 10.0 {
                            return Some((a, b));
                        }
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::Screen;

    #[test]
    fn audit_distinguishes_target_from_stray_square() {
        let (width, height, radius) = (600, 320, 52);
        let clean = vec![0; (width * height * 4) as usize];
        let mut frame = clean.clone();
        let square = |pixels: &mut [u8], cx: i32, cy: i32| {
            for y in cy - radius..=cy + radius {
                for x in cx - radius..=cx + radius {
                    if (x - cx).abs().max((y - cy).abs()) >= radius - 2 {
                        let i = ((y * width + x) * 4) as usize;
                        pixels[i..i + 3].copy_from_slice(&[50, 200, 240]);
                    }
                }
            }
        };
        let target = (140, 130);
        square(&mut frame, target.0, target.1);
        let screen = Screen {
            frame: &frame,
            clean: &clean,
            width,
            height,
        };
        assert!(screen.square(target.0, target.1, radius).is_some());
        assert!(screen.misplaced(target, radius, false).is_none());
        assert!(screen.misplaced(target, radius, true).is_some());
        square(&mut frame, 420, 200);
        let screen = Screen {
            frame: &frame,
            clean: &clean,
            width,
            height,
        };
        let (x, y) = screen.misplaced(target, radius, false).unwrap();
        assert!((x - 420.0).hypot(y - 200.0) < 4.0);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    let [_, dir, x, y, radius, trials, options @ ..] = args.as_slice() else {
        return Err("expected session x y radius repetitions".into());
    };
    let dir = Path::new(dir);
    let (x, y, radius, trials) = (
        x.parse::<i32>()?,
        y.parse::<i32>()?,
        radius.parse::<i32>()?,
        trials.parse::<usize>()?,
    );
    if !(20..=140).contains(&radius) {
        return Err("unsupported radius".into());
    }
    let size = 2 * (radius + 20);
    let region = options.first().map(String::as_str);
    let negative = options.get(1).is_some_and(|s| s == "negative");
    let (left, top, width, height) = match region {
        Some("panel") => (1644, 100, 916, 1250),
        Some("full") => (0, 95, 2560, 1265),
        None => (x - size / 2, y - size / 2, size, size),
        _ => return Err("expected panel or full".into()),
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let dc = GetDC(HWND::default());
        let mem = CreateCompatibleDC(dc);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let old = SelectObject(mem, bmp);
        let grab = || -> windows::core::Result<Vec<u8>> {
            BitBlt(
                mem,
                0,
                0,
                width,
                height,
                dc,
                left,
                top,
                SRCCOPY | CAPTUREBLT,
            )?;
            let _ = GdiFlush();
            Ok(
                std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize)
                    .to_vec(),
            )
        };
        for i in 1..=trials {
            if !game_in_front() {
                return Err("game not foreground".into());
            }
            select(dir, false)?;
            let wait = Instant::now();
            while !inactive(dir) {
                if wait.elapsed() > Duration::from_secs(3) {
                    return Err("engine did not reset or class unconfirmed".into());
                }
                sleep(Duration::from_millis(10));
            }
            sleep(Duration::from_millis(240));
            let clean = grab()?;
            let start = Instant::now();
            select(dir, true)?;
            let mut result = None;
            let mut wrong = None;
            let mut frames = 0;
            let mut longest_gap = 0;
            let mut previous = start;
            while start.elapsed() < Duration::from_millis(2500) {
                if !game_in_front() {
                    return Err("game lost focus".into());
                }
                let pixels = grab()?;
                let now = Instant::now();
                longest_gap = longest_gap.max(now.duration_since(previous).as_millis());
                previous = now;
                let screen = Screen {
                    frame: &pixels,
                    clean: &clean,
                    width,
                    height,
                };
                if result.is_none() && !negative {
                    if let Some((a, b)) = screen.square(x - left, y - top, radius) {
                        let (dx, dy) = (a - (x - left) as f32, b - (y - top) as f32);
                        if dx.hypot(dy) <= 10.0 {
                            result = Some((now.duration_since(start).as_millis(), dx, dy));
                        }
                    }
                }
                frames += 1;
                if region.is_some() && wrong.is_none() {
                    wrong = screen
                        .misplaced((x - left, y - top), radius, negative)
                        .map(|(a, b)| (a + left as f32, b + top as f32));
                }
                if result.is_some_and(|(ms, _, _)| {
                    region.is_none() || start.elapsed().as_millis() >= ms + 400
                }) {
                    break;
                }
                sleep(Duration::from_millis(6));
            }
            let status: Value = serde_json::from_slice(&fs::read(dir.join("status.json"))?)?;
            let timing = match result {
                Some((ms, dx, dy)) => format!("{ms},{dx},{dy}"),
                None => "timeout,,".to_owned(),
            };
            if region.is_some() {
                let loc = wrong
                    .map(|(a, b)| format!("{a},{b}"))
                    .unwrap_or_else(|| ",".to_owned());
                println!(
                    "{i},{timing},{},{},{loc},{frames},{longest_gap}",
                    status["state"],
                    wrong.is_some()
                );
            } else {
                println!("{i},{timing},{}", status["state"]);
            }
        }
        select(dir, false)?;
        SelectObject(mem, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem);
        ReleaseDC(HWND::default(), dc);
    }
    Ok(())
}
