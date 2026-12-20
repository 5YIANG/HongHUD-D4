use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CharacterClass {
    Barbarian,
    Druid,
    Necromancer,
    Rogue,
    Sorcerer,
    Spiritborn,
    Paladin,
    Warlock,
}

impl CharacterClass {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Barbarian => "Barbarian",
            Self::Druid => "Druid",
            Self::Necromancer => "Necromancer",
            Self::Rogue => "Rogue",
            Self::Sorcerer => "Sorcerer",
            Self::Spiritborn => "Spiritborn",
            Self::Paladin => "Paladin",
            Self::Warlock => "Warlock",
        }
    }
}

#[derive(Default)]
pub(crate) struct ClassTracker {
    weapon: Option<CharacterClass>,
    hud: Option<CharacterClass>,
    actions: crate::skill_progress::identity::Reader,
    equipment_visible: bool,
    candidate: Option<(CharacterClass, Instant)>,
    next_sample: Option<Instant>,
}

impl ClassTracker {
    pub(crate) fn interrupt_sampling(&mut self) {
        // Never combine a partial vote from before Alt+Tab with a new frame.
        self.candidate = None;
        self.next_sample = None;
        self.equipment_visible = false;
    }

    pub(crate) fn remember_panel(&mut self, scene: crate::scene::Scene) {
        if self.confirmed().is_none() {
            self.hud = crate::expertise::confirmed(None, scene);
        }
    }

    pub(crate) fn confirmed(&self) -> Option<CharacterClass> {
        self.weapon.or(self.hud)
    }

    pub(crate) fn update(&mut self, frame: ClassFrame<'_>, now: Instant, reset_character: bool) {
        if reset_character {
            *self = Self::default();
            return;
        }
        // A newly opened panel may be covered by a tooltip before the next
        // orb sample. Check its layout immediately, without voting twice on
        // the same HUD animation within 100 ms.
        let equipment = frame.equipment_visible();
        let opened = equipment && !self.equipment_visible;
        self.equipment_visible = equipment;
        let due = self.next_sample.is_none_or(|next| now >= next);
        if !due && !opened {
            return;
        }
        if due {
            self.next_sample = Some(now + Duration::from_millis(100));
        }
        if equipment {
            if let Some(class) = frame.weapon_layout() {
                self.weapon = Some(class);
                self.hud = None;
                self.candidate = None;
                return;
            }
        }
        // The same game window can load another character between samples.
        // Recheck class-specific artwork even after a definitive slot layout.
        if !due {
            return;
        }
        // A specific class skill is stronger evidence than an animated
        // resource globe. Both still require two independent HUD samples.
        use crate::skill_progress::identity::Vote;
        let observed = match self.actions.read(frame.pixels, frame.width, frame.height) {
            Vote::Skill(class) => Some(class),
            Vote::NoIcon => frame.class_tab().or_else(|| {
                // Orb animation alone must never overturn slot geometry.
                if self.weapon.is_some() { return None; }
                frame.hud_center().and_then(|center| frame.resource_class(center))
            }),
            Vote::Conflict => {
                self.candidate = None;
                return;
            }
        };
        if let Some(class) = observed {
            // Two recent agreeing readings can span a briefly obscured orb.
            // An isolated color change must not clear the last confirmed class.
            if self.confirmed() == Some(class) {
                self.candidate = None;
            } else if self.candidate.is_some_and(|(prior, seen)| {
                prior == class && now.duration_since(seen) <= Duration::from_secs(1)
            }) {
                self.weapon = None;
                self.hud = Some(class);
                self.candidate = None;
            } else {
                self.candidate = Some((class, now));
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ClassFrame<'a> {
    pixels: &'a [u8],
    width: usize,
    height: usize,
    scale: f32,
}

impl<'a> ClassFrame<'a> {
    pub(crate) fn new(pixels: &'a [u8], width: usize, height: usize) -> Option<Self> {
        if width < 320 || height < 240 || pixels.len() != width * height * 4 {
            return None;
        }
        Some(Self {
            pixels,
            width,
            height,
            scale: height as f32 / 1152.0,
        })
    }

    fn rgb(self, x: f32, y: f32) -> [i16; 3] {
        let x = (x * self.scale).round() as i32;
        let y = (y * self.scale).round() as i32;
        if x < 0 || x as usize >= self.width || y < 0 || y as usize >= self.height {
            return [0; 3];
        }
        let i = (y as usize * self.width + x as usize) * 4;
        [
            self.pixels[i + 2].into(),
            self.pixels[i + 1].into(),
            self.pixels[i].into(),
        ]
    }

    fn luma(self, x: f32, y: f32) -> i16 {
        let [r, g, b] = self.rgb(x, y);
        (3 * r + 6 * g + b) / 10
    }

    // Simplified Chinese, 2560×1440. The game behind the modal may still
    // show equipment or a board. Never use its brightness as exit evidence.
    pub(crate) fn disconnected(self) -> bool {
        if (self.width, self.height) != (2560, 1440) {
            return false;
        }
        let green = |x: usize, y: usize| self.pixels[(y * self.width + x) * 4 + 1];
        // Pale banner between dark rails, two diamonds, red Accept button.
        // Reject normal pages before reading any text. The pointer may cover
        // one side of the button.
        if ![1050, 1500].into_iter().all(|x| {
            green(x, 560) >= 130 && green(x, 520) < 85 && green(x, 600) < 85
        }) || ![875, 1682].into_iter().all(|x| green(x, 559) < 110)
            || ![1218, 1341].into_iter().any(|x| {
                let i = (872 * self.width + x) * 4;
                self.pixels[i + 2].saturating_sub(self.pixels[i].max(self.pixels[i + 1])) >= 40
            })
        {
            return false;
        }
        // 8×8 samples per glyph. Require all seven title characters
        // 网络连接已中断 and independent light strokes across the body
        // 游戏连接已断开…客户端已失去服务器连接. A generic modal is insufficient.
        let glyph = |x: usize, y: usize, step: usize, light: bool, expected: u64| {
            let mut bits = 0_u64;
            for i in 0..64 {
                let g = green(x + i % 8 * step, y + i / 8 * step);
                let ink = if light { g >= 128 } else { g < 85 };
                bits |= (ink as u64) << i;
            }
            (bits ^ expected).count_ones() <= 4
        };
        const TITLE: [u64; 7] = [
            0x4149615555654141, 0x484b484b72364912, 0x78131252121a0a13, 0x49322aff12320212,
            0x7e4202023e202020, 0x0808084949494808, 0x4155555f55971f45,
        ];
        const BODY: [(usize, u64); 4] = [
            (1106, 0x8d220aff12024202), (1223, 0x02023e6619240100),
            (1380, 0x1a2c4d5f7d6f4d7f), (1483, 0x8d220aff12024202),
        ];
        TITLE.into_iter().enumerate().all(|(i, ink)| glyph(1134 + 43 * i, 545, 4, false, ink))
            && BODY.into_iter().all(|(x, ink)| glyph(x, 714, 3, true, ink))
    }

    pub(crate) fn character_selection(self) -> bool {
        let right = self.width as f32 / self.scale;
        let red_panel = |x, y, spacing, required| {
            (-2..=2)
                .filter(|&offset| {
                    let [r, g, b] = self.rgb(x + offset as f32 * spacing, y);
                    r >= 95 && r - g >= 45 && r - b >= 40
                })
                .count()
                >= required
        };
        red_panel(right / 2.0 - 104.0, 18.0, 19.0, 4)
            && red_panel(310.0, 454.0, 75.0, 3)
            && red_panel(right - 257.0, 1010.0, 64.0, 4)
    }

    pub(crate) fn activity_panel_visible(self) -> bool {
        // The left activity panel has a pale title strip between dark rails and a
        // dark diamond at each end. Sample clear of the localized title.
        let strip = [128.0, 200.0, 264.0, 484.0, 568.0, 628.0]
            .into_iter()
            .filter(|&x| {
                let center = self.luma(x, 106.0);
                center >= 105 && center - self.luma(x, 72.0).max(self.luma(x, 142.0)) >= 60
            })
            .count();
        // Both ornaments shift together with the width of the title strip.
        strip >= 5 && [(77.0, 106.0), (67.0, 110.0)].into_iter().any(|(left, y)| {
            [left, 750.0 - left].into_iter().all(|x| {
                self.luma(x, y - 13.0).min(self.luma(x, y + 13.0)) - self.luma(x, y) >= 40
            })
        })
    }

    pub(crate) fn socketables_visible(self) -> bool {
        // The selected socketables tab has two red rails and a light
        // diamond. A tooltip can obscure the bag sort button and the
        // character tabs above it, so require both sides of this control.
        let cx = self.width as f32 / self.scale - 172.0;
        let red = |x, y| {
            let [r, g, b] = self.rgb(x, y);
            r >= 70 && r - g >= 52 && r - b >= 52
        };
        [724., 731., 740., 750., 754.].into_iter()
            .filter(|&y| red(cx - 19., y) && red(cx + 19., y)).count() >= 4
            && [-3., 0., 3.].into_iter().any(|dx| self.luma(cx + dx, 741.) >= 115)
    }

    fn bag_category(self, inset: f32) -> bool {
        let center = self.width as f32 / self.scale - inset;
        [731.0, 740.0, 747.0].into_iter().filter(|&y| {
            [-18.0, 18.0].into_iter().all(|dx| {
                let [r, g, b] = self.rgb(center + dx, y);
                r >= 65 && r - g >= 45 && r - b >= 45
            })
        }).count() >= 2
    }

    // In controller mode the tooltip opens outside the character panel.
    // Use its inner edge as the source, never a stale mouse position in the bag.
    pub(crate) fn equipment_pointer(self, cursor: (i32, i32)) -> (i32, i32) {
        if self.bag_category(316.0) && self.equipment_visible() {
            (self.width as i32 - (711.0 * self.scale).round() as i32, -1)
        } else {
            cursor
        }
    }

    pub(crate) fn equipment_visible(self) -> bool {
        // The bag header and its red sort circle are below the paper doll.
        // Their locations are shared by both character-tab arrangements.
        let right = self.width as f32 / self.scale;
        let red = |x, y| {
            let [r, g, b] = self.rgb(x, y);
            r >= 93 && r - g >= 38 && r - b >= 45
        };
        let red_sort = [741.0, 746.0, 751.0]
            .into_iter()
            .flat_map(|y| [-10.0, -6.0, 0.0, 6.0, 10.0].map(|x| (x, y)))
            .filter(|&(x, y)| red(right - 711.0 + x, y))
            .count();
        let tab_is_red = [214.0, 274.0, 320.0].into_iter().any(|x| {
            [21.0, 26.0, 31.0]
                .into_iter()
                .filter(|&y| red(right - x - 14.0, y) && red(right - x + 14.0, y))
                .count()
                >= 2
        });
        // A side-by-side comparison can cover the sort control while the
        // selected bag category and the character tab are still exposed.
        // Controller mode shifts the active tab and bag category left for RB/RT.
        let category = self.bag_category(280.0) || self.bag_category(316.0);
        (red_sort >= 6 || category) && tab_is_red
    }

    /// The stash has no character tabs. When a comparison covers the chest
    /// header, the bag's sort button and selected category remain visible.
    pub(crate) fn stash_visible(self) -> bool {
        let right = self.width as f32 / self.scale;
        let red = |x, y| {
            let [r, g, b] = self.rgb(x, y);
            r >= 54 && r - g > 38 && r - b > 38
        };
        let red_edges = |x: f32, y: f32, spread: f32| {
            [-6.0, 0.0, 6.0].into_iter()
                .filter(|dy| red(x - spread, y + dy) && red(x + spread, y + dy))
                .count() >= 2
        };
        let bag = red_edges(right - 715.0, 739.0, 10.0)
            && red_edges(right - 280.0, 739.0, 20.0);
        let chest = red_edges(90.0, 253.0, 10.0)
            && (0..7).any(|i| red_edges(175.0 + 66.0 * i as f32, 181.0, 23.0));
        // Controller stash replaces the sort circle with a top-center LB/RB
        // Withdraw/Deposit bar while keeping the right-side bag category icon
        // visible (dimmed when browsing the chest).
        let mid = right / 2.0;
        let controller_top = [-54.0, 54.0].into_iter().any(|offset| {
            [18.0, 22.0, 26.0]
                .into_iter()
                .filter(|&y| red(mid + offset - 24.0, y) && red(mid + offset + 24.0, y))
                .count()
                >= 2
        });
        let controller_bag = [734.0, 740.0, 746.0]
            .into_iter()
            .filter(|&y| {
                [-18.0, 18.0].into_iter().all(|dx| {
                    let [r, g, b] = self.rgb(right - 316.0 + dx, y);
                    r >= 24 && r - g >= 20 && r - b >= 20
                })
            })
            .count()
            >= 2;
        bag || chest || (controller_top && controller_bag)
    }

    // Look for straight frame edges, including on empty or dimmed slots.
    fn slot_rim(self, inset: f32, top: f32, bottom: f32, contrast: i16, coherent: bool) -> bool {
        let center = self.width as f32 / self.scale - inset;
        let rail = |y| {
            (-4..=4).any(|dy| {
                let y = y + dy as f32;
                let mut rising = 0;
                let mut falling = 0;
                for n in -5..=5 {
                    let x = center + n as f32 * 4.0;
                    let delta = self.luma(x, y + 2.0) - self.luma(x, y - 2.0);
                    rising += usize::from(delta >= contrast);
                    falling += usize::from(delta <= -contrast);
                }
                if coherent { rising.max(falling) >= 9 } else { rising + falling >= 9 }
            })
        };
        rail(top) && rail(bottom)
    }

    pub(crate) fn gear_column_visible(self) -> bool {
        // Coordinates are in 1152-high layout units, anchored to the right edge.
        // The weapon frame is larger and separated from the five armor slots.
        let armor = [(83., 178.), (184., 279.), (285., 380.), (386., 481.),
                     (487., 582.), (590., 699.)];
        let jewelry = [(191., 284.), (292., 385.), (393., 486.)];
        let column = |inset: f32, slots: &[(f32, f32)]| {
            [0., -8., 8.].into_iter().any(|dx|
                slots.iter().all(|&(top, bottom)| self.slot_rim(inset + dx, top, bottom, 5, true)))
        };
        column(65., &jewelry) || column(451., &armor)
    }

    // Only sample after confirming the equipment controls.
    fn weapon_layout(self) -> Option<CharacterClass> {
        let slot = |inset, top, bottom| self.slot_rim(inset, top, bottom, 11, false);
        let left = slot(451.0, 590.0, 699.0);
        if left
            && slot(298.0, 595.0, 689.0)
            && slot(230.0, 595.0, 689.0)
            && slot(68.0, 590.0, 699.0)
        {
            Some(CharacterClass::Barbarian)
        } else if left && slot(134.0, 595.0, 689.0) && slot(68.0, 595.0, 689.0) {
            Some(CharacterClass::Rogue)
        } else {
            None
        }
    }

    pub(crate) fn hud_center(self) -> Option<f32> {
        let right = self.width as f32 / self.scale;
        let has_bar = |center: f32| {
            if !(458.0..=right - 457.0).contains(&center) {
                return false;
            }
            // The top metal rail contrasts with the row immediately below
            // across all six action slots. Require the red life globe too.
            let rail = (-2..=2).any(|offset| {
                let y = 1027.0 + offset as f32;
                [
                    -178.0, -158.0, -128.0, -92.0, -65.0, -32.0, 3.0, 34.0, 61.0, 95.0, 126.0,
                    160.0, 184.0,
                ]
                .into_iter()
                .filter(|dx| self.luma(center + dx, y) - self.luma(center + dx, y + 3.0) >= 16)
                .count()
                    >= 8
            });
            rail && [-27.0, 0.0, 27.0].into_iter().any(|dx| {
                [0.0, 28.0, 47.0].into_iter().any(|dy| {
                    let [r, g, b] = self.rgb(center - 375.0 + dx, 1057.0 + dy);
                    r >= 38 && r - g >= 26 && r - b >= 24
                })
            })
        };
        let center = right / 2.0;
        if has_bar(center) {
            return Some(center);
        }
        // The alternate HUD alignment anchors the same bar at the left.
        (460..=560)
            .step_by(2)
            .map(|x| x as f32)
            .find(|&x| has_bar(x) && self.resource_rim(x))
    }

    pub(crate) fn centered_hud_visible(self) -> bool {
        let center = self.width as f32 / self.scale / 2.0;
        self.resource_rim(center) && self.hud_center() == Some(center)
    }

    // Mouse panels are anchored to the right client edge. With an
    // empty bar, opening these panels hides the resource globe but leaves
    // the class emblem visible, even on an inactive tab.
    fn class_tab(self) -> Option<CharacterClass> {
        use CharacterClass::*;
        if self.height < 900 || !self.character_panel_visible() {
            return None;
        }
        // 13 by 14 samples, three pixels apart. Selected and inactive variants
        // differ by at most five strokes. The closest two classes differ by 40+.
        const EMBLEMS: [(CharacterClass, [u16; 14]); 3] = [
            (Paladin, [0x040, 0x040, 0x44c, 0x442, 0xc44, 0x444, 0x464,
                       0xa4e, 0x7dd, 0x2d8, 0x040, 0x040, 0x040, 0x040]),
            (Barbarian, [0x000, 0x100, 0x208, 0x60c, 0xc46, 0xce6, 0xffe,
                         0x7fc, 0x1f0, 0x050, 0x170, 0x190, 0x090, 0x080]),
            (Warlock, [0x000, 0x100, 0x008, 0x468, 0x7d0, 0x644, 0x454,
                       0x5fe, 0x102, 0x100, 0x510, 0x0a4, 0x028, 0x000]),
        ];
        // Map the centers of the reference pixels from the right edge.
        // Contrast survives filtering of thin strokes better than counting
        // pixels crossing a fixed threshold. No resized frame or allocation.
        let scale = self.height as f32 / 1440.0;
        let mut ink = [0i32; 3];
        let mut total = 0;
        for y in 0..14 {
            let row = ((18.5 + 3.0 * y as f32) * scale) as usize * self.width;
            for x in 0..13 {
                let inset = ((284.5 - 3.0 * x as f32) * scale).ceil() as usize;
                let col = self.width.checked_sub(inset)?;
                let green = i32::from(self.pixels[(row + col) * 4 + 1]);
                total += green;
                for (sum, (_, mask)) in ink.iter_mut().zip(&EMBLEMS) {
                    if mask[y] & (1 << x) != 0 { *sum += green; }
                }
            }
        }
        let mut scores = [0, 1, 2].map(|i| {
            let (class, mask) = EMBLEMS[i];
            let sum = ink[i];
            let count = mask.iter().map(|row| row.count_ones() as i32).sum::<i32>();
            (sum / count - (total - sum) / (13 * 14 - count), class)
        });
        scores.sort_unstable_by_key(|s| -s.0);
        let [(best, class), (second, _), _] = scores;
        (best >= 49 && best - second >= 20).then_some(class)
    }

    pub(crate) fn character_panel_visible(self) -> bool {
        // On wider windows the right-side panel can leave both globes visible.
        // Its red close button has a bright cross between the two red edges.
        let x = self.width as f32 / self.scale - 21.0;
        // Pixel rounding can move the outer samples off the curved rim.
        // Count each band once, even when both nearby rows match.
        let rows = [[70.0, 72.0], [74.0, 74.0], [90.0, 88.0]];
        let [r, g, b] = self.rgb(x, 80.0);
        r >= 130
            && g >= 115
            && b >= 95
            && rows
                .into_iter()
                .filter(|band| {
                    band.iter().any(|&y| [-10.0, 10.0].into_iter().all(|dx| {
                        let [r, g, b] = self.rgb(x + dx, y);
                        r >= 85 && r - g >= 35 && r - b >= 35
                    }))
                })
                .count()
                >= 2
    }

    fn resource_rim(self, center: f32) -> bool {
        let x = center + 372.0;
        let rim = [(0.0, -80.0), (51.0, -59.0), (50.0, 59.0), (0.0, 80.0)]
            .into_iter()
            .filter(|&(dx, dy)| {
                (-2..=2).any(|offset| {
                    [-1.0, 0.0, 1.0].into_iter().any(|vertical| {
                        let [r, g, b] = self.rgb(x + dx + offset as f32, 1057.0 + dy + vertical);
                        g - r >= 7 && b - r >= 9 && (30..=94).contains(&b)
                    })
                })
            })
            .count();
        rim >= 3
    }

    fn resource_class(self, center: f32) -> Option<CharacterClass> {
        if !self.resource_rim(center) {
            return None;
        }
        let x = center + 372.0;
        let mut left = ResourceColors::default();
        let mut right = ResourceColors::default();
        for dy in (-60i32..=68).step_by(4) {
            for dx in (-64i32..=64).step_by(4) {
                if dx * dx + dy * dy > 69 * 69 || dx.abs() < 12 {
                    continue;
                }
                let rgb = self.rgb(x + dx as f32, 1057.0 + dy as f32);
                (if dx < 0 { &mut left } else { &mut right }).count(rgb);
            }
        }
        classify_resource(left, right)
    }
}

#[derive(Default)]
struct ResourceColors {
    total: usize,
    magenta: usize,
    purple: usize,
    blue: usize,
    teal: usize,
    green: usize,
    silver: usize,
    gold: usize,
    amber: usize,
}

impl ResourceColors {
    fn count(&mut self, [r, g, b]: [i16; 3]) {
        self.total += 1;
        let value = r.max(g).max(b);
        let chroma = value - r.min(g).min(b);
        if value < 36 || chroma < 10 {
            return;
        }
        let saturation = f32::from(chroma) / f32::from(value);
        let other = |difference| 60.0 * f32::from(difference) / f32::from(chroma);
        let hue = if value == r {
            other(g - b).rem_euclid(360.0)
        } else if value == g {
            120.0 + other(b - r)
        } else {
            240.0 + other(r - g)
        };
        match hue {
            306.0..=349.0 if saturation > 0.55 => self.magenta += 1,
            254.0..=301.0 if saturation > 0.28 => self.purple += 1,
            202.0..254.0 if saturation > 0.58 => self.blue += 1,
            168.0..201.0 if saturation > 0.44 => self.teal += 1,
            77.0..163.0 if saturation > 0.15 => self.green += 1,
            23.0..48.0 if saturation > 0.29 && value >= 60 => self.gold += 1,
            0.0..23.0 if saturation > 0.67 => self.amber += 1,
            170.0..240.0 if value >= 52 && saturation < 0.52 => self.silver += 1,
            _ => {}
        }
    }
}

fn classify_resource(left: ResourceColors, right: ResourceColors) -> Option<CharacterClass> {
    use CharacterClass::*;
    let total = left.total + right.total;
    if left.magenta * 6 >= left.total && right.magenta * 10 < right.total {
        return Some(Warlock);
    }
    // A sweep of gold across a full Fury orb can outvote amber for
    // multiple frames. Neither class gets a vote while both colors have
    // broad support but opposite halves disagree on the dominant hue.
    let gold = left.gold + right.gold;
    let amber = left.amber + right.amber;
    if gold.min(amber) * 100 >= total * 29
        && gold.min(amber) * 5 >= gold.max(amber) * 4
        && ((left.gold > left.amber && right.gold < right.amber)
            || (right.gold > right.amber && left.gold < left.amber))
    {
        return None;
    }
    // Color is counted across the orb rather than at its animated highlight.
    // An unfilled orb has no valid color vote.
    [
        (Paladin, gold, 29),
        (Barbarian, amber, 4),
        (Rogue, 2 * left.purple.min(right.purple), 32),
        (Sorcerer, 2 * left.blue.min(right.blue), 31),
        (Necromancer, left.teal + right.teal, 40),
        (Druid, left.green + right.green, 22),
        (Spiritborn, left.silver + right.silver, 41),
    ]
    .into_iter()
    .filter(|&(_, count, minimum)| count * 100 >= total * minimum)
    .max_by_key(|&(_, count, _)| count)
    .map(|(class, _, _)| class)
}

#[cfg(test)]
mod tests {
    use super::*;
    use CharacterClass::*;

    fn colors(rgb: [i16; 3]) -> ResourceColors {
        let mut colors = ResourceColors::default();
        for _ in 0..20 {
            colors.count(rgb);
        }
        colors
    }

    #[test]
    fn classifies_resource_palettes_and_leaves_an_empty_orb_unknown() {
        for (rgb, class) in [
            ([150, 62, 9], Barbarian),
            ([130, 194, 132], Druid),
            ([28, 99, 111], Necromancer),
            ([71, 42, 121], Rogue),
            ([23, 72, 174], Sorcerer),
            ([70, 85, 96], Spiritborn),
            ([174, 132, 79], Paladin),
        ] {
            assert_eq!(classify_resource(colors(rgb), colors(rgb)), Some(class));
        }
        let empty = [18, 23, 27];
        let violet = [62, 42, 113];
        assert_eq!(classify_resource(colors(empty), colors(empty)), None);
        assert_eq!(classify_resource(colors(empty), colors(violet)), None);
        assert_eq!(
            classify_resource(colors([165, 10, 102]), colors(violet)),
            Some(Warlock)
        );
    }

    fn paint(frame: &mut [u8], x: usize, y: usize, [r, g, b]: [u8; 3]) {
        let i = (y * 2048 + x) * 4;
        frame[i..i + 4].copy_from_slice(&[b, g, r, 255]);
    }

    fn hud_with_orb(rgb: [u8; 3]) -> Vec<u8> {
        let mut frame = vec![0; 2048 * 1152 * 4];
        for x in 840..=1210 {
            paint(&mut frame, x, 1027, [85; 3]);
        }
        paint(&mut frame, 649, 1057, [150, 25, 25]);
        for y in 977..=1137 {
            for x in 1316..=1476 {
                let radius_sq = (x as i32 - 1396).pow(2) + (y as i32 - 1057).pow(2);
                if radius_sq <= 82 * 82 {
                    paint(&mut frame, x, y, if radius_sq <= 70 * 70 { rgb } else { [40, 53, 62] });
                }
            }
        }
        frame
    }

    fn check_sequence(frames: &[(u64, &[u8], Option<CharacterClass>)]) {
        let start = Instant::now();
        let mut tracker = ClassTracker::default();
        for &(ms, pixels, expected) in frames {
            let frame = ClassFrame::new(pixels, 2048, 1152).unwrap();
            tracker.update(frame, start + Duration::from_millis(ms), frame.character_selection());
            assert_eq!(tracker.confirmed(), expected, "at {ms} ms");
        }
    }

    #[test]
    fn focus_loss_preserves_class_but_discards_unconfirmed_votes() {
        use crate::{update_foreground, WindowTarget};
        let pixels = hud_with_orb([150, 62, 9]);
        let target = WindowTarget { hwnd: Default::default(), left: 0, top: 0, width: 2048, height: 1152 };
        let mut active = None;
        let mut class = ClassTracker::default();
        assert!(update_foreground(&mut active, Some(target)));
        let frame = ClassFrame::new(&pixels, target.width, target.height).unwrap();
        let now = Instant::now();
        class.update(frame, now, false);
        class.update(frame, now + Duration::from_millis(150), false);
        assert_eq!(class.confirmed(), Some(Barbarian));
        let moved = WindowTarget { left: -2048, ..target };
        assert!(!update_foreground(&mut active, Some(moved)));
        assert_eq!(class.confirmed(), Some(Barbarian));
        let blue = hud_with_orb([23, 72, 174]);
        let next = ClassFrame::new(&blue, 2048, 1152).unwrap();
        class.update(next, now + Duration::from_millis(300), false);
        for surface in [None, Some(target)] {
            assert!(update_foreground(&mut active, surface));
            class.interrupt_sampling();
            assert_eq!(class.confirmed(), Some(Barbarian));
        }
        let blank = vec![0; pixels.len()];
        let covered = ClassFrame::new(&blank, 2048, 1152).unwrap();
        class.update(covered, now + Duration::from_millis(420), false);
        class.update(next, now + Duration::from_millis(540), false);
        assert_eq!(class.confirmed(), Some(Barbarian));
        class.update(next, now + Duration::from_millis(660), false);
        assert_eq!(class.confirmed(), Some(Sorcerer));
    }

    #[test]
    fn confirmed_panel_and_equipment_survive_a_capture_restart() {
        use crate::scene::Scene;
        let mut tracker = ClassTracker::default();
        tracker.remember_panel(Scene::SoulShards);
        tracker.interrupt_sampling();
        tracker.remember_panel(Scene::Unknown);
        assert_eq!(tracker.confirmed(), Some(Warlock));
        let mut img = image::open("../../test/fixtures/realms/realm-eternal-weapons.png").unwrap().into_rgba8();
        for pixel in img.pixels_mut() { pixel.0.swap(0, 2); }
        let frame = ClassFrame::new(img.as_raw(), img.width() as _, img.height() as _).unwrap();
        let now = Instant::now();
        tracker.update(frame, now, false);
        tracker.interrupt_sampling();
        assert_eq!(tracker.confirmed(), Some(Barbarian));
        tracker.update(frame, now, true);
        assert_eq!(tracker.confirmed(), None);
    }

    #[test]
    fn switches_class_without_selection_after_the_new_orb_becomes_visible() {
        let old = hud_with_orb([150, 62, 9]);
        let mut new = hud_with_orb([23, 72, 174]);
        // Equipment controls remain visible alongside the new orb.
        for y in [741, 746, 751] {
            for x in 1327..=1347 { paint(&mut new, x, y, [140, 15, 15]); }
        }
        for y in [21, 26, 31] {
            for x in [1760, 1788] { paint(&mut new, x, y, [140, 15, 15]); }
        }
        assert!(ClassFrame::new(&new, 2048, 1152).unwrap().equipment_visible());
        let hidden = vec![0; old.len()];
        check_sequence(&[
            (0, &old, None), (120, &old, Some(Barbarian)), (2000, &hidden, Some(Barbarian)),
            (5000, &new, Some(Barbarian)), (5120, &hidden, Some(Barbarian)),
            (5240, &new, Some(Sorcerer)),
        ]);
    }

    #[test]
    fn occlusion_and_isolated_color_changes_preserve_the_confirmed_class() {
        let old = hud_with_orb([150, 62, 9]);
        let flash = hud_with_orb([23, 72, 174]);
        let hidden = vec![0; old.len()];
        check_sequence(&[
            (0, &old, None), (120, &old, Some(Barbarian)), (240, &flash, Some(Barbarian)),
            (360, &hidden, Some(Barbarian)), (9000, &hidden, Some(Barbarian)),
            (9120, &flash, Some(Barbarian)), (9240, &old, Some(Barbarian)),
            (9360, &flash, Some(Barbarian)),
        ]);
    }

    #[test]
    fn missed_lobby_rechecks_skills_and_emblem_after_equipment() {
        let load = |file: &str| {
            let mut img = image::open(format!("../../test/fixtures/{file}.png")).unwrap().into_rgba8();
            for p in img.pixels_mut() { p.0.swap(0, 2); }
            img
        };
        let gear = load("realms/realm-eternal-weapons");
        let gear = ClassFrame::new(gear.as_raw(), gear.width() as _, gear.height() as _).unwrap();
        let now = Instant::now();
        for (file, class) in [
            ("class/eternal-warlock-tree", Warlock),
            ("class/tab-paladin-tree", Paladin),
            ("class/window-warlock", Warlock),
        ] {
            let next = load(file);
            let next = ClassFrame::new(next.as_raw(), 2560, next.height() as usize).unwrap();
            if file == "class/window-warlock" {
                use crate::skill_progress::identity::{Reader, Vote};
                assert_eq!(next.class_tab(), Some(Warlock));
                assert_eq!(Reader::default().read(next.pixels, next.width, next.height), Vote::Skill(Warlock));
                // Reuse one reader, with only the real action bars visible.
                let mut old = load("class/window-tree");
                let mut new = load(file);
                for img in [&mut old, &mut new] {
                    img.as_mut()[..1200 * 2560 * 4].fill(0);
                }
                let old = ClassFrame::new(old.as_raw(), 2560, 1351).unwrap();
                let new = ClassFrame::new(new.as_raw(), 2560, 1351).unwrap();
                let mut tracker = ClassTracker::default();
                for (ms, frame, expected) in [
                    (0, old, None), (110, old, Some(Barbarian)),
                    (220, new, Some(Barbarian)), (330, new, Some(Warlock)),
                    (440, old, Some(Warlock)), (550, old, Some(Barbarian)),
                ] {
                    tracker.update(frame, now + Duration::from_millis(ms), false);
                    assert_eq!(tracker.confirmed(), expected, "windowed bar at {ms}");
                }
            }
            let mut tracker = ClassTracker::default();
            for (ms, frame, expected) in [
                (0, gear, Barbarian),
                (2000, next, Barbarian),
                (2110, next, class),
                (2300, gear, Barbarian),
                (2500, next, Barbarian),
                (2610, next, class),
            ] {
                tracker.update(frame, now + Duration::from_millis(ms), false);
                assert_eq!(tracker.confirmed(), Some(expected), "{file} at {ms}");
            }
        }
    }

    #[test]
    fn weapon_class_overrides_orb_even_inside_the_sampling_window() {
        // A real four-slot controller inventory is the only equipment vote.
        let mut gear = image::load_from_memory(include_bytes!(
            "../../../test/fixtures/controller-inventory.jpg",
        )).unwrap().into_rgba8();
        for pixel in gear.pixels_mut() { pixel.0.swap(0, 2); }
        let inventory = ClassFrame::new(gear.as_raw(), gear.width() as _, gear.height() as _).unwrap();
        let gold = hud_with_orb([174, 132, 79]);
        let gold = ClassFrame::new(&gold, 2048, 1152).unwrap();
        let blank = vec![0; 2048 * 1152 * 4];
        let map = ClassFrame::new(&blank, 2048, 1152).unwrap();
        let mut tracker = ClassTracker::default();
        let now = Instant::now();
        for (ms, frame, lobby, expected) in [
            (0, gold, false, None),
            (100, gold, false, Some(Paladin)),
            (116, inventory, false, Some(Barbarian)),
            (240, gold, false, Some(Barbarian)),
            (360, gold, false, Some(Barbarian)),
            (480, gold, false, Some(Barbarian)),
            (60_480, map, false, Some(Barbarian)),
            (60_496, map, true, None),
            (60_512, gold, false, None),
            (60_640, gold, false, Some(Paladin)),
        ] {
            tracker.update(frame, now + Duration::from_millis(ms), lobby);
            assert_eq!(tracker.confirmed(), expected, "at {ms} ms");
        }
    }

    #[test]
    fn panel_opening_does_not_double_vote_on_an_orb_or_promote_a_partial_layout() {
        let plain = hud_with_orb([174, 132, 79]);
        let mut opened = plain.clone();
        for y in [741, 746, 751] {
            for x in 1327..=1347 { paint(&mut opened, x, y, [140, 15, 15]); }
        }
        for y in [21, 26, 31] {
            for x in [1760, 1788] { paint(&mut opened, x, y, [140, 15, 15]); }
        }
        for x in [1597, 1750, 1818] {
            for dy in [590, 595, 689, 699] {
                for column in x-21..=x+21 { paint(&mut opened, column, dy-2, [75; 3]); }
            }
        }
        let frame = ClassFrame::new(&opened, 2048, 1152).unwrap();
        assert!(frame.equipment_visible());
        assert_eq!(frame.weapon_layout(), None);
        check_sequence(&[(0, &plain, None), (16, &opened, None), (120, &opened, Some(Paladin))]);
    }

    #[test]
    fn empty_bar_uses_the_panel_emblem_or_the_uncovered_globe() {
        let now = Instant::now();
        for (name, class) in [
            ("tab-paladin-tree", Paladin),
            ("tab-paladin-bag", Paladin),
            ("tab-paladin-oath-full", Paladin),
            ("tab-paladin-orbs", Paladin),
            ("tab-eternal-warlock-tree", Warlock),
            ("tab-warlock-shards", Warlock),
            ("tab-tree-side", Barbarian),
            ("expertise-side", Barbarian),
        ] {
            let mut img = image::open(format!("../../test/fixtures/class/{name}.png"))
                .unwrap().into_rgba8().into_raw();
            for px in img.chunks_exact_mut(4) { px.swap(0, 2); }
            let mut t = ClassTracker::default();
            let globe = name == "tab-paladin-orbs";
            if name == "expertise-side" {
                img[2560 * 124 * 4..].fill(0);
            }
            let f = ClassFrame::new(&img, 2560, 1440).unwrap();
            assert_eq!(t.actions.read(&img, 2560, 1440), crate::skill_progress::identity::Vote::NoIcon);
            assert_eq!(f.class_tab(), (!globe).then_some(class), "{name}");
            t.update(f, now, false);
            t.update(f, now + Duration::from_millis(50), false);
            assert_eq!(t.confirmed(), None);
            t.update(f, now + Duration::from_millis(110), false);
            assert_eq!(t.confirmed(), Some(class), "{name}");
            t.update(f, now + Duration::from_millis(115), true);
            assert_eq!(t.confirmed(), None);
            if !globe {
                let mut covered = img.clone();
                covered[2560 * 70 * 4..].fill(0);
                assert_eq!(ClassFrame::new(&covered, 2560, 1440).unwrap().class_tab(), None);
                img[2560 * 30 * 4..2560 * 51 * 4].fill(0);
                assert_eq!(ClassFrame::new(&img, 2560, 1440).unwrap().class_tab(), None);
            }
        }
    }

    #[test]
    #[ignore = "Foreground game with an open character panel and HONGHUD_EXPECT_CLASS"]
    fn live_client_emblem() {
        verify_live_class("emblem", |f| f.class_tab());
    }

    #[test]
    #[ignore = "Foreground game with a visible skill bar and HONGHUD_EXPECT_CLASS"]
    fn live_client_bar() {
        use crate::skill_progress::identity::{Reader, Vote};
        let mut reader = Reader::default();
        verify_live_class("bar", |f| match reader.read(f.pixels, f.width, f.height) {
            Vote::Skill(class) => Some(class),
            Vote::NoIcon => None,
            Vote::Conflict => panic!("conflicting action bar"),
        });
    }

    fn verify_live_class(source: &str, mut read: impl FnMut(ClassFrame<'_>) -> Option<CharacterClass>) {
        use crate::capture::{get_foreground_diablo, CaptureStatus, ScreenCapturer};
        use windows::Win32::UI::HiDpi::GetDpiForWindow;
        let expected = std::env::var("HONGHUD_EXPECT_CLASS").unwrap();
        unsafe {
            let _ = crate::SetProcessDpiAwarenessContext(crate::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            crate::RoInitialize(crate::RO_INIT_SINGLETHREADED).unwrap();
        }
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut capture = ScreenCapturer::new(false);
        let mut buf = Vec::new();
        let mut tracker = ClassTracker::default();
        let mut hits = 0;
        let mut last_target = None;
        let mut require_return = std::env::var_os("HONGHUD_TEST_REFOCUS").is_some();
        let mut saw_background = false;
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(120));
            let foreground = get_foreground_diablo();
            if foreground != last_target {
                tracker.interrupt_sampling();
                if require_return && foreground.is_none() && hits >= 3 {
                    assert_eq!(tracker.confirmed().map(CharacterClass::id), Some(expected.as_str()));
                    saw_background = true;
                    capture.detach();
                    eprintln!("background retained {expected}");
                }
                if saw_background && foreground.is_some() {
                    assert_eq!(tracker.confirmed().map(CharacterClass::id), Some(expected.as_str()));
                    require_return = false;
                }
                hits = 0;
                last_target = foreground;
            }
            let Some(target) = foreground else { continue };
            capture.attach_window(target);
            if !matches!(capture.grab(&mut buf), CaptureStatus::NewFrame) { continue; }
            let f = ClassFrame::new(&buf, target.width, target.height).unwrap();
            let Some(class) = read(f) else {
                hits = 0;
                continue;
            };
            tracker.update(f, Instant::now(), false);
            if hits < 3 { eprintln!("{} {}x{} dpi={} {source}={class:?} confirmed={:?}",
                capture.backend(), target.width, target.height,
                unsafe { GetDpiForWindow(target.hwnd) }, tracker.confirmed()); }
            assert_eq!(class.id(), expected);
            hits += 1;
            if hits == 3 && !require_return {
                assert_eq!(tracker.confirmed(), Some(class));
                return;
            }
        }
        panic!("Only {hits} readable {source} frames");
    }

    #[test]
    fn restored_window_requires_an_unobstructed_panel() {
        let mut tracker = ClassTracker::default();
        let now = Instant::now();
        for (ms, visible, expected) in [
            (0, false, None), (120, true, None), (240, true, Some(Barbarian)),
            (360, false, Some(Barbarian)),
        ] {
            let name = if visible { "restored-tab" } else { "restored-covered" };
            let mut img = image::open(format!("../../test/fixtures/class/{name}.png")).unwrap().into_rgba8();
            for pixel in img.pixels_mut() { pixel.0.swap(0, 2); }
            let f = ClassFrame::new(img.as_raw(), 2542, 1333).unwrap();
            assert_eq!(f.class_tab(), visible.then_some(Barbarian));
            tracker.update(f, now + Duration::from_millis(ms), false);
            assert_eq!(tracker.confirmed(), expected);
        }
    }

    #[test]
    fn right_anchored_tabs_survive_client_resize() {
        use image::imageops::{crop_imm, resize, FilterType};
        use CharacterClass::*;
        for (name, class) in [
            ("tab-paladin-tree", Paladin),
            ("tab-tree-side", Barbarian),
            ("tab-eternal-warlock-tree", Warlock),
            ("window-warlock", Warlock),
            ("window-tree", Barbarian),
        ] {
            let mut source = image::open(format!("../../test/fixtures/class/{name}.png")).unwrap().into_rgba8();
            for pixel in source.pixels_mut() { pixel.0.swap(0, 2); }
            let corner = crop_imm(&source, source.width() - 360, 0, 360, 135).to_image();
            for (w, h) in [(1920, 1080), (1600, 900), (3440, 1440), (1920, 1200), (3840, 2160)] {
                let scaled = |n: u32| (n * h + source.height() / 2) / source.height();
                let patch = resize(&corner, scaled(360), scaled(135), FilterType::Triangle);
                let mut img = image::RgbaImage::new(w, h);
                image::imageops::replace(&mut img, &patch, (w - patch.width()).into(), 0);
                let read = |img: &image::RgbaImage| {
                    ClassFrame::new(img.as_raw(), w as usize, h as usize).unwrap().class_tab()
                };
                assert_eq!(read(&img), Some(class), "{name} {w}x{h}");
                img.as_mut()[..(w * scaled(65) * 4) as usize].fill(0);
                assert_eq!(read(&img), None);
            }
        }
    }

    #[test]
    fn seasonal_hud_and_map_preserve_the_confirmed_class() {
        let path = std::path::Path::new("../../test/fixtures/realms");
        let load = |name: &str| {
            let mut im = image::open(path.join(name)).unwrap().into_rgba8();
            for pixel in im.pixels_mut() { pixel.0.swap(0, 2); }
            im
        };
        let slots = load("realm-eternal-weapons.png");
        let gear = ClassFrame::new(slots.as_raw(), slots.width() as _, slots.height() as _).unwrap();
        assert!(gear.equipment_visible());
        assert_eq!(gear.weapon_layout(), Some(Barbarian));
        let hud = load("realm-season-hud.png");
        let map = load("realm-season-map.png");
        let hud = ClassFrame::new(hud.as_raw(), hud.width() as _, hud.height() as _).unwrap();
        let map = ClassFrame::new(map.as_raw(), map.width() as _, map.height() as _).unwrap();
        assert_eq!(hud.hud_center().and_then(|c| hud.resource_class(c)), Some(Barbarian));
        assert!(map.hud_center().is_none());
        let now = Instant::now();
        let mut tracker = ClassTracker::default();
        for (ms, frame, expected) in [
            (0, hud, None), (120, hud, Some(Barbarian)), (240, map, Some(Barbarian)),
            (60_240, map, Some(Barbarian)), (60_360, hud, Some(Barbarian)),
            (60_480, gear, Some(Barbarian)),
        ] {
            assert!(!frame.character_selection());
            tracker.update(frame, now + Duration::from_millis(ms), false);
            assert_eq!(tracker.confirmed(), expected);
        }
    }

    #[test]
    fn split_amber_and_gold_cannot_turn_a_barbarian_into_a_paladin() {
        let mut flare = ["barbarian-flare-0.png", "barbarian-flare-1.png"].map(|file| {
            image::open(std::path::Path::new("../../test/fixtures/realms").join(file)).unwrap().into_rgba8()
        });
        for img in &mut flare {
            for px in img.pixels_mut() { px.0.swap(0, 2); }
        }
        let [a, b] = flare.each_ref().map(|i| ClassFrame::new(i.as_raw(), 2560, 1440).unwrap());
        assert_eq!(a.hud_center(), Some(1024.));
        assert_eq!(b.hud_center(), Some(1024.));
        assert!(a.resource_rim(1024.) && b.resource_rim(1024.));
        let rage = hud_with_orb([150, 62, 9]);
        let faith = hud_with_orb([174, 132, 79]);
        let rage = ClassFrame::new(&rage, 2048, 1152).unwrap();
        let faith = ClassFrame::new(&faith, 2048, 1152).unwrap();
        let mut tracker = ClassTracker::default();
        let now = Instant::now();
        for (ms, frame, expected) in [
            (0, a, None), (127, b, None),
            (300, rage, None), (420, rage, Some(Barbarian)),
            (540, a, Some(Barbarian)), (667, b, Some(Barbarian)),
            (810, faith, Some(Barbarian)), (930, faith, Some(Paladin)),
            (1050, a, Some(Paladin)), (1177, b, Some(Paladin)),
        ] {
            tracker.update(frame, now + Duration::from_millis(ms), false);
            assert_eq!(tracker.confirmed(), expected, "at {ms}");
        }
    }

    #[test]
    fn equipment_confirms_without_an_orb_and_the_lobby_clears_confirmation() {
        let mut gear = vec![0; 2048 * 1152 * 4];
        let red = [140, 15, 15];
        for y in [741, 746, 751] {
            for x in [1327, 1331, 1337, 1343, 1347] {
                paint(&mut gear, x, y, red);
            }
        }
        for y in [21, 26, 31] {
            for x in [1760, 1788] {
                paint(&mut gear, x, y, red);
            }
        }
        for (x, top, bottom) in [
            (1597, 590, 699),
            (1750, 595, 689),
            (1818, 595, 689),
            (1980, 590, 699),
        ] {
            for y in [top, bottom] {
                for column in x - 21..=x + 21 {
                    paint(&mut gear, column, y - 2, [75; 3]);
                }
            }
        }
        let hidden = vec![0; gear.len()];
        let mut lobby = vec![0; gear.len()];
        for (x, y, spacing) in [(920, 18, 19), (310, 454, 75), (1791, 1010, 64)] {
            for offset in -2..=2 {
                paint(&mut lobby, (x + offset * spacing) as usize, y, red);
            }
        }
        let now = Instant::now();
        let mut tracker = ClassTracker::default();
        for (ms, pixels, expected) in [
            (0, &gear, Some(Barbarian)),
            (120, &hidden, Some(Barbarian)),
            (136, &lobby, None),
            (152, &hidden, None),
        ] {
            let frame = ClassFrame::new(pixels, 2048, 1152).unwrap();
            tracker.update(frame, now + Duration::from_millis(ms), frame.character_selection());
            assert_eq!(tracker.confirmed(), expected);
        }
    }
}
