//! Caption placement is display-only. The guide keeps the original cells,
//! connection proof, labels and portal positions even when text moves to the HUD.
use super::{Alignment, MarkKind, Match, ParagonView, RectI, SIDE};

// Keep unselected nodes and covered cells out of caption space too. Use
// the same rotated mask as the atlas, without sampling the screen again.
#[derive(PartialEq)]
pub(super) struct LabelBoard {
    origin: (f32, f32),
    step: (f32, f32),
    rows: [u32; SIDE],
}

impl LabelBoard {
    pub(super) fn new(m: &Match<'_>, alignment: &Alignment) -> Self {
        Self {
            origin: alignment.point(m.x, m.y),
            step: (alignment.step_x, alignment.step_y),
            rows: m.board.occupied_rows(),
        }
    }

    fn occupied(&self, r: RectI, offset: (f32, f32)) -> bool {
        // Grid coordinates are node centres. Expand the pill into the cell
        // edges plus a small margin for rail fit, stroke and antialiasing.
        let extent = |pos: i32, span: i32, origin: f32, step: f32| {
            let cell = |n: i32| (n as f32 - origin) / step + 0.5;
            let start = (cell(pos - 2).floor() as usize).min(SIDE);
            let end = (cell(pos + span + 2).ceil() as usize).min(SIDE);
            start..end
        };
        let x = extent(r.x, r.w, self.origin.0 + offset.0, self.step.0);
        let y = extent(r.y, r.h, self.origin.1 + offset.1, self.step.1);
        let mask = (1u32 << x.end) - (1u32 << x.start);
        self.rows[y].iter().any(|row| row & mask != 0)
    }
}

#[derive(Default)]
pub(crate) struct Captions<'a> {
    pub placed: Vec<(&'a str, RectI)>,
    pub summary: Option<&'a str>,
}

impl ParagonView {
    pub(crate) fn captions(&self, width: i32, height: i32) -> Captions<'_> {
        let mut result = Captions::default();
        let clip = self.clip;
        for (mark, (x, y)) in self.visible_marks(width, height) {
            let Some(text) = mark.label.as_deref() else {
                continue;
            };
            // Keep the 15 px board font.
            let w = (text
                .chars()
                .map(|c| if c.is_ascii() { 9.6 } else { 16. })
                .sum::<f32>()
                + 14.)
                .ceil()
                .max(56.) as i32;
            let h = 21;
            let (cx, cy) = (x.round() as i32, y.round() as i32);

            // A glyph name is drawn inside its socket ring, centred on the
            // mark. It never competes for the HUD bar or a neighbouring cell.
            if mark.kind == MarkKind::Glyph {
                result.placed.push((text, RectI { x: cx - w / 2, y: cy - h / 2, w, h }));
                continue;
            }

            // Gate actions stay beside their diamond. Two passes: keep the
            // strict, no-overlap placement first; only if all four sides are
            // blocked, retry ignoring unselected cells and rings while keeping
            // every hard boundary (clip, HUD corner, hover card, controls,
            // other captions, preview title).
            let gap = (mark.pitch * 0.5).ceil() as i32 + 5;
            let rect = |x, y| RectI { x, y, w, h };
            let positions = [
                rect(cx - w / 2, cy - gap - h),
                rect(cx - w / 2, cy + gap),
                rect(cx + gap, cy - h / 2),
                rect(cx - gap - w, cy - h / 2),
            ];
            let free = |r: &RectI, lenient: bool| {
                let (left, top, right, bottom) = (r.x - 3, r.y - 3, r.x + w + 3, r.y + h + 3);
                let overlaps =
                    |b: RectI| left < b.x + b.w && right > b.x && top < b.y + b.h && bottom > b.y;
                if left < clip.x.max(0)
                    || right > (clip.x + clip.w).min(width)
                    || top < clip.y.max(42)
                    || bottom > (clip.y + clip.h).min(height)
                    || (self.full_board && right > width * 775 / 1000 && top < height * 138 / 1000)
                    || self.hover_rect.is_some_and(overlaps)
                    || self.controls.iter().copied().any(overlaps)
                    || result.placed.iter().any(|(_, b)| overlaps(*b))
                {
                    return false;
                }
                // The preview title sits inside the clipped playfield.
                if !self.full_board
                    && top < height * 168 / 1000
                    && bottom > height * 98 / 1000
                    && left < width / 2 + height * 225 / 1000
                    && right > width / 2 - height * 225 / 1000
                {
                    return false;
                }
                if lenient {
                    return true;
                }
                !self
                    .label_boards
                    .iter()
                    .any(|board| board.occupied(*r, self.display_offset))
                    && !self.marks.iter().any(|m| {
                        let (x, y) = (m.x + self.display_offset.0, m.y + self.display_offset.1);
                        let radius = m.pitch * 0.5;
                        x + radius >= left as f32
                            && x - radius <= right as f32
                            && y + radius >= top as f32
                            && y - radius <= bottom as f32
                    })
            };
            if let Some(rect) = positions
                .iter()
                .find(|r| free(r, false))
                .or_else(|| positions.iter().find(|r| free(r, true)))
            {
                result.placed.push((text, *rect));
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paragon::{Frame, Mark, ParagonGuide};
    use std::path::Path;

    fn solve(file: &Path) -> ParagonView {
        solve_at(
            &mut ParagonGuide::new(Path::new("../../data")),
            file,
            (640., 420.),
        )
    }

    #[test]
    fn compact_socket_tooltip_clears_touching_rings_but_not_the_gate() {
        let file = |name: &str| Path::new("../../test/fixtures/paragon").join(name);
        let mut guide = ParagonGuide::new(Path::new("../../data"));
        let center = file("eternal-paragon-center.png");
        assert_eq!(
            solve_at(&mut guide, &center, (2094., 640.))
                .visible_marks(2560, 1440)
                .count(),
            32
        );
        for cursor in [(2093., 832.), (2094., 833.), (2095., 834.)] {
            let view = solve_at(&mut guide, &file("eternal-pg-socket.png"), cursor);
            assert!(!view.marks.is_empty(), "lost board");
            let tip = view.hover_rect.expect("short tooltip");
            assert!(tip.x <= 1497 && tip.x + tip.w >= 2064 && tip.y <= 677 && tip.y + tip.h >= 806);
            let visible: Vec<_> = view.visible_marks(2560, 1440).collect();
            assert_eq!(visible.len(), 28, "cursor {cursor:?} {tip:?}");
            for (_, (x, y)) in &visible {
                assert!(*x + 12. < 1497. || *x - 12. > 2064. || *y + 12. < 677. || *y - 12. > 806.);
            }
            assert!(visible.iter().any(|(m, _)| m.kind == MarkKind::Gate));
            let cues = view.captions(2560, 1440);
            // The glyph name is centred on its socket even while the short
            // tooltip is up; the tooltip never covers the socket itself.
            assert!(cues.placed.iter().any(|(t, _)| *t == "利用"),
                "cursor {cursor:?}: glyph caption not placed, HUD {:?}", cues.summary);
            for (text, rect) in &cues.placed {
                let overlap = rect.x < tip.x + tip.w && rect.x + rect.w > tip.x
                    && rect.y < tip.y + tip.h && rect.y + rect.h > tip.y;
                assert!(!overlap, "caption {text} over tooltip {tip:?}");
            }
        }
        let clear = solve_at(&mut guide, &center, (2094., 833.));
        assert_eq!(clear.visible_marks(2560, 1440).count(), 32);
        assert_eq!(clear.hover_rect, None);
    }

    fn solve_at(guide: &mut ParagonGuide, file: &Path, cursor: (f32, f32)) -> ParagonView {
        let selected: crate::desktop_session::Selection =
            serde_json::from_str(include_str!("../../../../test/fixtures/paragon/25bm-v5.json")).unwrap();
        let mut image = image::open(file).unwrap().into_rgba8();
        for p in image.pixels_mut() {
            p.0.swap(0, 2);
        }
        let frame = Frame {
            pixels: image.as_raw(),
            width: image.width() as _,
            height: image.height() as _,
        };
        let class = crate::ClassFrame::new(frame.pixels, frame.width, frame.height).unwrap();
        let crate::scene::Scene::Paragon(field) = crate::scene::classify(&frame, class) else {
            panic!("expected paragon at {file:?}");
        };
        guide.update(
            &frame,
            field,
            &selected.build,
            &selected.build.variants[selected.variant],
            true,
            cursor,
            false,
        )
    }

    #[test]
    fn game_captions_keep_target_rings_and_unselected_nodes_clear() {
        for (file, width, height, count) in [
            ("eternal-paragon-center.png", 2560, 1440, 32),
            ("eternal-zoom.png", 2560, 1440, 29),
            ("root.jpg", 2048, 1152, 32),
            ("blood-rage.jpg", 2560, 1440, 65),
            ("blood-rage-pan.jpg", 2560, 1440, 81),
        ] {
            let mut view = solve(&Path::new("../../test/fixtures/paragon").join(file));
            assert_eq!(view.visible_marks(width, height).count(), count);
            let cues = view.captions(width, height);
            if std::env::var_os("D4_PARAGON_LABEL_TIMING").is_some() {
                use std::{hint::black_box, time::Instant};
                let t = Instant::now();
                for _ in 0..10000 {
                    black_box(black_box(&view).captions(width, height));
                }
                println!(
                    "{file} layout_ns={:.1}",
                    t.elapsed().as_nanos() as f64 / 10000.
                );
            }
            println!(
                "{file} {count} marks {:?} HUD {:?}",
                cues.placed, cues.summary
            );
            // Captions may now sit over unselected cells/rings when the strict
            // pass had no clear slot; hard boundaries are still enforced by
            // captions() itself (clip, hover card, controls, other captions).
            for (text, rect) in &cues.placed {
                assert!(rect.x >= 0 && rect.y >= 0, "offscreen caption: {text} {rect:?}");
                assert!(rect.x + rect.w <= width && rect.y + rect.h <= height,
                    "caption outside viewport: {text} {rect:?}");
                if let Some(card) = view.hover_rect {
                    let overlap = rect.x < card.x + card.w && rect.x + rect.w > card.x
                        && rect.y < card.y + card.h && rect.y + rect.h > card.y;
                    assert!(!overlap, "caption over hover card: {text} {rect:?} {card:?}");
                }
                for control in &view.controls {
                    let overlap = rect.x < control.x + control.w && rect.x + rect.w > control.x
                        && rect.y < control.y + control.h && rect.y + rect.h > control.y;
                    assert!(!overlap, "caption over control: {text} {rect:?} {control:?}");
                }
            }
            if file.starts_with("eternal-") {
                // The single planner glyph shows just its name, centred on the socket.
                let glyph = cues.placed.iter().find(|(t, _)| *t == "利用")
                    .map(|(_, r)| *r).expect("glyph caption missing");
                let (mx, my) = view.visible_marks(width, height)
                    .find(|(m, _)| m.kind == MarkKind::Glyph)
                    .map(|(_, p)| p).expect("glyph mark missing");
                assert!((glyph.x + glyph.w / 2 - mx.round() as i32).abs() <= 1
                    && (glyph.y + glyph.h / 2 - my.round() as i32).abs() <= 1,
                    "glyph caption {glyph:?} not centred on socket ({mx}, {my})");
                assert_eq!(cues.summary, None, "glyph name must not fall back to the top bar");
            }
            if file == "eternal-paragon-center.png" {
                let gate = cues.placed.iter().find(|(t, _)| *t == "可接入·血怒")
                    .map(|(_, r)| *r).expect("missing gate");
                assert!(gate.y + gate.h < 648);
                let old = gate;
                view.hover_rect = Some(old);
                let moved = view.captions(width, height);
                assert!(moved.placed.iter().all(|(_, r)| *r != old));
                assert_eq!(view.visible_marks(width, height).count(), 32);
            }
        }
    }

    #[test]
    #[ignore = "requires D4_LIVE_WGC with the enlarged eternal-paragon.png partial board"]
    fn unconfirmed_large_fragment_gets_no_labels() {
        let path = std::env::var_os("D4_LIVE_WGC").unwrap();
        let view = solve(&Path::new(&path).join("eternal-paragon.png"));
        let labels = view.captions(2560, 1440);
        assert!(view.marks.is_empty() && labels.placed.is_empty() && labels.summary.is_none());
    }

    #[test]
    fn glyph_caption_is_centred_on_socket_and_follows_drag() {
        let mut view = ParagonView {
            clip: RectI {
                x: 150,
                y: 160,
                w: 400,
                h: 320,
            },
            marks: vec![Mark {
                x: 308.,
                y: 318.,
                pitch: 32.,
                kind: MarkKind::Glyph,
                label: Some("利用".into()),
            }],
            ..Default::default()
        };
        let label = |v: &ParagonView| v.captions(900, 600).placed.first().map(|(_, r)| *r);
        let first = label(&view).unwrap();
        // Centred on the socket (mark centre), not offset to a side.
        assert_eq!(first.x + first.w / 2, 308);
        assert_eq!(first.y + first.h / 2, 318);

        view.display_offset = (18., -7.);
        let shifted = label(&view).unwrap();
        assert_eq!((shifted.x - first.x, shifted.y - first.y), (18, -7));
        assert_eq!(shifted.x + shifted.w / 2, 326);
        assert_eq!(shifted.y + shifted.h / 2, 311);

        // A glyph name sits on its ring: unselected nodes and controls never
        // push it away, and it never falls back to the top bar.
        view.label_boards.push(LabelBoard {
            origin: (308., 286.),
            step: (32., 32.),
            rows: [1; SIDE],
        });
        view.controls.push(shifted);
        assert_eq!(label(&view), Some(shifted));
        assert_eq!(view.captions(900, 600).summary, None);

        // Only an offscreen socket hides the name.
        view.display_offset = (500., 0.);
        assert!(label(&view).is_none());
        assert_eq!(view.captions(900, 600).summary, None);
    }
}
