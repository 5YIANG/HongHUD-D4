//! Identify a character from the actual action bar, independently of the
//! selected build. This does not establish the contents of the other slots.
use super::{icon_candidate, templates, RimFrame, Template, ICON_SCORE};
use crate::character_class::CharacterClass;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Vote {
    NoIcon,
    Skill(CharacterClass),
    Conflict,
}

struct Catalog {
    items: Vec<Template>,
    owners: HashMap<u32, CharacterClass>,
}

fn catalog() -> Option<&'static Catalog> {
    static CACHE: OnceLock<Option<Catalog>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            use CharacterClass::*;
            let mut items = Vec::new();
            let mut owners = HashMap::new();
            for class in [
                Barbarian,
                Druid,
                Necromancer,
                Rogue,
                Sorcerer,
                Spiritborn,
                Paladin,
                Warlock,
            ] {
                let group = templates(class.id())?;
                if group.is_empty() {
                    return None;
                }
                for t in group {
                    // Do not let identical ids share a score and lose the
                    // runner-up margin. A duplicate bitmap with different ids
                    // cannot win the margin either.
                    if owners.insert(t.icon, class).is_some() {
                        return None;
                    }
                    items.push(Template {
                        icon: t.icon,
                        pixels: t.pixels,
                    });
                }
            }
            Some(Catalog { items, owners })
        })
        .as_ref()
}

#[derive(Default)]
struct Slot {
    surface: (usize, usize),
    pixels: Vec<u8>,
    owner: Option<CharacterClass>,
}

impl Slot {
    fn read(&mut self, frame: &RimFrame<'_>, x: f32, scale: f32) -> Option<CharacterClass> {
        let center = x.round() as usize;
        let green = |x: usize, y: usize| frame.pixels[4 * (y * frame.width + x) + 1];
        // The strokes are a pixel apart. Scaling and rounding the 1440p
        // positions misses them at 1600p.
        let (top, shadow, trough, end, gap) = match frame.height {
            1351 => (1210, 1216, 1291, 1295, 1296),
            1440 => (1290, 1295, 1377, 1380, 1382),
            1600 => (1434, 1439, 1531, 1534, 1535),
            h => {
                // Locate the alternating strokes near the scaled rail. Their
                // separation rounds independently of the icon center.
                let row = |inset: f32| h - (inset * scale).round() as usize;
                let top = row(120.);
                let trough = row(50.4);
                let columns = [center - 12, center, center + 12];
                let agrees = |y, z, delta| columns.iter()
                    .filter(|&&sx| green(sx, y).saturating_sub(green(sx, z)) >= delta)
                    .count() >= 2;
                let shadow = row(115.);
                let top = (top - 1..=top + 1).find(|&y| agrees(y, shadow, 24))?;
                let trough = (trough - 2..=trough + 2).find(|&y| {
                    agrees(y - 1, y, 18) && agrees(y + 1, y, 18)
                })?;
                let end = (trough + 2..=trough + 4).find(|&y| agrees(y, y + 1, 18))?;
                (top, shadow, trough, end, end + 1)
            }
        };
        // Verify the top rail and the three alternating bottom strokes of
        // this particular key. A tooltip may hide all five other keys.
        if [center - 12, center, center + 12]
            .into_iter()
            .filter(|&sx| {
                let lower = green(sx, trough);
                // A skill with charges (e.g. Sigil of Subversion) replaces
                // the outer stroke with a red/empty meter. The inner edge
                // below it stays visible even when every charge is empty.
                let meter = frame.height == 1440
                    && green(sx, shadow) <= 8
                    && (40..=50).contains(&green(sx, 1297))
                    && green(sx, 1297).saturating_sub(green(sx, 1303)) >= 15;
                (green(sx, top).saturating_sub(green(sx, shadow)) >= 24 || meter)
                    && green(sx, trough - 1).saturating_sub(lower) >= 18
                    && green(sx, trough + 1).saturating_sub(lower) >= 18
                    && green(sx, end).saturating_sub(green(sx, gap)) >= 18
            })
            .count()
            < 2
        {
            return None;
        }
        // The cache covers all nine point offsets and the 3x3 area check.
        // The rails are checked again even when the icon itself is unchanged.
        let y = frame.height as f32 - 79.5 * scale;
        let cy = y.round() as usize;
        let radius = (28. * scale).ceil() as usize;
        let stride = radius * 2 * 4;
        let bytes = stride * radius * 2;
        let rows = || {
            (cy - radius..cy + radius).map(|row| {
                let start = 4 * (row * frame.width + center - radius);
                &frame.pixels[start..start + stride]
            })
        };
        let surface = (frame.width, frame.height);
        if self.surface != surface || self.pixels.len() != bytes
            || !self.pixels.chunks_exact(stride).eq(rows())
        {
            let db = catalog()?;
            self.surface = surface;
            let size = 52. * scale;
            self.owner =
                icon_candidate::<false>(frame, &db.items, x, y, size).and_then(|(icon, score)| {
                    // A fine outline can alias point samples. Both passes must
                    // beat every other skill by 0.10, even within one class.
                    if score < ICON_SCORE {
                        if frame.height != 1440 || score < 0.65 {
                            return None;
                        }
                        let (area, confidence) =
                            icon_candidate::<true>(frame, &db.items, x, y, size)?;
                        if area != icon || confidence < ICON_SCORE {
                            return None;
                        }
                    }
                    db.owners.get(&icon).copied()
                });
            self.pixels.clear();
            self.pixels.reserve(bytes);
            for row in rows() {
                self.pixels.extend_from_slice(row);
            }
        }
        self.owner
    }
}

#[derive(Default)]
pub(crate) struct Reader([Slot; 6]);

impl Reader {
    pub(crate) fn read(&mut self, pixels: &[u8], width: usize, height: usize) -> Vote {
        // Confirmed centered Simplified Chinese mouse layout only. Other
        // layouts keep the existing weapon-slot and resource detectors.
        if !(900..=2160).contains(&height) || width < height
            || width.checked_mul(height * 4) != Some(pixels.len())
        {
            return Vote::NoIcon;
        }
        let f = RimFrame {
            pixels,
            width,
            height,
        };
        let scale = height as f32 / 1152.;
        let mut vote = Vote::NoIcon;
        for (i, slot) in self.0.iter_mut().enumerate() {
            let x = width as f32 * 0.5 + (i as f32 - 2.5) * 67.35 * scale;
            if let Some(class) = slot.read(&f, x, scale) {
                if vote != Vote::NoIcon && vote != Vote::Skill(class) {
                    return Vote::Conflict;
                }
                vote = Vote::Skill(class);
            }
        }
        vote
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character_class::{ClassFrame, ClassTracker};
    use std::time::{Duration, Instant};
    use CharacterClass::*;

    fn image(name: &str) -> Vec<u8> {
        image_at(name, 1440)
    }
    fn image_at(name: &str, height: u32) -> Vec<u8> {
        let mut img = image::open(format!("../../test/fixtures/{name}"))
            .unwrap()
            .into_rgba8();
        assert_eq!(img.dimensions(), (2560, height));
        for p in img.pixels_mut() {
            p.0.swap(0, 2);
        }
        img.into_raw()
    }
    fn read(r: &mut Reader, img: &[u8]) -> Vote {
        r.read(img, 2560, 1440)
    }
    fn slot(i: usize) -> usize {
        1070 + i * 84
    }
    fn isolate(src: &[u8], i: usize) -> Vec<u8> {
        let mut dst = vec![0; src.len()];
        for y in 1289..1383 {
            let a = (y * 2560 + slot(i) - 36) * 4;
            dst[a..a + 72 * 4].copy_from_slice(&src[a..a + 72 * 4]);
        }
        dst
    }

    #[test]
    fn restored_bar_identifies_without_panel_or_globe() {
        let mut img = image::open("../../test/fixtures/class/restored-bar.png").unwrap().into_rgba8();
        for pixel in img.pixels_mut() { pixel.0.swap(0, 2); }
        let mut r = Reader::default();
        assert_eq!(r.read(img.as_raw(), 2542, 1333), Vote::Skill(Barbarian));
        for w in [1920, 3440] {
            let mut centered = image::RgbaImage::new(w, 1333);
            image::imageops::replace(&mut centered, &img, (w as i64 - 2542) / 2, 0);
            assert_eq!(r.read(centered.as_raw(), w as usize, 1333), Vote::Skill(Barbarian));
        }
        let mut no_top = img.clone();
        no_top.as_mut()[..1201 * 2542 * 4].fill(0);
        assert_eq!(r.read(no_top.as_raw(), 2542, 1333), Vote::NoIcon);
        img.as_mut()[1274 * 2542 * 4..].fill(0);
        assert_eq!(r.read(img.as_raw(), 2542, 1333), Vote::NoIcon);
    }

    #[test]
    fn one_real_icon_identifies_the_character_without_reading_the_build() {
        let mut r = Reader::default();
        let now = Instant::now();
        for file in [
            "class/seasonal-assign.png",
            "class/eternal-assign.png",
            "class/eternal-tree-start.png",
            "class/eternal-tree-pan.png",
        ] {
            let original = image(file);
            assert_eq!(read(&mut r, &original), Vote::Skill(Barbarian), "{file}");
            for i in 0..6 {
                let mut img = isolate(&original, i);
                assert_eq!(read(&mut r, &img), Vote::Skill(Barbarian), "{file} {i}");
                let frame = ClassFrame::new(&img, 2560, 1440).unwrap();
                assert!(frame.hud_center().is_none());
                let mut t = ClassTracker::default();
                t.update(frame, now, false);
                assert_eq!(t.confirmed(), None);
                t.update(frame, now + Duration::from_millis(110), false);
                assert_eq!(t.confirmed(), Some(Barbarian));
                t.update(frame, now + Duration::from_millis(115), true);
                assert_eq!(t.confirmed(), None);
                img[1376 * 2560 * 4..].fill(0);
                assert_eq!(read(&mut r, &img), Vote::NoIcon);
                let mut img = isolate(&original, i);
                img[1305 * 2560 * 4..1376 * 2560 * 4].fill(0);
                assert_eq!(read(&mut r, &img), Vote::NoIcon);
            }
        }
        assert_eq!(r.read(&[], 2560, 1440), Vote::NoIcon);
        assert_eq!(r.read(&[], 1024, 576), Vote::NoIcon);
    }

    #[test]
    fn real_1600p_bar_rejects_covered_slots_and_survives_resize() {
        let mut reader = Reader::default();
        let helm = image_at("25cq-helm.png", 1600);
        let pants = image_at("25cq-pants.png", 1600);
        let other = image("class/eternal-assign.png");
        for src in [&helm, &pants] {
            assert_eq!(reader.read(src, 2560, 1600), Vote::Skill(Sorcerer));
            assert_eq!(read(&mut reader, &other), Vote::Skill(Barbarian));
            assert_eq!(reader.read(src, 2560, 1600), Vote::Skill(Sorcerer));
        }
        // The long pants tooltip covers the right half of the bar.
        // The third icon is below the cross-class confidence threshold,
        // and the last key's frame is too dim in both captures.
        let mut dst = vec![0; helm.len()];
        for (src, accepted) in [
            (&helm, [true, true, false, true, true, false]),
            (&pants, [true, true, false, false, false, false]),
        ] {
            for (i, x) in [1046, 1140, 1233, 1327, 1420, 1514].into_iter().enumerate() {
                dst.fill(0);
                for y in 1430..1537 {
                    let a = (y * 2560 + x - 40) * 4;
                    dst[a..a + 80 * 4].copy_from_slice(&src[a..a + 80 * 4]);
                }
                let vote = if accepted[i] {
                    Vote::Skill(Sorcerer)
                } else {
                    Vote::NoIcon
                };
                assert_eq!(reader.read(&dst, 2560, 1600), vote, "key {i}");
                let f = ClassFrame::new(&dst, 2560, 1600).unwrap();
                let mut tracker = ClassTracker::default();
                let now = Instant::now();
                tracker.update(f, now, false);
                assert_eq!(tracker.confirmed(), None);
                tracker.update(f, now + Duration::from_millis(110), false);
                assert_eq!(tracker.confirmed(), accepted[i].then_some(Sorcerer));
                dst[1530 * 2560 * 4..].fill(0);
                assert_eq!(reader.read(&dst, 2560, 1600), Vote::NoIcon);
            }
        }
        assert_eq!(
            reader.read(&helm[..helm.len() - 1], 2560, 1600),
            Vote::NoIcon
        );
        assert_eq!(reader.read(&helm, 2560, 1440), Vote::NoIcon);
    }

    #[test]
    fn warlock_confirms_without_the_globe_or_a_summon_template() {
        let mut reader = Reader::default();
        let now = Instant::now();
        for file in [
            "class/eternal-warlock-hud.png",
            "class/eternal-warlock-tree.png",
        ] {
            let img = image(file);
            assert_eq!(read(&mut reader, &img), Vote::Skill(Warlock));
            for (i, accepted) in [true, false, true, true, true, true]
                .into_iter()
                .enumerate()
            {
                let one = isolate(&img, i);
                let vote = if accepted {
                    Vote::Skill(Warlock)
                } else {
                    Vote::NoIcon
                };
                assert_eq!(read(&mut reader, &one), vote, "{file} {i}");
                let mut hidden = one;
                hidden[..1304 * 2560 * 4].fill(0);
                assert_eq!(read(&mut reader, &hidden), Vote::NoIcon);
            }
        }
        // A complete tooltip rim obscures the icon. Recheck the same cache
        // after the highlight leaves, then require two independent readings.
        let original = image("class/eternal-warlock-tree.png");
        let one = isolate(&original, 5);
        let hidden = isolate(&image("class/warlock-sixth.png"), 5);
        assert_eq!(read(&mut reader, &one), Vote::Skill(Warlock));
        assert_eq!(read(&mut reader, &hidden), Vote::NoIcon);
        assert_eq!(read(&mut reader, &one), Vote::Skill(Warlock));
        let frame = ClassFrame::new(&one, 2560, 1440).unwrap();
        let mut single = ClassTracker::default();
        for ms in [0, 50, 110] {
            single.update(frame, now + Duration::from_millis(ms), false);
            assert_eq!(single.confirmed(), (ms >= 100).then_some(Warlock));
        }
        // The wrong build, a prior character and its cached skills cannot
        // override the current bar. Do not promote the unknown second key.
        let mut tracker = ClassTracker::default();
        for (file, class) in [
            ("class/eternal-tree-pan.png", Barbarian),
            ("class/eternal-warlock-tree.png", Warlock),
        ] {
            let img = image(file);
            let f = ClassFrame::new(&img, 2560, 1440).unwrap();
            tracker.update(f, now, false);
            assert_eq!(tracker.confirmed(), None);
            tracker.update(f, now + Duration::from_millis(110), false);
            assert_eq!(tracker.confirmed(), Some(class));
            tracker.update(f, now + Duration::from_millis(120), true);
            assert_eq!(tracker.confirmed(), None);
        }
    }

    // Normalized catalog images are a synthetic test of ownership and the
    // ambiguity threshold. Never count them as in-game samples.
    fn paint(dst: &mut [u8], slot: usize, a: &Template, b: &Template) {
        let cx = 1280. + (slot as f32 - 2.5) * 67.35 * 1.25;
        for y in 1306..1376 {
            for x in cx as usize - 34..=cx as usize + 34 {
                let u = (((x as f32 + 0.5 - cx) * 16. / 65. + 8.) as usize).min(15);
                let v = (((y as f32 + 0.5 - 1340.625) * 16. / 65. + 8.) as usize).min(15);
                let j = 16 * v + u;
                let grey = (123. + (a.pixels[j] + b.pixels[j]) * 230.) as u8;
                let p = 4 * (y * 2560 + x);
                dst[p..p + 3].fill(grey);
            }
        }
    }

    #[test]
    fn every_template_has_one_owner_and_conflicting_slots_do_not_vote() {
        let db = catalog().unwrap();
        assert_eq!(db.items.len(), 194);
        let original = image("class/seasonal-assign.png");
        let mut dst = isolate(&original, 0);
        let mut reader = Reader::default();
        for t in &db.items {
            paint(&mut dst, 0, t, t);
            assert_eq!(
                read(&mut reader, &dst),
                Vote::Skill(db.owners[&t.icon]),
                "icon {}",
                t.icon
            );
        }
        let foreign = templates("Sorcerer").unwrap().first().unwrap();
        let mut mixed = original.clone();
        paint(&mut mixed, 0, foreign, foreign);
        assert_eq!(read(&mut reader, &mixed), Vote::Conflict);
        assert_eq!(read(&mut reader, &original), Vote::Skill(Barbarian));

        let (mut best, mut pair) = (0., None);
        for a in templates("Warlock").unwrap() {
            for b in templates("Rogue").unwrap() {
                let score = a
                    .pixels
                    .iter()
                    .zip(&b.pixels)
                    .map(|(x, y)| x * y)
                    .sum::<f32>();
                if score > best {
                    best = score;
                    pair = Some((a, b));
                }
            }
        }
        assert!(best > 0.76);
        let (a, b) = pair.unwrap();
        paint(&mut dst, 0, a, b);
        assert_eq!(read(&mut reader, &dst), Vote::NoIcon);
    }

    #[test]
    fn real_tree_can_start_cold_with_a_hidden_resource_orb() {
        use crate::matcher::ViewKind;
        use crate::paragon::Frame;
        use crate::scene::{classify, Scene};
        for file in ["class/eternal-tree-start.png", "class/eternal-tree-pan.png"] {
            let data = image(file);
            let f = ClassFrame::new(&data, 2560, 1440).unwrap();
            assert_eq!(
                classify(
                    &Frame {
                        pixels: &data,
                        width: 2560,
                        height: 1440
                    },
                    f
                ),
                Scene::SkillTree(ViewKind::Panel)
            );
            let mut t = ClassTracker::default();
            let now = Instant::now();
            for ms in [0, 50, 120] {
                t.update(f, now + Duration::from_millis(ms), false);
                assert_eq!(t.confirmed(), (ms >= 100).then_some(Barbarian));
            }
        }
    }

    #[test]
    #[ignore = "release measurement, real WGC frames with one and six slots"]
    fn class_cost() {
        use std::hint::black_box;
        let full = image("class/seasonal-assign.png");
        let single = isolate(&full, 4);
        let sixth = isolate(&image("class/eternal-warlock-tree.png"), 5);
        let negative = image("realms/realm-season-map.png");
        let mut reader = Reader::default();
        let started = Instant::now();
        assert_eq!(read(&mut reader, &full), Vote::Skill(Barbarian));
        println!(
            "first frame including catalog {} us",
            started.elapsed().as_micros()
        );
        for (name, frame, reset, expected) in [
            ("all icons", &full, true, Vote::Skill(Barbarian)),
            ("one icon", &single, true, Vote::Skill(Barbarian)),
            ("one fine icon", &sixth, true, Vote::Skill(Warlock)),
            ("static fine icon", &sixth, false, Vote::Skill(Warlock)),
            ("static", &full, false, Vote::Skill(Barbarian)),
            ("no bar", &negative, false, Vote::NoIcon),
        ] {
            let mut samples = vec![];
            assert_eq!(read(&mut reader, frame), expected);
            for _ in 0..100 {
                if reset {
                    reader = Reader::default();
                }
                let start = Instant::now();
                assert_eq!(read(&mut reader, black_box(frame)), expected);
                samples.push(start.elapsed().as_nanos());
            }
            samples.sort_unstable();
            println!(
                "{name} n=100 ns p50={} p95={} max={}",
                samples[49], samples[94], samples[99]
            );
        }
    }

    #[test]
    fn real_hud_and_negative_pages() {
        let mut r = Reader::default();
        for file in [
            "realms/realm-season-map.png",
            "realms/network-dialog.png",
            "realms/barbarian-flare-1.png",
        ] {
            assert_eq!(read(&mut r, &image(file)), Vote::NoIcon, "{file}");
        }
        for file in ["realms/realm-season-hud.png", "class/eternal-tree-pan.png"] {
            let img = image(file);
            assert_eq!(read(&mut r, &img), Vote::Skill(Barbarian), "{file}");
            let started = Instant::now();
            for _ in 0..100 {
                assert_eq!(
                    read(&mut r, std::hint::black_box(&img)),
                    Vote::Skill(Barbarian)
                );
            }
            println!(
                "{file} same pixels: {:.2} us/read",
                started.elapsed().as_secs_f64() * 1e4
            );
        }
    }
}
