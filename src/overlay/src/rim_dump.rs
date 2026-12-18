//! Pixel audit for the highlight rims.
//!
//! Enabled with `--rim-dump <dir>`. While the tree is locked it writes the captured
//! game frame, the located bezel of every node, and an upscaled raw crop around each
//! node, so the highlight outline can be checked against the real icon bezel offline.

use crate::matcher::{MatchResult, ViewKind};
use crate::overlay::RimRecord;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct RimDumper {
    dir: PathBuf,
    last: Option<Instant>,
    sequence: u32,
}

impl RimDumper {
    pub fn new(dir: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir.join("crops"))?;
        Ok(Self {
            dir: dir.to_path_buf(),
            last: None,
            sequence: 0,
        })
    }

    /// Dumps at most once per `interval` so a still tree does not flood the disk.
    pub fn maybe_dump(
        &mut self,
        frame: &[u8],
        width: usize,
        height: usize,
        m: &MatchResult,
        records: &[RimRecord],
        interval: Duration,
    ) {
        if !m.locked || records.is_empty() || frame.len() != width * height * 4 {
            return;
        }
        if self.last.is_some_and(|t| t.elapsed() < interval) {
            return;
        }
        self.last = Some(Instant::now());
        self.sequence += 1;
        let tag = format!("{:03}", self.sequence);
        if let Err(e) = self.write(&tag, frame, width, height, m, records) {
            eprintln!("[rim-dump] {e}");
        }
    }

    fn write(
        &self,
        tag: &str,
        frame: &[u8],
        width: usize,
        height: usize,
        m: &MatchResult,
        records: &[RimRecord],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut rgba = vec![0u8; width * height * 4];
        for (src, dst) in frame.chunks_exact(4).zip(rgba.chunks_exact_mut(4)) {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = 255;
        }
        image::save_buffer(
            self.dir.join(format!("frame_{tag}.png")),
            &rgba,
            width as u32,
            height as u32,
            image::ColorType::Rgba8,
        )?;

        let view = match m.view {
            ViewKind::Fullscreen => "fullscreen",
            ViewKind::Panel => "panel",
            ViewKind::None => "none",
        };
        let clip = m
            .clip_rect
            .map(|c| format!("[{},{},{},{}]", c.x, c.y, c.w, c.h))
            .unwrap_or_else(|| "null".into());
        let mut json = format!(
            "{{\"frame\":\"frame_{tag}.png\",\"width\":{width},\"height\":{height},\
             \"scale\":{:.5},\"tx\":{:.4},\"ty\":{:.4},\"view\":\"{view}\",\"clip\":{clip},\"nominal_fallback\":false,\"nodes\":[",
            m.scale, m.tx, m.ty
        );
        for (i, r) in records.iter().enumerate() {
            if i > 0 {
                json.push(',');
            }
            let rim = r
                .rim
                .map(|v| format!("[{:.3},{:.3},{:.3},{:.3}]", v[0], v[1], v[2], v[3]))
                .unwrap_or_else(|| "null".into());
            json.push_str(&format!(
                "{{\"id\":{},\"name\":\"{}\",\"kind\":\"{}\",\"shape\":\"{}\",\"visible\":{},\
                 \"nominal\":[{:.3},{:.3},{:.3}],\"rim\":{rim},\"quality\":{:.3},\"stroke\":{:.3}}}",
                r.id,
                r.name.replace('\\', "\\\\").replace('"', "\\\""),
                r.kind,
                r.shape,
                r.visible,
                r.nominal[0],
                r.nominal[1],
                r.nominal[2],
                r.quality,
                r.stroke
            ));
        }
        json.push_str("]}");
        std::fs::write(self.dir.join(format!("rims_{tag}.json")), json)?;

        for r in records.iter().filter(|r| r.visible) {
            let half = (r.nominal[2] * 2.0).ceil().max(24.0) as i32;
            let cx = r.nominal[0].round() as i32;
            let cy = r.nominal[1].round() as i32;
            let x0 = (cx - half).max(0);
            let y0 = (cy - half).max(0);
            let x1 = (cx + half).min(width as i32);
            let y1 = (cy + half).min(height as i32);
            if x1 - x0 < 8 || y1 - y0 < 8 {
                continue;
            }
            let (cw, ch) = ((x1 - x0) as u32, (y1 - y0) as u32);
            let mut crop = image::RgbaImage::new(cw, ch);
            for y in 0..ch {
                for x in 0..cw {
                    let i = ((y0 as usize + y as usize) * width + x0 as usize + x as usize) * 4;
                    crop.put_pixel(x, y, image::Rgba([rgba[i], rgba[i + 1], rgba[i + 2], 255]));
                }
            }
            let zoom = 6;
            let big = image::imageops::resize(
                &crop,
                cw * zoom,
                ch * zoom,
                image::imageops::FilterType::Nearest,
            );
            big.save(
                self.dir
                    .join("crops")
                    .join(format!("{tag}_{}_{}_{}.png", r.id, r.kind, r.shape)),
            )?;
            crop.save(
                self.dir
                    .join("crops")
                    .join(format!("{tag}_{}_{}_{}_raw.png", r.id, r.kind, r.shape)),
            )?;
        }
        Ok(())
    }
}
