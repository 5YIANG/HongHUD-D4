//! War plans. Read only demonstrated UI signals, independently of the planner.
//! Screen samples use the height of the 1440p capture as the reference unit.
use crate::build_data::{BuildData, BuildVariant, WarplanBranch};
use crate::paragon::Frame;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct WarplanView {
    pub branch: Option<String>,
    pub level: Option<u32>,
    pub available: Option<u32>,
    pub located: bool,
    pub has_targets: bool,
    pub omitted: bool,
    pub marks: Vec<WarplanMark>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct WarplanMark {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub target: u32,
    pub current: Option<u32>,
    pub locked: Option<bool>,
}

const UNDERCITY: &str = "Warplans_Undercity";

struct Panel<'a> {
    pixels: &'a [u8],
    width: i32,
    height: i32,
    scale: f32,
}

impl<'a> Panel<'a> {
    fn new(frame: &Frame<'a>) -> Option<Self> {
        let (w, h) = (frame.width, frame.height);
        if h < 576 || w < h * 5 / 4 || frame.pixels.len() != w * h * 4 {
            return None;
        }
        Some(Self {
            pixels: frame.pixels,
            width: w as i32,
            height: h as i32,
            scale: h as f32 / 1440.0,
        })
    }

    fn px(&self, n: i32) -> i32 {
        (n as f32 * self.scale).round() as i32
    }

    fn color(&self, x: i32, y: i32) -> [i32; 3] {
        if !(0..self.width).contains(&x) || !(0..self.height).contains(&y) {
            return [0; 3];
        }
        let offset = ((y * self.width + x) * 4) as usize;
        let p = &self.pixels[offset..offset + 3];
        [p[2] as i32, p[1] as i32, p[0] as i32]
    }

    fn light(&self, x: i32, y: i32) -> i32 {
        let [r, g, b] = self.color(x, y);
        (r + 2 * g + b) / 4
    }

    // The two side panels are attached to opposite edges, not centered in
    // the viewport. The tree itself can move independently of the header.
    fn right(&self, x: i32) -> i32 {
        self.width + self.px(x - 2560)
    }

    // Each row encodes 32 cells of the observed zh-CN caption. Majority
    // sampling avoids trusting a few bright pixels or a selected tab alone.
    fn label(&self, rect: [i32; 4], rows: [u32; 8], ink: impl Fn([i32; 3]) -> bool) -> u32 {
        let [x, y, w, h] = rect;
        let origin = if x > 1280 { self.width - self.px(2560) } else { 0 };
        let mut errors = 0;
        for (j, row) in rows.into_iter().enumerate() {
            let mut got = 0u32;
            for i in 0..32 {
                let mut on = 0;
                for dy in 0..3 {
                    for dx in 0..3 {
                        let u = (i * 6 + dx * 2 + 1) * w / (32 * 6);
                        let v = (j as i32 * 6 + dy * 2 + 1) * h / (8 * 6);
                        let map = |n| ((n as f32 + 0.5) * self.scale) as i32;
                        on += ink(self.color(origin + map(x + u), map(y + v))) as i32;
                    }
                }
                if on >= 4 {
                    got |= 1 << i;
                }
            }
            errors += (row ^ got).count_ones();
        }
        errors
    }

    fn page(&self) -> bool {
        // Reject gameplay and unrelated tabs before reading any glyphs.
        let mut plate = 0;
        for x in [166, 278, 659, 770] {
            let x = self.px(x);
            let light = self.light(x, self.px(130));
            let edge = self.light(x, self.px(95)).max(self.light(x, self.px(168)));
            if light < 45 || light * 3 < edge * 5 {
                return false;
            }
            plate += light;
        }
        // The opposite panel can dim when focus moves to the activity tree.
        let ink = plate / 2;
        self.label(
            [389, 114, 160, 33],
            [
                0x0e120034, 0x3e103454, 0x1a103434, 0x1a124064, 0x1e12787a, 0x1416002a, 0x0416006a, 0x2810085a,
            ],
            |[r, g, b]| r + 2 * g + b < ink,
        ) <= 50
    }

    fn level(&self) -> Option<u32> {
        // Only the observed "0/7" is evidenced. Never infer ranks from a
        // branch level, an empty points counter or a dimmed node.
        if self.light(self.right(2431), self.px(264)) > 24 {
            return None;
        }
        (self.label(
            [2424, 254, 36, 20],
            [
                0x3ff600f8, 0x3876031c, 0x0803060c, 0x0c01860c, 0x0600c60c, 0x0700660c, 0x0380771c,
                0x018031f8,
            ],
            |[r, g, b]| r + 2 * g + b > 136,
        ) <= 21)
            .then_some(0)
    }

    fn available(&self) -> Option<u32> {
        if self.color(self.right(1783), self.px(286))[0] > 30 {
            return None;
        }
        (self.label(
            [1772, 270, 22, 31],
            [
                0x00000000, 0x07f81f80, 0x1ff00ff0, 0x7fc00ff8, 0x7fc00ff8, 0x1ff00ff0, 0x0ff01fe0,
                0x00387800,
            ],
            |[r, g, b]| r - g.max(b) > 40,
        ) <= 24)
            .then_some(0)
    }

    fn root(&self) -> Result<Option<(i32, i32)>, ()> {
        // White diamond with darker inner and outer rails at all four sides.
        // Locate it in the viewport; the nominal header position is not a pose.
        let mut best = 0;
        let mut found: Option<(i32, i32)> = None;
        for y in (380..=1150).step_by(3) {
            for x in (1730..=2450).step_by(3) {
                let (x, y) = (self.right(x), self.px(y));
                if self.light(x, y - self.px(45)) < 57 {
                    continue;
                }
                let mut score = 0;
                let mut votes = 0;
                for sx in [-1, 1] {
                    for sy in [-1, 1] {
                        for dx in [6, 13, 33, 40] {
                            let l = |d| self.light(x + sx * self.px(dx), y + sy * self.px(d - dx));
                            let center = l(46);
                            let contrast = center - l(36).max(l(56));
                            if center > 57 && contrast > 20 {
                                score += contrast;
                                votes += 1;
                            }
                        }
                    }
                }
                if votes < 10 {
                    continue;
                }
                // Reject two disjoint roots instead of picking one by scan order.
                if found.is_some_and(|(u, v)| (u - x).abs().max((v - y).abs()) > self.px(10)) {
                    return Err(());
                }
                if score > best {
                    best = score;
                    found = Some((x, y));
                }
            }
        }
        Ok(found)
    }

    fn ring(&self, x: i32, y: i32) -> bool {
        if x < self.right(1710) || x > self.right(2470) || y < self.px(382) || y > self.px(1162) {
            return false;
        }
        // Coloured inner disc and desaturated metal border. Do not mark a
        // projected coordinate where the rim is obscured or offscreen.
        let mut votes = 0;
        for (dx, dy) in [
            (22, 0),
            (15, 15),
            (0, 22),
            (-15, 15),
            (-22, 0),
            (-15, -15),
            (0, -22),
            (15, -15),
        ] {
            let chroma = |dx, dy| {
                let [r, g, b] = self.color(x + self.px(dx), y + self.px(dy));
                r.max(g) - b
            };
            let inner = chroma(dx, dy);
            let outer = chroma(dx * 3 / 2, dy * 3 / 2);
            if inner >= 2 && inner >= outer + 2 && outer <= 3 {
                votes += 1;
            }
        }
        votes >= 5
    }

    fn locate(&self, branch: &WarplanBranch, (x, y): (i32, i32)) -> Option<Vec<(u32, i32, i32)>> {
        let root = branch.nodes.iter().find(|n| n.kind == "root")?;
        let mut hits = Vec::new();
        for node in &branch.nodes {
            if !matches!(node.kind.as_str(), "passive" | "choice") {
                continue;
            }
            // Catalog axes are in different units. Both are relative to the
            // actual root, not a node ID, array order or a build's targets.
            let dx = (node.x - root.x) * self.scale * (100.0 / 800.0);
            let dy = (node.y - root.y) * self.scale * (112.5 / 480.0);
            let (nx, ny) = (
                x.saturating_add(dx.round() as i32),
                y.saturating_add(dy.round() as i32),
            );
            if self.ring(nx, ny) {
                hits.push((node.id, nx, ny));
            }
        }
        // Independent agreement on both sides of the tree.
        (hits.len() >= 3 && hits.iter().any(|&(_, nx, _)| nx < x) && hits.iter().any(|&(_, nx, _)| nx > x))
            .then_some(hits)
    }
}

// The observed mouse layout shows the whole tree. Its two-dimensional
// catalog transform differs from the controller's scrollable viewport.
// Samples below use reference pixels relative to the right edge at 1152p.
const TABS: [(&str, [u32; 8], [u32; 8]); 9] = [
    (
        "Warplans_General",
        [
            0x2150488a, 0x6358099a, 0xfbde0b5e, 0x335e0a1a, 0x33da0bdf, 0x6b9a0bcd, 0x23d6081f, 0x00140095,
        ],
        [
            0x00000000, 0x635a519a, 0xfbdec35e, 0x335e421a, 0x33da43df, 0x639a43cd, 0xaa96580d, 0x26154091,
        ],
    ),
    (
        "Warplans_Whispers",
        [
            0x0012124a, 0x001423da, 0x001743da, 0x001f035e, 0x001d23de, 0x001413cb, 0x0010fada, 0x0000429a,
        ],
        [
            0x00000000, 0x001623db, 0x001743da, 0x0016435e, 0x001f27de, 0x001713cb, 0x00161ada, 0x001aeade,
        ],
    ),
    (
        "Warplans_NightmareDungeons",
        [
            0x0040420a, 0x005f2bdf, 0x00e4fbde, 0x03cc2bcb, 0x03cc6bc4, 0x03c43bca, 0x0224ab84, 0x04044363,
        ],
        [
            0x00000000, 0x005f6bdf, 0x00e4fbde, 0x01c4fbdf, 0x03ccebc4, 0x03c4fbca, 0x03e4ab0d, 0x0504e7a2,
        ],
    ),
    (
        "Warplans_Helltide",
        [
            0x00040008, 0x001ffa4c, 0x001f0bdf, 0x001f10dc, 0x001ef8dc, 0x001913ec, 0x001113c5, 0x00110858,
        ],
        [
            0x00000000, 0x001ef84c, 0x001f4bdf, 0x001f50dc, 0x001ef2dc, 0x001953ec, 0x001853c5, 0x0011f15c,
        ],
    ),
    (
        "Warplans_Undercity",
        [
            0x00081104, 0x0018220e, 0x000b431f, 0x001c035f, 0x0018231f, 0x000a131f, 0x001dfb15, 0x00164311,
        ],
        [
            0x00000000, 0x001a200e, 0x000b431f, 0x001a479d, 0x001a221f, 0x000a131f, 0x001d1b5f, 0x0010eb1f,
        ],
    ),
    (
        "Warplans_BossLair",
        [
            0x00121086, 0x001e124c, 0x001d0352, 0x001e419e, 0x001f7196, 0x001f401f, 0x000a4a5e, 0x00144a24,
        ],
        [
            0x00000000, 0x001e904c, 0x001e2252, 0x001f7196, 0x001f7196, 0x001c501f, 0x000e524e, 0x00145215,
        ],
    ),
    (
        "Warplans_InfernalHordes",
        [
            0x0004200a, 0x001ffa5a, 0x001f7bcf, 0x001f78cf, 0x001e78dc, 0x00197bfe, 0x0019e3cd, 0x0011c848,
        ],
        [
            0x00002000, 0x001ef85a, 0x001f7bcf, 0x001ff8cf, 0x001efadc, 0x00197bfe, 0x00186bdf, 0x0011d149,
        ],
    ),
    (
        "Warplans_Pit",
        [
            0x00000284, 0x000003df, 0x000003bf, 0x000003c1, 0x000003df, 0x000003bf, 0x000003dd, 0x0000035a,
        ],
        [
            0x00000004, 0x000003df, 0x000003bf, 0x000003d7, 0x000003df, 0x000003bf, 0x000003dd, 0x0000035b,
        ],
    ),
    (
        "Warplans_Seasonal_General",
        [
            0x200a1004, 0xfa4252df, 0x4bd56bde, 0x7bd1317f, 0x4a5b73d6, 0x2b912bcf, 0x985323f6, 0x31882284,
        ],
        [
            0x00000000, 0xfa4210ff, 0x6bd563de, 0x6bd52fdf, 0x6a5b71d6, 0x3b91a1cf, 0xf853a9ee, 0x71992384,
        ],
    ),
];

fn differences<const N: usize>(left: &[u32; N], right: &[u32; N]) -> u32 {
    left.iter().zip(right).map(|(a, b)| (a ^ b).count_ones()).sum()
}

struct Mouse<'a>(&'a Panel<'a>);

#[derive(Default, Clone, Copy)]
struct Rim {
    x: i32,
    y: i32,
    strength: i32,
    red: i32,
    blue: i32,
    white: i32,
}

impl Mouse<'_> {
    fn pos(&self, x: i32, y: i32) -> (i32, i32) {
        let h = self.0.height;
        if h == 1152 {
            return (self.0.width + x - 2048, y);
        }
        if h == 1440 {
            return (self.0.width + ((10 * (x - 2048) + 5) >> 3), (10 * y + 5) >> 3);
        }
        let scale = |n: i32| ((2 * n + 1) * h).div_euclid(2304);
        (self.0.width + scale(x - 2048), scale(y))
    }

    fn rgb(&self, x: i32, y: i32) -> [i32; 3] {
        let (x, y) = self.pos(x, y);
        self.0.color(x, y)
    }

    fn gray(&self, x: i32, y: i32) -> i32 {
        let (x, y) = self.pos(x, y);
        self.0.light(x, y)
    }

    fn red(&self, x: i32, y: i32) -> i32 {
        let [r, g, b] = self.rgb(x, y);
        r - g.max(b)
    }

    fn fingerprint(&self, [x, y, w, h]: [i32; 4], ink: impl Fn(i32, i32) -> bool) -> [u32; 8] {
        std::array::from_fn(|j| {
            let dy = (2 * j as i32 + 1) * h / 16;
            let mut row = 0;
            for i in 0..32 {
                let dx = (2 * i + 1) * w / 64;
                row |= u32::from(ink(x + dx, y + dy)) << i;
            }
            row
        })
    }

    // The tree and title dim together while focus is on the left.
    fn dimmed(&self) -> bool {
        !(1630..1700)
            .step_by(2)
            .any(|x| (172..193).step_by(3).any(|y| self.gray(x, y) > 140))
    }

    fn branch(&self) -> Option<&'static str> {
        // Require agreement of selected tab and its zh-CN caption. The
        // catalog can be reordered or lack one tree, so never index into it.
        let mut chosen = None;
        for (i, (key, low, native)) in TABS.iter().enumerate() {
            let caption = if self.0.height == 1440 { native } else { low };
            let x = 1468 + i as i32 * 51;
            let mut votes = 0;
            for dy in (97..=137).step_by(3) {
                for dx in [-17, 17] {
                    votes += i32::from(self.red(x + dx, dy) > 22);
                }
            }
            if votes >= 14 && chosen.replace((*key, caption)).is_some() {
                return None;
            }
        }
        let (key, caption) = chosen?;
        let title = self.fingerprint([1628, 171, 135, 23], |x, y| self.gray(x, y) >= 115);
        if differences(&title, caption) <= 14 {
            return Some(key);
        }
        // Fractional window sizes shift thin glyphs across sample boundaries.
        // Compare both reference rasters at nearby pixel phases, and require
        // the selected tab to beat every other title (including short names).
        if key == UNDERCITY
            && self.0.label(
                [2035, 215, 112, 28],
                [
                    0x62082018, 0xee50fe7c, 0x6e60567e, 0xfa20fe7e, 0x7a10563e, 0x7e04767e, 0xfbde565e, 0x94705042,
                ],
                |[r, g, b]| r + 2 * g + b > 208,
            ) <= 45
        {
            return Some(key);
        }
        let threshold = if self.dimmed() { 45 } else { 75 };
        let mut scores = [u32::MAX; 9];
        for dy in -1..=1 {
            for dx in -1..=1 {
                let title = self.fingerprint([1628, 171, 135, 23], |x, y| {
                    let (u, v) = self.pos(x, y);
                    self.0.light(u + dx, v + dy) >= threshold
                });
                for (score, (_, low, native)) in scores.iter_mut().zip(TABS.iter()) {
                    *score = (*score).min(differences(&title, low)).min(differences(&title, native));
                }
            }
        }
        let i = TABS.iter().position(|t| t.0 == key)?;
        let error = scores[i];
        scores[i] = u32::MAX;
        let ink: u32 = caption.iter().map(|r| r.count_ones()).sum();
        (error <= ink / 2 + 8 && error + 8 <= *scores.iter().min()?).then_some(key)
    }

    fn level(&self) -> Option<u32> {
        // Numerator plus slash and part of the denominator, independent of
        // branch identity. Unknown digit shapes do not become a zero level.
        const LEVELS: [(u32, [u32; 14]); 6] = [
            (
                3,
                [
                    0x20e180fc, 0x20e18186, 0x10f0c186, 0x10d8c100, 0x10c06180, 0x10c06180, 0x10c060e0,
                    0x10c020e0, 0x10c02100, 0x10c01100, 0x10c01100, 0x10c01106, 0x20c019ce, 0x20c018fc,
                ],
            ),
            (
                1,
                [
                    0x3fd8060, 0x20d8070, 0x20cc078, 0x4c06c, 0x1006060, 0x1806060, 0x1806060, 0x802060,
                    0xc02060, 0x401060, 0x601060, 0x601060, 0x201860, 0x201860,
                ],
            ),
            (
                3,
                [
                    0x3fd80fc, 0x20d8186, 0x20cc186, 0x4c100, 0x1006180, 0x1806180, 0x18060e0, 0x8020e0,
                    0xc02100, 0x401100, 0x601100, 0x601106, 0x2019ce, 0x2018fc,
                ],
            ),
            (
                2,
                [
                    0x3fd81fc, 0x20d818c, 0x20cc106, 0x4c106, 0x1006100, 0x1806180, 0x1806180, 0x8020c0,
                    0xc02060, 0x401020, 0x601010, 0x601018, 0x2019fe, 0x2019fe,
                ],
            ),
            (
                0,
                [
                    0x3fd80fc, 0x20d818c, 0x20cc106, 0x4c106, 0x1006106, 0x1806106, 0x1806106, 0x802106,
                    0xc02106, 0x401106, 0x601106, 0x601106, 0x2019dc, 0x2018f8,
                ],
            ),
            (
                10,
                [
                    0x203f060, 0x2021070, 0x21061878, 0x2106186c, 0x1861860, 0x1861860, 0x1861860, 0xc61860,
                    0xc61860, 0x661860, 0x661860, 0x661860, 0x233060, 0x21e060,
                ],
            ),
        ];
        const NATIVE: [(u32, [u32; 14]); 6] = [
            (
                3,
                [
                    0x10078, 0x20c180f8, 0x30b08184, 0x30988300, 0x30808300, 0x30804180, 0x308040e0,
                    0x308060e0, 0x30806180, 0x30806300, 0x30803300, 0x30803304, 0x30801b84, 0x2080198c,
                ],
            ),
            (
                1,
                [
                    0x7f90040, 0x7f98060, 0x6088058, 0x2008048, 0x3008040, 0x3004040, 0x1804040, 0x1806040,
                    0x806040, 0x806040, 0x403040, 0x403040, 0x401840, 0x601840,
                ],
            ),
            (
                3,
                [
                    0x7f90078, 0x7f980f8, 0x6088184, 0x2008300, 0x3008300, 0x3004180, 0x18040e0, 0x18060e0,
                    0x806180, 0x806300, 0x403300, 0x403304, 0x401b84, 0x60198c,
                ],
            ),
            (
                2,
                [
                    0x7f90070, 0x7f981f8, 0x6088304, 0x2008304, 0x3008300, 0x3004300, 0x1804180, 0x1806080,
                    0x8060c0, 0x806040, 0x403030, 0x403018, 0x401808, 0x601bfc,
                ],
            ),
            (
                0,
                [
                    0x7f90070, 0x7f980f8, 0x6088304, 0x2008304, 0x3008304, 0x3004304, 0x1804304, 0x1806304,
                    0x806304, 0x806304, 0x403304, 0x403304, 0x401984, 0x601998,
                ],
            ),
            (
                10,
                [
                    0x401c040, 0x603f060, 0x3041858, 0x23041848, 0x3041840, 0x1841840, 0x1841840, 0x841840,
                    0x841840, 0x841840, 0x441840, 0x441840, 0x661840, 0x677040,
                ],
            ),
        ];
        let read = std::array::from_fn(|j| {
            let mut row = 0;
            for i in 0..30 {
                row |= u32::from(self.gray(1939 + i, 204 + j as i32) >= 110) << i;
            }
            row
        });
        let levels = if self.0.height == 1440 { &NATIVE } else { &LEVELS };
        let mut known = levels.iter().filter(|(_, glyph)| differences(glyph, &read) <= 9);
        let level = known.next()?.0;
        known.next().is_none().then_some(level)
    }

    fn available(&self) -> Option<u32> {
        let zero = self.fingerprint([1418, 216, 17, 25], |x, y| self.red(x, y) >= 85);
        (self.red(1426, 229) < 40
            && differences(
                &zero,
                if self.0.height == 1440 {
                    &[
                        0x00000000, 0x03f81f00, 0x3fe007f0, 0x3f8007fc, 0x3f8007fc, 0x3fe007fc, 0x0fe01fc0,
                        0x007ff800,
                    ]
                } else {
                    &[
                        0x00007800, 0x03fe07f0, 0x0ff807f0, 0x3ff807fc, 0x3ff807fc, 0x0ff807f0, 0x03f807f0,
                        0x001ff800,
                    ]
                },
            ) <= 14)
            .then_some(0)
    }

    // Node badges in the game read current/max. They are separate from
    // the author-provided target. Verify the full fraction and its denominator.
    fn rank(&self, rim: Rim, max: u32, choice: bool) -> Option<u32> {
        const ZERO_OF_THREE: [u64; 16] = [
            0x39c40398, 0x38460708, 0x30660604, 0x30060604, 0x30030604, 0x38030604, 0x1e038604, 0xe018604,
            0x30008604, 0x70008604, 0x6000c604, 0x6000c604, 0x3060470c, 0x38406308, 0x1fc063f8, 0xf8070f0,
        ];
        const ONE_OF_THREE: [u64; 16] = [
            0x1fcc00c0, 0x38c400e0, 0x304600f8, 0x304200d8, 0x300300c0, 0x300300c0, 0x380300c0, 0x1e0300c0,
            0x380180c0, 0x3001c0c0, 0x2000c0c0, 0x2000c0c0, 0x206040c0, 0x306040c0, 0x3cc060c0, 0x1fc020c0,
        ];
        const CHOICE_1_A: [u64; 16] = [
            0x1f8c00c0, 0x30c600f0, 0x30e600d8, 0x300600c8, 0x300300c0, 0x300300c0, 0x1e0300c0, 0x1e0100c0,
            0x380100c0, 0x700080c0, 0x6000c0c0, 0x6000c0c0, 0x7060c0c0, 0x30c060c0, 0x1fc060c0, 0xf007000,
        ];
        const CHOICE_1_B: [u64; 16] = [
            0x7800040, 0x1cc60060, 0x38620078, 0x3062005c, 0x3003004c, 0x30030040, 0x38038040, 0x1f018040,
            0xf018040, 0x3000c040, 0x3000c040, 0x30004040, 0x30004040, 0x30206040, 0x38602040, 0x1fc02040,
        ];
        const ONE_OF_25: [u64; 16] = [
            0xff0fc20060,
            0xff0fe30070,
            0x318630078,
            0x31873007c,
            0x310010064,
            0x310018060,
            0x3318008060,
            0xff08008060,
            0x830c00c060,
            0x800e00c060,
            0x800700e060,
            0x8003006060,
            0x8000807060,
            0x8300c03060,
            0xc300603060,
            0xff1ff03060,
        ];
        const ONE_HD: [u64; 16] = [
            0xf080080, 0x1f8c00c0, 0x70ce00f0, 0x70c600d0, 0x700600c0, 0x700700c0, 0x300300c0, 0x1e0300c0,
            0x1e0100c0, 0x300100c0, 0x600080c0, 0x600080c0, 0x6000c0c0, 0x60e0c0c0, 0x31c0e0c0, 0x1f8060c0,
        ];
        const CA_HD: [u64; 16] = [
            0x3f8c00c0, 0x39cc00c0, 0x30cc00f0, 0x200400d8, 0x200200c0, 0x200200c0, 0x300300c0, 0x3c0300c0,
            0x380300c0, 0x200180c0, 0x600180c0, 0x4000c0c0, 0x6040c0c0, 0x20c0c0c0, 0x31c040c0, 0x1f006000,
        ];
        const CB_HD: [u64; 16] = [
            0xf080080, 0xf8c00c0, 0x18ce00e0, 0x306600d8, 0x300700c8, 0x300300c0, 0x300300c0, 0x1f0100c0,
            0xf0100c0, 0x180180c0, 0x300080c0, 0x7000c0c0, 0x7000c0c0, 0x7060c0c0, 0x3060e0c0, 0x1fc060c0,
        ];
        const ONE_OF_25_NATIVE: [u64; 16] = [
            0x0,
            0x1fe0fc20040,
            0x238420078,
            0x23863007c,
            0x23023004c,
            0x230030044,
            0x3238018040,
            0xfe18018040,
            0x1ce1801c040,
            0x1820c00c040,
            0x1800600c040,
            0x18003004040,
            0x18003804040,
            0x18001806040,
            0x1c200c02040,
            0xce3fe03040,
        ];
        const CC_HD: [u64; 16] = [
            0xf040080, 0x1fce00e0, 0x19c600e0, 0x306600f0, 0x300200d8, 0x300200c0, 0x300300c0, 0x100100c0,
            0x1e0180c0, 0x180180c0, 0x300180c0, 0x2001c0c0, 0x2000c0c0, 0x206060c0, 0x306060c0, 0x18e060c0,
        ];
        const CD_HD: [u64; 16] = [
            0x0, 0xf0400c0, 0x18e600f0, 0x306600f0, 0x306300c8, 0x300300c8, 0x100100c0, 0x180100c0,
            0xf0100c0, 0xf0080c0, 0x300080c0, 0x3000c0c0, 0x3000c0c0, 0x300060c0, 0x306060c0, 0x18e060c0,
        ];
        const ONE_HD_B: [u64; 16] = [
            0x0, 0xf8c00c0, 0x1fcc00e0, 0x30e600f0, 0x300600c8, 0x300700c8, 0x300300c0, 0x180100c0,
            0xf0100c0, 0x1e0100c0, 0x300080c0, 0x7000c0c0, 0x7000c0c0, 0x7060c0c0, 0x3060c0c0, 0x1fc060c0,
        ];
        const CHOICE_1_C: [u64; 16] = [
            0x7800000, 0xfc60060, 0x38660078, 0x38670058, 0x30030048, 0x38038040, 0x18018040, 0xf018040,
            0xf008040, 0x18008040, 0x3000c040, 0x30004040, 0x30006040, 0x30306040, 0x18606040, 0xfc03040,
        ];
        const CHOICE_1_D: [u64; 16] = [
            0x7800040, 0xfc20060, 0x1c620070, 0x18220078, 0x30030044, 0x38030040, 0x18018040, 0x1c018040,
            0xf00c040, 0x1800c040, 0x3000c040, 0x30004040, 0x30006040, 0x30302040, 0x38202040, 0x1c602040,
        ];
        const ONE_OF_THREE_B: [u64; 16] = [
            0x1fc40060, 0x38420070, 0x30620078, 0x3003004c, 0x30030040, 0x38038040, 0x1c018040, 0xf018040,
            0x3800c040, 0x3000c040, 0x3000c040, 0x30004040, 0x30206040, 0x38602040, 0x3fc02040, 0xfc03040,
        ];
        const ZERO_HD: [u64; 16] = [
            0x1f8c01f0, 0x39cc0318, 0x20e6060c, 0x2006060c, 0x2006060c, 0x2002060c, 0x1e03060c, 0x1e01060c,
            0x3801060c, 0x2001860c, 0x6001c60c, 0x6001c60c, 0x6060c60c, 0x20e0c61c, 0x1fc063f8, 0x1f8061e0,
        ];
        let (w, ox, templates): (usize, _, &[(u32, [u64; 16])]) = match max {
            3 if self.0.height == 1440 && choice => {
                (32, 0, &[(1, CA_HD), (1, CB_HD), (1, CC_HD), (1, CD_HD)])
            }
            3 if self.0.height == 1440 => (32, 4, &[(0, ZERO_HD), (1, ONE_HD), (1, ONE_HD_B)]),
            25 if self.0.height == 1440 => (42, -6, &[(1, ONE_OF_25_NATIVE)]),
            3 if choice => (
                32,
                0,
                &[
                    (0, ZERO_OF_THREE),
                    (1, CHOICE_1_A),
                    (1, CHOICE_1_B),
                    (1, CHOICE_1_C),
                    (1, CHOICE_1_D),
                ],
            ),
            3 => (
                32,
                4,
                &[(0, ZERO_OF_THREE), (1, ONE_OF_THREE), (1, ONE_OF_THREE_B)],
            ),
            25 => (42, -6, &[(1, ONE_OF_25)]),
            _ => return None,
        };
        let (x, y) = (rim.x + ox - 4, rim.y + if choice { 21 } else { 26 });
        let mut lines = [0u64; 24];
        for (j, line) in lines.iter_mut().enumerate() {
            for i in 0..w + 8 {
                *line |= u64::from(self.gray(x + i as i32, y + j as i32) >= 125) << i;
            }
        }
        let mut value = None;
        for &(rank, template) in templates {
            for (dy, rows) in lines.windows(16).enumerate() {
                for dx in 0..=8 {
                    let mut errors = 0;
                    for (row, expected) in rows.iter().zip(template) {
                        errors += (((row >> dx) & ((1u64 << w) - 1)) ^ expected).count_ones();
                        if errors > 22 {
                            break;
                        }
                    }
                    if errors > 22 {
                        continue;
                    }
                    // The numerator is much thinner than the slash and denominator.
                    // A matching “/25” cannot rescue a covered or altered digit.
                    let (mut points, mut mismatched) = (0, 0);
                    for (row, expected) in rows.iter().zip(template) {
                        points += (expected & 0xfff).count_ones();
                        mismatched += (((row >> dx) ^ expected) & 0xfff).count_ones();
                    }
                    if mismatched * 5 > points {
                        continue;
                    }
                    // Reject a second leading numeral (e.g. 11/25) just outside
                    // the narrow /25 template, instead of accepting its suffix.
                    if max == 25
                        && (0..16)
                            .filter(|j| (-8..0).any(|i| self.gray(x + dx + i, y + dy as i32 + j) >= 125))
                            .take(4)
                            .count()
                            >= 4
                    {
                        continue;
                    }
                    if value.replace(rank).is_some_and(|v| v != rank) {
                        return None;
                    }
                }
            }
        }
        value
    }

    fn center(node: &crate::build_data::WarplanNode) -> Option<(i32, i32)> {
        let x = 1671.0 + node.x * 0.1;
        let y = 557.0 + node.y * 0.1875;
        ((1340.0..=2000.0).contains(&x) && (306.0..=923.0).contains(&y))
            .then_some((x.round() as i32, y.round() as i32))
    }

    fn rim(&self, node: &crate::build_data::WarplanNode) -> Option<Rim> {
        let (x, y) = Self::center(node)?;
        self.rim_at(x, y, node.kind == "choice", 2, 1)
    }

    fn rim_at(&self, x: i32, y: i32, choice: bool, tolerance: i32, gain: i32) -> Option<Rim> {
        // Inner dark line and raised edge sampled on a circle (ordinary)
        // or diamond (mutually exclusive choice). Color alone is insufficient.
        let radial = if choice {
            [
                (18, 0, 24, 0, 27, 0),
                (13, 5, 17, 7, 19, 8),
                (9, 9, 12, 12, 14, 14),
                (5, 13, 7, 17, 8, 19),
            ]
        } else {
            [
                (21, 0, 23, 0, 26, 0),
                (19, 8, 21, 9, 24, 10),
                (15, 15, 16, 16, 18, 18),
                (8, 19, 9, 21, 10, 24),
            ]
        };
        let mut best = Rim::default();
        for dx in -tolerance..=tolerance {
            for dy in -tolerance..=tolerance {
                let mut rim = Rim {
                    x: x + dx,
                    y: y + dy,
                    ..Default::default()
                };
                let mut votes = 0;
                for rot in 0..4 {
                    let pos = |a: i32, b: i32| {
                        let (u, v) = match rot {
                            0 => (a, b),
                            1 => (-b, a),
                            2 => (-a, -b),
                            _ => (b, -a),
                        };
                        (x + dx + u, y + dy + v)
                    };
                    for (a, b, c, d, e, f) in radial {
                        let (u, v) = pos(a, b);
                        let (m, n) = pos(c, d);
                        let contrast = (self.gray(m, n) - self.gray(u, v)) * gain;
                        votes += i32::from(contrast >= 12);
                        rim.strength += contrast.clamp(-35, 35);
                        let (u, v) = pos(e, f);
                        let [r, g, b] = self.rgb(u, v);
                        rim.red += i32::from(r > g.max(b) + 35);
                        rim.blue += i32::from(b > r + 14 && b > 38);
                        rim.white += i32::from(r.min(b).min(g) > 122);
                    }
                }
                if choice && rim.red >= 10 {
                    rim.strength += rim.red * 24;
                }
                if (votes >= 9 || (choice && rim.red >= 10)) && rim.strength > best.strength {
                    best = rim;
                }
            }
        }
        (best.strength >= 190).then_some(best)
    }

    fn active_path(&self, branch: &WarplanBranch, id: u32, rim: Rim) -> bool {
        // A red icon can be unselected. Only accept an active rim AND a
        // lit connection to an actual neighbor for a single-rank node.
        if rim.red < 10 {
            return false;
        }
        branch.edges.iter().any(|&[a, b]| {
            let other = if a == id {
                b
            } else if b == id {
                a
            } else {
                return false;
            };
            let Some((x, y)) = branch.nodes.iter().find(|n| n.id == other).and_then(Self::center) else {
                return false;
            };
            // On short links the tips of the two raised frames reach the
            // outer 40% of the span. Verify three points in the open gap.
            [9, 10, 11].iter().all(|&s| {
                let u = (s * x + (20 - s) * rim.x) / 20;
                let v = (s * y + (20 - s) * rim.y) / 20;
                (-2..=2).any(|d| self.red(u + d, v) > 30 || self.red(u, v + d) > 30)
            })
        })
    }

    fn tooltip(&self, rim: Rim) -> (Option<u32>, Option<bool>) {
        // The anchored tooltip can explicitly say "无法习得" or "尚未学习".
        // Neither a dim icon nor zero spendable points establishes a lock.
        let native = self.0.height == 1440;
        // WGC excludes the cursor. In that capture the red cross itself
        // and the bright hover circle are visible instead of a blue glow.
        let cross = native
            && [(-6, -5), (-5, 7), (6, -4), (6, 8)]
                .into_iter()
                .filter(|(u, v)| self.red(rim.x + u, rim.y + v) > 105)
                .count()
                >= 3;
        if rim.blue >= 7 || (native && (rim.white > 0 || cross)) {
            for (dx, dy, stamp, locked) in [
                (
                    -184,
                    329,
                    if native {
                        [
                            0x7c000200, 0x087e00fc, 0x08440010, 0x0050f8fe, 0xfa400000, 0xf84c5088,
                            0x5040fae4, 0x20208262,
                        ]
                    } else {
                        [
                            0x38000000, 0x7a007818, 0x40003010, 0x7800787e, 0x02001418, 0x7a4c4408,
                            0x006078e4, 0x00000000,
                        ]
                    },
                    true,
                ),
                (
                    -177,
                    -212,
                    if native {
                        [
                            0x00000000, 0x3f200050, 0x0001007e, 0x083c0042, 0x0010187a, 0x067f2462,
                            0x00004342, 0x300c0062,
                        ]
                    } else {
                        [
                            0x00000000, 0x0c2a0842, 0x0041087e, 0x08383f42, 0x00103c5e, 0x06182c16,
                            0x00080942, 0x300c0860,
                        ]
                    },
                    false,
                ),
            ] {
                if native && locked && !cross {
                    continue;
                }
                let x0 = rim.x + dx;
                let y0 = rim.y + dy;
                if !(0..84)
                    .step_by(4)
                    .any(|x| (0..21).step_by(4).any(|y| self.red(x0 + x, y0 + y) > 65))
                {
                    continue;
                }
                for y in rim.y + dy - 3..=rim.y + dy + 3 {
                    for x in rim.x + dx - 3..=rim.x + dx + 3 {
                        let text = self.fingerprint([x, y, 84, 21], |x, y| self.red(x, y) >= 65);
                        if differences(&text, &stamp) <= 10 {
                            return if locked {
                                (None, Some(true))
                            } else {
                                (Some(0), None)
                            };
                        }
                    }
                }
            }
        }
        if rim.white >= 4 {
            for y in rim.y + 322..=rim.y + 328 {
                for x in rim.x - 466..=rim.x - 460 {
                    let text = self.fingerprint([x, y, 86, 21], |x, y| self.gray(x, y) >= 125);
                    if differences(
                        &text,
                        if native {
                            &[
                                0x00000202, 0x7e7efe0a, 0x40021078, 0x4004007c, 0x4043882c, 0x4000007c,
                                0x4030fefa, 0x00430000,
                            ]
                        } else {
                            &[
                                0x00100202, 0x40500008, 0x40101078, 0x40144878, 0x403e8428, 0x40020048,
                                0x4030fe7e, 0x00000000,
                            ]
                        },
                    ) <= 10
                    {
                        return (Some(1), None);
                    }
                }
            }
        }
        (None, None)
    }

    fn locate(
        &self,
        branch: &WarplanBranch,
        targets: &std::collections::HashMap<u32, u32>,
        view: &mut WarplanView,
    ) {
        let mut left = 0;
        let mut right = 0;
        let mut observed = Vec::new();
        for node in &branch.nodes {
            if !matches!(node.kind.as_str(), "passive" | "choice") {
                continue;
            }
            if let Some(rim) = self.rim(node) {
                left += usize::from(rim.x < 1640);
                right += usize::from(rim.x > 1700);
                observed.push((node, rim));
            }
        }
        // Multiple separated confirmations must agree with the current
        // catalog before even the first mark can be emitted.
        if left < 1 || right < 1 || observed.len() * 2 < branch.nodes.len() {
            return;
        }
        view.located = true;
        // A verified hover card can cover a different node or its badge
        // while leaving part of the ring visible. Hide that mark too.
        let tip = observed.iter().find_map(|(_, r)| {
            let evidence = self.tooltip(*r);
            let bounds = match evidence {
                (_, Some(true)) => [r.x - 525, r.y + 72, r.x - 62, r.y + 464],
                (Some(0), _) => [r.x - 517, r.y - 398, r.x - 55, r.y - 55],
                (Some(1), _) => [r.x - 518, r.y + 68, r.x - 60, r.y + 370],
                _ => return None,
            };
            Some((*r, evidence, bounds))
        });
        for (node, rim) in observed {
            let Some(&target) = targets.get(&node.id) else {
                continue;
            };
            if tip.is_some_and(|(_, _, [l, t, r, b])| {
                rim.x + 32 > l && rim.x - 32 < r && rim.y + 28 > t && rim.y - 50 < b
            }) {
                continue;
            }
            let max = node.ranks.unwrap_or(0);
            let (current, locked) = if max == 1 {
                if let Some((_, evidence, _)) = tip.filter(|(r, _, _)| r.x == rim.x && r.y == rim.y) {
                    evidence
                } else if self.active_path(branch, node.id, rim) {
                    (Some(1), None)
                } else {
                    (None, None)
                }
            } else {
                (self.rank(rim, max, node.kind == "choice"), None)
            };
            let (x, y) = self.pos(rim.x, rim.y);
            view.marks.push(WarplanMark {
                id: node.id,
                x,
                y,
                radius: self.0.px(32),
                target,
                current,
                locked,
            });
        }
    }
}

mod pan;

impl WarplanView {
    // Use pointer input only to revoke stale guidance. The newly selected
    // branch must still be identified from the actual image.
    pub(crate) fn leaving(&self, x: i32, y: i32, width: usize, height: usize) -> bool {
        if height == 0 {
            return false;
        }
        let scale = 1152.0 / height as f32;
        let (right, y) = (2048.0 + (x - width as i32) as f32 * scale, y as f32 * scale);
        if (y - 79.0).abs() <= 19.0
            && ((x as f32 * scale - 730.0).abs() <= 20.0 || (right - 2025.0).abs() <= 20.0)
        {
            return true;
        }
        (y - 116.0).abs() <= 25.0
            && TABS.iter().enumerate().any(|(i, (key, _, _))| {
                (right - (1468.0 + 51.0 * i as f32)).abs() <= 23.0 && self.branch.as_deref() != Some(*key)
            })
    }
}

pub(crate) fn page(frame: &Frame<'_>) -> bool {
    Panel::new(frame).is_some_and(|panel| panel.page())
}

pub(crate) fn read(frame: &Frame<'_>, build: &BuildData, variant: &BuildVariant) -> WarplanView {
    let mut view = WarplanView::default();
    let Some(panel) = Panel::new(frame) else {
        return view;
    };
    if !panel.page() {
        return view;
    }
    let mouse = Mouse(&panel);
    let Some(key) = mouse.branch() else { return view };
    view.branch = Some(key.into());
    // Either top tab may be focused. The right tree stays scrollable
    // even when focus returns to the randomized activity list.
    let controller_tab = [-100, 54].into_iter().find(|&start| {
        (0..6)
            .filter(|i| {
                let [r, g, b] = panel.color(panel.width / 2 + panel.px(start + i * 12), panel.px(21));
                r - g.max(b) > 30
            })
            .count()
            >= 4
    });
    if controller_tab.is_none() {
        view.level = mouse.level();
        view.available = mouse.available();
    } else if key == UNDERCITY {
        view.level = panel.level();
        view.available = panel.available();
    }
    let Some(branch) = build.warplan_branch(key) else {
        return view;
    };
    let Some(targets) = variant.warplan_targets(branch) else {
        view.omitted = variant
            .source
            .as_ref()
            .and_then(|s| s.fields.get("warplan"))
            .and_then(|v| v.as_object())
            .is_some_and(|m| !m.contains_key(key));
        return view;
    };
    view.has_targets = true;
    if controller_tab.is_none() {
        mouse.locate(branch, &targets, &mut view);
        return view;
    }
    // On the dimmed Undercity screen the white root is more reliable.
    // A clipped root permits a fresh fit, two conflicting roots do not.
    let nodes = if key == UNDERCITY && controller_tab == Some(-100) {
        match panel.root() {
            Err(()) => return view,
            Ok(Some(root)) => panel.locate(branch, root),
            Ok(None) => mouse.panned_nodes(branch),
        }
    } else {
        mouse.panned_nodes(branch)
    };
    let Some(nodes) = nodes else { return view };
    view.located = true;
    for (id, x, y) in nodes {
        let Some(&target) = targets.get(&id) else { continue };
        view.marks.push(WarplanMark {
            id,
            x,
            y,
            radius: panel.px(32),
            target,
            current: None,
            locked: None,
        });
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{imageops, RgbaImage};

    #[test]
    fn navigation_revokes_only_on_other_tabs_or_close() {
        let view = WarplanView {
            branch: Some(UNDERCITY.into()),
            ..Default::default()
        };
        assert!(!view.leaving(1671, 116, 2048, 1152));
        assert!(!view.leaving(1671, 870, 2048, 1152));
        assert!(view.leaving(1519, 116, 2048, 1152));
        assert!(view.leaving(912, 99, 2560, 1440));
        assert!(view.leaving(2531, 99, 2560, 1440));
    }

    fn screenshot() -> RgbaImage {
        let mut image = image::load_from_memory(include_bytes!("../../../test/fixtures/war-plans.png"))
            .unwrap()
            .into_rgba8();
        for p in image.pixels_mut() {
            p.0.swap(0, 2);
        }
        image
    }

    fn frame(image: &RgbaImage) -> Frame<'_> {
        Frame {
            pixels: image.as_raw(),
            width: image.width() as usize,
            height: image.height() as usize,
        }
    }

    fn sample() -> BuildData {
        // 74415 catalog positions and 25BM/5 allocation. IDs have meaning
        // only inside a branch; a reused ID is present in the next variant.
        let nodes = [
            (549, 0, 1680),
            (550, -1600, 720),
            (560, -2400, 240),
            (562, -800, -720),
            (563, 800, -720),
            (565, 0, -1200),
            (688, 1600, -240),
            (690, 2400, 240),
            (692, -1600, -240),
            (705, 1600, 720),
            (712, 0, -240),
            (551, 0, 720),
        ]
        .map(|(id, x, y)| {
            serde_json::json!({
                "id":id, "type": if id == 565 {"root"} else {"passive"},
                "x":x,"y":y,"name":"同名","ranks":1
            })
        });
        let plan = |value| {
            serde_json::json!({
                "name":"示例", "nodes":[], "totalPoints":0, "source":{"number":1,"warplan":value}
            })
        };
        serde_json::from_value(serde_json::json!({
            "bd":"25BM","title":"战争计划",
            "warplanCatalog":[{
                "key":UNDERCITY,"name":"幽暗之城","icon":4105356248u32,"rootIcon":2793364208u32,
                "maxPoints":7, "rulesVersion":2, "nodes":nodes,
                "edges":[[563,688],[692,562],[565,712],[688,690],[705,690],[562,565],
                    [560,692],[560,550],[712,551],[549,551],[565,563]]
            }],
            "variants":[
                plan(serde_json::json!({"Warplans_Undercity":{"549":1,"551":1,"560":1,"562":1,"563":1,"692":1,"712":1}})),
                plan(serde_json::json!({"Warplans_BossLair":{"562":1}})),
                plan(serde_json::json!({"Warplans_Undercity":{"688":1}}))
            ]
        })).unwrap()
    }

    #[test]
    fn undercity_uses_visible_nodes_and_the_current_branch_and_variant() {
        let image = screenshot();
        let build = sample();
        let frame = frame(&image);
        assert!(page(&frame));
        let view = read(&frame, &build, &build.variants[0]);
        assert_eq!(view.branch.as_deref(), Some(UNDERCITY));
        assert_eq!((view.level, view.available), (Some(0), Some(0)));
        assert!(view.located && view.has_targets);
        assert_eq!(view.marks.len(), 6, "{view:?}");
        for (id, x, y) in [
            (562, 1990, 810),
            (563, 2190, 810),
            (692, 1890, 922),
            (712, 2090, 922),
            (560, 1790, 1035),
            (551, 2090, 1147),
        ] {
            let m = view.marks.iter().find(|m| m.id == id).unwrap();
            assert!(m.x.abs_diff(x) <= 3 && m.y.abs_diff(y) <= 3, "{m:?}");
            assert_eq!((m.target, m.current, m.locked), (1, None, None));
        }
        let wrong = read(&frame, &build, &build.variants[1]);
        assert!(!wrong.has_targets && wrong.marks.is_empty());
        let switched = read(&frame, &build, &build.variants[2]);
        assert_eq!(switched.marks.len(), 1);
        assert_eq!(switched.marks[0].id, 688);
    }

    #[test]
    fn hidden_tree_wrong_tab_changed_numbers_and_missing_rims_never_reuse_marks() {
        let build = sample();
        let original = screenshot();
        let scan = |image: &RgbaImage| read(&frame(image), &build, &build.variants[0]);
        for (x, y, w, h) in [(2060, 110, 60, 70), (2030, 210, 130, 40)] {
            let mut changed = original.clone();
            imageops::replace(&mut changed, &RgbaImage::new(w, h), x, y);
            assert!(page(&frame(&changed)));
            assert_eq!(scan(&changed), WarplanView::default());
        }
        let mut multiple = original.clone();
        let tab = imageops::crop_imm(&original, 2060, 110, 60, 70).to_image();
        imageops::replace(&mut multiple, &tab, 2124, 110);
        assert_eq!(scan(&multiple), WarplanView::default());

        let mut ambiguous = original.clone();
        let diamond = imageops::crop_imm(&original, 2030, 638, 120, 120).to_image();
        imageops::replace(&mut ambiguous, &diamond, 2030, 440);
        assert!(!scan(&ambiguous).located);
        let mut changed = original.clone();
        for (x, y) in [(2431, 264), (1783, 286)] {
            imageops::replace(
                &mut changed,
                &RgbaImage::from_pixel(10, 3, image::Rgba([70, 70, 140, 255])),
                x - 5,
                y - 1,
            );
        }
        let view = scan(&changed);
        assert!(view.located);
        assert_eq!((view.level, view.available), (None, None));

        imageops::replace(&mut changed, &RgbaImage::new(100, 100), 1940, 760);
        let view = scan(&changed);
        assert_eq!(view.marks.len(), 5);
        assert!(view.marks.iter().all(|m| m.id != 562));
        imageops::replace(&mut changed, &RgbaImage::new(900, 480), 1640, 750);
        assert!(scan(&changed).marks.is_empty());
        assert_eq!(scan(&original).marks.len(), 6);
    }

    #[test]
    fn reanchor_after_scroll_and_render_only_the_current_viewport() {
        let build = sample();
        let image = screenshot();
        let scan = |image: &RgbaImage| read(&frame(image), &build, &build.variants[0]);
        for h in [1080, 720] {
            let scaled = imageops::resize(&image, h * 16 / 9, h, imageops::FilterType::Triangle);
            let marks = scan(&scaled).marks;
            assert_eq!(marks.len(), 6, "{h} {:?}", scan(&scaled));
            let m = marks.iter().find(|m| m.id == 562).unwrap();
            assert!(m.x.abs_diff(1990 * h as i32 / 1440) <= 3 && m.y.abs_diff(810 * h as i32 / 1440) <= 3);
        }
        // Translate just the scrollable tree. There is no evidence yet for
        // the final node, even though its projected position is now on screen.
        let mut changed = image.clone();
        let tree = imageops::crop_imm(&image, 1640, 580, 860, 612).to_image();
        imageops::replace(&mut changed, &RgbaImage::new(900, 860), 1640, 340);
        imageops::replace(&mut changed, &tree, 1671, 340);
        let view = scan(&changed);
        assert_eq!(view.marks.len(), 6, "{view:?}");
        assert!(view.marks.iter().all(|m| m.id != 549));
        let moved = view.marks.iter().find(|m| m.id == 562).unwrap();
        assert!(moved.x.abs_diff(2021) <= 3 && moved.y.abs_diff(570) <= 3);
        // A synthetic newly exposed disc is now positively visible.
        let disc = imageops::crop_imm(&image, 2045, 877, 90, 90).to_image();
        imageops::replace(&mut changed, &disc, 2076, 1088);
        let new = scan(&changed).marks;
        assert_eq!(new.len(), 7);
        assert!(new.iter().any(|m| m.id == 549 && m.y.abs_diff(1133) <= 3));
        let back = scan(&image);
        assert!(back.marks.iter().all(|m| m.id != 549));
    }

    #[test]
    fn reject_inventory_combat_and_other_activities_before_searching_the_tree() {
        let build = sample();
        for file in [
            "25cq-helm.png",
            "25cq-pants.png",
            "blacksmith-compare.jpg",
            "blacksmith-salvage.png",
            "controller-inventory.jpg",
            "controller-stash.jpg",
            "lunging-unlearned.png",
            "ring-compare-tabs.png",
            "skill-pair-full.webp",
            "skill-pair-panel.webp",
            "skill-pair-single-full.webp",
            "skill-pair-single.webp",
            "spirit-brazier.png",
            "warehouse-stash.png",
            "warehouse-town.png",
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../test/fixtures")
                .join(file);
            let mut image = image::open(path).unwrap().into_rgba8();
            for p in image.pixels_mut() {
                p.0.swap(0, 2);
            }
            let f = frame(&image);
            assert!(!page(&f), "{file}");
            assert_eq!(
                read(&f, &build, &build.variants[0]),
                WarplanView::default(),
                "{file}"
            );
        }
    }

    #[test]
    #[ignore = "requires the 55 desktop sessions in D4_IMPORT_EXPORT"]
    fn every_exported_variant_only_marks_its_visible_undercity_targets() {
        let dir = std::env::var_os("D4_IMPORT_EXPORT").unwrap();
        let image = screenshot();
        let f = frame(&image);
        let mut totals = (0, 0, 0, 0);
        // Independent annotation of the captured viewport. The lower 549 is
        // offscreen; other activities reuse these IDs with different meanings.
        let visible = [550, 560, 562, 563, 688, 690, 692, 705, 712, 551];
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let session: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            let selected = session["variant"].as_u64().unwrap() as usize;
            let build: BuildData = serde_json::from_value(session["build"].clone()).unwrap();
            let view = read(&f, &build, &build.variants[selected]);
            let raw = session["build"]["variants"][selected]["source"]["warplan"][UNDERCITY].as_object();
            assert_eq!(view.branch.as_deref(), Some(UNDERCITY));
            assert_eq!(view.has_targets, raw.is_some(), "{path:?}");
            let mut expected = Vec::new();
            if let Some(targets) = raw {
                for id in visible {
                    if let Some(rank) = targets.get(&id.to_string()) {
                        expected.push((id, rank.as_u64().unwrap() as u32));
                    }
                }
                totals.1 += 1;
                totals.2 += targets.len();
            }
            let mut actual: Vec<_> = view.marks.iter().map(|m| (m.id, m.target)).collect();
            actual.sort_unstable();
            expected.sort_unstable();
            assert_eq!(actual, expected, "{path:?}");
            totals.0 += 1;
            totals.3 += actual.len();
        }
        assert_eq!(totals, (55, 36, 219, 213));
    }

    #[test]
    fn simulated_focus_dimming_does_not_move_marks_or_assign_player_ranks() {
        let build = sample();
        let mut image = screenshot();
        let read_current = |image: &RgbaImage| read(&frame(image), &build, &build.variants[0]);
        let before = read_current(&image);
        for (x, _, pixel) in image.enumerate_pixels_mut() {
            for v in &mut pixel.0[..3] {
                *v = if x < 940 { *v / 2 } else { v.saturating_mul(2) };
            }
        }
        assert_eq!(read_current(&image).marks, before.marks);
    }

    fn mouse_screen(path: impl AsRef<std::path::Path>) -> RgbaImage {
        let mut img = image::open(path).unwrap().into_rgba8();
        for p in img.pixels_mut() {
            p.0.swap(0, 2);
        }
        img
    }

    #[test]
    #[ignore = "requires D4_WARPLAN_MOUSE and the 55 D4_IMPORT_EXPORT sessions"]
    fn nine_mouse_branches_match_all_desktop_sessions() {
        let dir = std::path::PathBuf::from(std::env::var_os("D4_WARPLAN_MOUSE").unwrap());
        verify_exports(&dir, "jpg");
    }

    #[test]
    #[ignore = "requires D4_WARPLAN_CONTROLLER tactics capture and D4_IMPORT_EXPORT"]
    fn controller_tactics_uses_only_visible_variant_targets_after_pan() {
        let dir = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let session: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("25BM-2.json")).unwrap()).unwrap();
        let build: BuildData = serde_json::from_value(session["build"].clone()).unwrap();
        let original = mouse_screen(std::env::var_os("D4_WARPLAN_CONTROLLER").unwrap());
        let scan = |image: &RgbaImage, variant: usize| read(&frame(image), &build, &build.variants[variant]);
        let empty = scan(&original, 4);
        assert_eq!(empty.branch.as_deref(), Some("Warplans_General"));
        assert!(empty.omitted && !empty.has_targets && empty.marks.is_empty());
        assert!(empty.summary(&build).contains("未提供"));
        assert_eq!(scan(&original, 1).marks.len(), 4);
        let mut covered = original.clone();
        imageops::replace(&mut covered, &RgbaImage::new(100, 100), 1880, 660);
        let masked = scan(&covered, 1);
        assert_eq!(masked.marks.len(), 3);
        assert!(masked.marks.iter().all(|m| m.id != 755));
        imageops::replace(&mut covered, &RgbaImage::new(820, 810), 1720, 320);
        assert!(scan(&covered, 1).marks.is_empty());
        let tree = imageops::crop_imm(&original, 1770, 320, 753, 800).to_image();
        for (dx, dy) in [(0, 0), (-34, 80), (24, -43)] {
            let mut image = original.clone();
            imageops::replace(&mut image, &RgbaImage::new(860, 880), 0, 260);
            imageops::replace(&mut image, &RgbaImage::new(860, 800), 1700, 320);
            imageops::replace(&mut image, &tree, 1770 + dx, 320 + dy);
            let view = scan(&image, 1);
            eprintln!("pan {dx} {dy}: {view:?}");
            for (id, x, y, rank) in [
                (562, 2064, 419, 3),
                (755, 1931, 710, 3),
                (758, 2361, 918, 3),
                (771, 1960, 553, 1),
            ] {
                let mark = selected(&view, id);
                assert_eq!(mark.target, rank);
                assert!(mark.x.abs_diff(x + dx as i32) <= 4 && mark.y.abs_diff(y + dy as i32) <= 4);
            }
            assert_eq!(view.marks.len(), 4);
        }
    }

    #[test]
    #[ignore = "requires D4_WARPLAN_MOUSE/wgc and D4_IMPORT_EXPORT"]
    fn nine_translated_trees_keep_their_catalog_ids() {
        let dir = std::path::PathBuf::from(std::env::var_os("D4_WARPLAN_MOUSE").unwrap()).join("wgc");
        let exported = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let session: serde_json::Value =
            serde_json::from_slice(&std::fs::read(exported.join("25BM-2.json")).unwrap()).unwrap();
        let build: BuildData = serde_json::from_value(session["build"].clone()).unwrap();
        let mut failures = Vec::new();
        // Simulate focus on the right tab, leaving real captions and rims intact.
        let header = RgbaImage::from_pixel(90, 36, image::Rgba([24, 24, 140, 255]));
        for (i, file) in [
            "tactics",
            "whispers",
            "nightmare",
            "helltide",
            "undercity",
            "boss",
            "hordes",
            "pit",
            "season",
        ]
        .iter()
        .enumerate()
        {
            let original = mouse_screen(dir.join(format!("{file}.png")));
            let branch = build.warplan_branch(TABS[i].0).unwrap();
            let scaled = imageops::resize(&original, 2402, 1351, imageops::FilterType::Triangle);
            let panel = Panel::new(&frame(&scaled)).unwrap();
            assert_eq!(Mouse(&panel).branch(), Some(branch.key.as_str()), "{file}");
            let source = Panel::new(&frame(&original)).unwrap();
            let mouse = Mouse(&source);
            let tree = imageops::crop_imm(&original, 1650, 360, 875, 835).to_image();
            for (dx, dy) in [(16, -10), (-17, 13)] {
                let mut shifted = original.clone();
                imageops::replace(&mut shifted, &header, 1330, 14);
                imageops::replace(&mut shifted, &tree, 1650 + dx, 360 + dy);
                let panel = Panel::new(&frame(&shifted)).unwrap();
                let hits = Mouse(&panel).panned_nodes(branch).unwrap_or_default();
                let variant = build
                    .variants
                    .iter()
                    .find(|v| v.warplan_targets(branch).is_some())
                    .unwrap();
                let start = std::time::Instant::now();
                let view = read(&frame(&shifted), &build, variant);
                let elapsed = start.elapsed();
                let targets = variant.warplan_targets(branch).unwrap();
                for &(id, x, y) in &hits {
                    if let Some(rank) = targets.get(&id) {
                        let mark = selected(&view, id);
                        assert_eq!((mark.x, mark.y, mark.target), (x, y, *rank));
                    }
                }
                assert!(!view.marks.is_empty());
                assert!(view.marks.iter().all(|m| m.current.is_none()));
                assert_eq!(view.branch.as_deref(), Some(branch.key.as_str()));
                assert!(view.has_targets && view.located, "{file} {dx} {view:?}");
                eprintln!("{file} {dx} {} hits {:?}", hits.len(), elapsed);
                for n in &branch.nodes {
                    if !matches!(n.kind.as_str(), "passive" | "choice") {
                        continue;
                    }
                    let Some(r) = mouse.rim(n) else { continue };
                    let (x, y) = mouse.pos(r.x, r.y);
                    let (x, y) = (x + dx as i32, y + dy as i32);
                    if !(1708..=2521).contains(&x) || !(377..=1156).contains(&y) {
                        continue;
                    }
                    if !hits
                        .iter()
                        .any(|&(id, u, v)| id == n.id && u.abs_diff(x) <= 4 && v.abs_diff(y) <= 4)
                    {
                        failures.push((file, dx, n.id, x, y));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{failures:?}");
    }

    fn verify_exports(dir: &std::path::Path, ext: &str) {
        let captures: Vec<_> = [
            "tactics",
            "whispers",
            "nightmare",
            "helltide",
            "undercity",
            "boss",
            "hordes",
            "pit",
            "season",
        ]
        .map(|file| mouse_screen(dir.join(format!("{file}.{ext}"))))
        .into();
        let mut totals = (0, 0, 0, 0);
        for entry in std::fs::read_dir(std::env::var_os("D4_IMPORT_EXPORT").unwrap()).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let session: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            let build: BuildData = serde_json::from_value(session["build"].clone()).unwrap();
            let idx = session["variant"].as_u64().unwrap() as usize;
            let raw = &session["build"]["variants"][idx]["source"]["warplan"];
            for (slot, image) in captures.iter().enumerate() {
                let f = frame(image);
                let view = read(&f, &build, &build.variants[idx]);
                let key = TABS[slot].0;
                assert_eq!(view.branch.as_deref(), Some(key), "{path:?}");
                assert_eq!(view.level, Some([3, 1, 1, 3, 2, 0, 1, 0, 10][slot]));
                assert_eq!(view.available, Some(0));
                let Some(nodes) = raw.get(key).and_then(|v| v.as_object()) else {
                    assert!(!view.has_targets && view.marks.is_empty());
                    continue;
                };
                assert_eq!(view.marks.len(), nodes.len(), "{path:?} {key} {nodes:?} {view:?}");
                for mark in view.marks {
                    assert_eq!(nodes[&mark.id.to_string()], mark.target);
                    totals.2 += 1;
                    totals.3 += mark.target;
                }
                totals.1 += 1;
            }
            totals.0 += 1;
        }
        assert_eq!(totals, (55, 295, 2107, 3829));
    }

    fn shot(file: &str) -> RgbaImage {
        mouse_screen(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../test/fixtures/warplan")
                .join(format!("{file}.png")),
        )
    }

    fn selected(view: &WarplanView, id: u32) -> &WarplanMark {
        view.marks
            .iter()
            .find(|m| m.id == id)
            .unwrap_or_else(|| panic!("missing {id}: {view:?}"))
    }

    fn mouse_sample(
        key: &str,
        nodes: &[(u32, &str, f32, f32, u32)],
        edges: &[[u32; 2]],
        picks: serde_json::Value,
    ) -> BuildData {
        let nodes: Vec<_> = nodes
            .iter()
            .map(|(id, kind, x, y, ranks)| {
                serde_json::json!({
                    "id":id,"type":kind,"x":x,"y":y,"name":"节点","ranks":ranks
                })
            })
            .collect();
        let mut build = sample();
        build.warplan_catalog.push(
            serde_json::from_value(serde_json::json!({
                "key":key,"name":"分支","icon":1,"rootIcon":2,"maxPoints":10,
                "rulesVersion":2,"nodes":nodes,"edges":edges
            }))
            .unwrap(),
        );
        build.variants[0]
            .source
            .as_mut()
            .unwrap()
            .fields
            .get_mut("warplan")
            .unwrap()[key] = picks;
        build
    }

    fn tactics_sample() -> BuildData {
        // 25BM/2 and the supporting neighbors of its four General targets.
        mouse_sample(
            "Warplans_General",
            &[
                (565, "root", 11.4, 43.24, 0),
                (764, "joint", 12.53, 975.35, 0),
                (766, "joint", 14.01, -640.85, 0),
                (562, "passive", -1778.02, -640.85, 3),
                (751, "passive", 2665.53, -1219.34, 3),
                (755, "passive", -2910.13, 681.20, 3),
                (758, "passive", 768.91, 1623.62, 3),
                (771, "passive", -2666.46, -29.387, 1),
            ],
            &[
                [565, 764],
                [565, 766],
                [562, 766],
                [771, 562],
                [766, 751],
                [755, 764],
                [764, 758],
            ],
            serde_json::json!({"562":3,"755":3,"758":3,"771":1}),
        )
    }

    #[test]
    fn controller_tab_does_not_depend_on_the_left_route() {
        let build = tactics_sample();
        let mut img = shot("tactics");
        let header = imageops::resize(
            &imageops::crop_imm(&screenshot(), 0, 0, 2560, 65).to_image(),
            2048,
            52,
            imageops::FilterType::Triangle,
        );
        imageops::replace(&mut img, &header, 0, 0);
        imageops::replace(&mut img, &RgbaImage::new(690, 820), 0, 210);
        let tree = imageops::crop_imm(&img, 1320, 288, 710, 670).to_image();
        imageops::replace(&mut img, &tree, 1338, 300);
        let v = read(&frame(&img), &build, &build.variants[0]);
        assert_eq!(v.branch.as_deref(), Some("Warplans_General"));
        assert_eq!(v.marks.len(), 4, "{v:?}");
        let m = selected(&v, 562);
        assert!(m.x.abs_diff(1512) <= 3 && m.y.abs_diff(450) <= 3);
        assert_eq!(m.current, None);
        imageops::replace(&mut img, &RgbaImage::new(710, 700), 1320, 285);
        assert!(read(&frame(&img), &build, &build.variants[0]).marks.is_empty());
    }

    #[test]
    fn tactics_badges_and_refund_evidence_follow_the_visible_node() {
        let build = tactics_sample();
        let scan = |image: &RgbaImage| read(&frame(image), &build, &build.variants[0]);
        for file in ["tactics", "tactics-755", "tactics-771"] {
            let img = shot(file);
            let v = scan(&img);
            assert!(v.located && v.marks.len() == 4, "{file} {v:?}");
            assert_eq!((v.level, v.available), (Some(3), Some(0)));
            let partial = selected(&v, 562);
            assert_eq!((partial.current, partial.target), (Some(1), 3));
            assert!(partial.x.abs_diff(1494) <= 3 && partial.y.abs_diff(438) <= 3);
            assert_eq!(selected(&v, 771).current, Some(1));
            assert_eq!(selected(&v, 755).current, (file == "tactics-755").then_some(0));
            assert_eq!(selected(&v, 758).current, None);
        }
        let mut img = shot("tactics");
        // The slash and denominator still match when only the top half of 1 is hidden.
        imageops::replace(&mut img, &RgbaImage::new(12, 8), 1498, 467);
        assert_eq!(selected(&scan(&img), 562).current, None);
        imageops::replace(&mut img, &RgbaImage::new(34, 18), 1498, 467);
        assert_eq!(selected(&scan(&img), 562).current, None);
        imageops::replace(&mut img, &RgbaImage::new(64, 64), 1414, 470);
        assert_eq!(selected(&scan(&img), 771).current, None);
        let wrong = shot("undercity");
        imageops::replace(
            &mut img,
            &imageops::crop_imm(&wrong, 1620, 164, 156, 34).to_image(),
            1620,
            164,
        );
        assert!(scan(&img).marks.is_empty());
    }

    #[test]
    fn mouse_undercity_hides_covered_targets_and_revokes_tooltip_only_evidence() {
        let build = sample();
        for name in ["undercity", "undercity-tip", "undercity"] {
            let view = read(&frame(&shot(name)), &build, &build.variants[0]);
            let hover = name.ends_with("-tip");
            assert_eq!(view.branch.as_deref(), Some(UNDERCITY));
            assert_eq!((view.level, view.available), (Some(2), Some(0)));
            assert_eq!(view.marks.len(), if hover { 5 } else { 7 }, "{view:?}");
            assert_eq!(selected(&view, 549).current, hover.then_some(0));
            assert_eq!(selected(&view, 549).locked, None);
            assert_eq!(selected(&view, 563).current, Some(1));
            assert!(view.marks.iter().all(|m| !hover || !matches!(m.id, 560 | 692)));
        }
    }

    #[test]
    fn a_choice_lock_needs_the_hover_and_the_explicit_cannot_learn_text() {
        let build = mouse_sample(
            "Warplans_Whispers",
            &[
                (565, "root", 0., -1200., 0),
                (549, "choice", -650., -480., 1),
                (712, "choice", 650., -480., 1),
                (562, "passive", 1600., -920., 1),
                (563, "passive", -1600., -920., 1),
            ],
            &[[549, 565], [565, 712], [565, 562], [563, 565]],
            serde_json::json!({"712":1}),
        );
        let mut img = shot("whispers-choice");
        let scan = |image: &RgbaImage| read(&frame(image), &build, &build.variants[0]);
        let view = scan(&img);
        assert_eq!(view.branch.as_deref(), Some("Warplans_Whispers"));
        assert_eq!(selected(&view, 712).locked, Some(true));
        assert_eq!(selected(&view, 712).current, None);
        imageops::replace(&mut img, &RgbaImage::new(94, 26), 1548, 794);
        assert_eq!(selected(&scan(&img), 712).locked, None);
    }

    #[test]
    #[ignore = "requires WGC captures in D4_WARPLAN_MOUSE/wgc and D4_IMPORT_EXPORT"]
    fn native_frames_confirm_all_nine_branches_ranks_tooltips_and_locks() {
        let dir = std::path::PathBuf::from(std::env::var_os("D4_WARPLAN_MOUSE").unwrap()).join("wgc");
        verify_exports(&dir, "png");
        let exported = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let session: serde_json::Value =
            serde_json::from_slice(&std::fs::read(exported.join("25BM-2.json")).unwrap()).unwrap();
        let build: BuildData = serde_json::from_value(session["build"].clone()).unwrap();
        let scan = |file: &str, index: usize| {
            read(
                &frame(&mouse_screen(dir.join(format!("{file}.png")))),
                &build,
                &build.variants[index],
            )
        };
        assert_eq!(selected(&scan("tactics", 1), 562).current, Some(1));
        assert_eq!(selected(&scan("tactics-755b", 1), 755).current, Some(0));
        assert_eq!(selected(&scan("tactics-771b", 1), 771).current, Some(1));
        assert_eq!(selected(&scan("whispers-choice", 1), 712).locked, Some(true));
        let under = scan("undercity-tip", 4);
        assert_eq!(under.marks.len(), 5);
        assert_eq!(selected(&under, 549).current, Some(0));
    }

    #[test]
    #[ignore = "requires seasonal mouse and WGC captures and an exported catalog"]
    fn visible_ranks_need_a_legible_numerator_and_cannot_read_a_two_digit_suffix() {
        let dir = std::path::PathBuf::from(std::env::var_os("D4_WARPLAN_MOUSE").unwrap());
        let exported = std::path::PathBuf::from(std::env::var_os("D4_IMPORT_EXPORT").unwrap());
        let session: serde_json::Value =
            serde_json::from_slice(&std::fs::read(exported.join("25BM-2.json")).unwrap()).unwrap();
        let build: BuildData = serde_json::from_value(session["build"].clone()).unwrap();
        // Probe all catalog nodes, even those not requested by the selected author.
        let scan = |image: &RgbaImage| {
            let panel = Panel::new(&frame(image)).unwrap();
            let mouse = Mouse(&panel);
            let branch = build.warplan_branch(mouse.branch().unwrap()).unwrap();
            let targets = branch
                .nodes
                .iter()
                .filter_map(|n| n.ranks.map(|r| (n.id, r)))
                .collect();
            let mut view = WarplanView::default();
            mouse.locate(branch, &targets, &mut view);
            view
        };
        for file in ["season.jpg", "wgc/season.png"] {
            let view = scan(&mouse_screen(dir.join(file)));
            assert_eq!(view.marks.len(), 28);
            for id in [770, 818, 826, 827, 834, 837] {
                assert_eq!(selected(&view, id).current, Some(1), "{file} {id}");
            }
            for id in [815, 816, 817, 835] {
                assert_eq!(selected(&view, id).current, None, "{file} {id}");
            }
        }
        for file in ["tactics.jpg", "wgc/tactics.png"] {
            let view = scan(&mouse_screen(dir.join(file)));
            assert_eq!(selected(&view, 751).current, Some(1));
        }
        let mut native = mouse_screen(dir.join("wgc/season.png"));
        // Keep the lit upper-right rim, but remove the link down to its neighbor.
        let mut broken = native.clone();
        imageops::replace(&mut broken, &RgbaImage::new(20, 18), 2458, 464);
        assert_eq!(selected(&scan(&broken), 826).current, None);
        // Keep the entire denominator and the lower stem of the numerator.
        let mut obscured = native.clone();
        imageops::replace(&mut obscured, &RgbaImage::new(13, 16), 2320, 573);
        assert_eq!(selected(&scan(&obscured), 818).current, None);
        // A second '1' to the left must not be silently ignored.
        let one = imageops::crop_imm(&native, 2320, 573, 13, 24).to_image();
        imageops::replace(&mut native, &one, 2307, 573);
        assert_eq!(selected(&scan(&native), 818).current, None);
    }
}
