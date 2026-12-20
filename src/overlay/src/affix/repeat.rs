#[cfg(test)]
mod tests;

use super::{CardTrack, OcrLine, RectI};
use std::collections::VecDeque;

// Session-local, focused bag card only. Never retain a translated view or
// a target decision. A hit goes through finish_scan with today's targets.
#[derive(Default)]
pub(super) struct History(VecDeque<Entry>);

struct Entry {
    cell: (i32, i32),
    crop: RectI,
    region: RectI,
    pixels: Vec<u8>,
    lines: Vec<OcrLine>,
}

impl History {
    pub(super) fn remember(
        &mut self,
        cell: (i32, i32),
        crop: RectI,
        mut lines: Vec<OcrLine>,
        pixels: &[u8],
        track: &CardTrack,
    ) {
        self.0.retain(|entry| entry.cell != cell);
        let (Some(cache), Some(view)) = (&track.cached, track.active()) else { return };
        if track.issue.is_some() || !view.complete || !view.has_affix_body
            || cache.offset != (0, 0) || !same_rails(cache.bounds, crop) || crop.w <= 0
        {
            return;
        }
        // The locator includes animated scenery above the title and a
        // narrow rim below the footer. The left padding can also include the
        // animated comparison. Keep a gutter before the leftmost glyph,
        // including empty rows, icons, signs and colored change lines.
        let top = (view.title_rect.y - crop.y - 8).max(0);
        let bottom = lines.iter().map(|l| l.y + l.h).max().unwrap_or(0).max(crop.h - 16);
        lines.retain(|line| line.y >= top);
        if lines.is_empty() || bottom > crop.h
            || bottom <= top || pixels.len() != crop.w as usize * crop.h as usize * 4
        {
            return;
        }
        // The side rails can include the neighboring card or animated world.
        // Never cut into a retained OCR box, even one near a screen edge.
        let left = lines.iter().map(|l| l.x).min().unwrap()
            .min(view.title_rect.x - crop.x - 32).clamp(0, 50);
        let right = lines.iter().map(|l| l.x + l.w).max().unwrap().max(crop.w - 12);
        if right > crop.w || right <= left { return; }
        let region = RectI {
            x: crop.x + left, y: crop.y + top, w: right - left, h: bottom - top,
        };
        let bytes = region.w as usize * region.h as usize * 4;
        if bytes > 3 * 1024 * 1024 { return; }
        let mut body = Vec::with_capacity(bytes);
        for row in rows(pixels, crop, region) { body.extend_from_slice(row); }
        if self.0.len() == 3 { self.0.pop_front(); }
        self.0.push_back(Entry { cell, crop, region, pixels: body, lines });
    }

    pub(super) fn lookup(&self, cell: (i32, i32), crop: RectI, pixels: &[u8]) -> Option<Vec<OcrLine>> {
        let entry = self.0.iter().find(|e| e.cell == cell && same_rails(e.crop, crop))?;
        // The top padding may move as a translucent rail becomes solid.
        // Compare in absolute screen coordinates, then rebase local OCR boxes.
        let dy = entry.crop.y - crop.y;
        let region = entry.region;
        if region.y < crop.y || region.y + region.h > crop.y + crop.h
            || pixels.len() != crop.w as usize * crop.h as usize * 4
        {
            return None;
        }
        // No average error budget. Even one pixel outside the observed
        // compositor noise envelope invalidates the entire candidate.
        let previous = entry.pixels.chunks_exact(region.w as usize * 4);
        if !rows(pixels, crop, region).zip(previous).all(|(a, b)| same_body(a, b)) {
            return None;
        }
        let mut lines = entry.lines.clone();
        for line in &mut lines { line.y += dy; }
        Some(lines)
    }
}

fn rows(pixels: &[u8], crop: RectI, region: RectI) -> impl Iterator<Item = &[u8]> {
    let x = (region.x - crop.x) as usize * 4;
    let y = (region.y - crop.y) as usize;
    pixels.chunks_exact(crop.w as usize * 4).skip(y).take(region.h as usize)
        .map(move |row| &row[x..x + region.w as usize * 4])
}

fn same_rails(a: RectI, b: RectI) -> bool {
    a.x == b.x && a.w == b.w && a.y + a.h == b.y + b.h && a.y.abs_diff(b.y) <= 64
}

fn same_body(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.chunks(256).zip(b.chunks(256)).all(|(a, b)| {
        a.iter().zip(b).fold(0u8, |max, (&x, &y)| max.max(x.abs_diff(y))) <= 3
    })
}
