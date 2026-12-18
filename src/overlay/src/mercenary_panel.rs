//! zhCN mercenary panels, native 2560×1440. Goals belong to the selected
//! snapshot. Active members must be read again on every fresh frame.
use crate::build_data::{mercenary::Member, BuildData};
use crate::paragon::Frame;
mod reinforce;
mod tree;

const RAHEIR: (&str, &str) = ("Mercenary_ShieldBearer", "拉赫尔");
const VARYANA: (&str, &str) = ("Mercenary_BerserkerCrone", "瓦尔亚纳");
const ALDKIN: (&str, &str) = ("Mercenary_CursedChild", "奥德金");

fn identity(member: &Member) -> Option<(&'static str, &'static str)> {
    [RAHEIR, ALDKIN, ("Mercenary_BountyHunter", "苏波"), VARYANA]
        .into_iter()
        .find(|&(key, name)| member.key == key && member.name == name)
}

pub(crate) struct Plan {
    pub(crate) primary: &'static str,
    pub(crate) selected: Vec<u32>,
    targets: [Option<&'static str>; 2],
    reinforcement: Option<reinforce::Target>,
}

impl Plan {
    pub(crate) fn new(build: &BuildData, index: usize) -> Option<Self> {
        let plan = build.mercenary_plan(index)?;
        let (primary, name) = identity(plan.primary?)?;
        let reinforcement = plan.support.as_ref().and_then(reinforce::Target::new);
        let support = plan.support.and_then(|p| identity(p.member));
        let selected = plan
            .selected
            .iter()
            .filter(|p| !p.node.no_interact)
            .map(|p| tree::supported(p.node).then_some(p.node.id))
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default();
        Some(Self {
            primary,
            selected,
            targets: [Some(name), support.map(|p| p.1)],
            reinforcement,
        })
    }

    pub(crate) fn read(&self, f: &Frame<'_>) -> Option<View> {
        if !tab(f) {
            return None;
        }
        if !home(f) {
            return if tree::page(f) {
                tree::read(self, f).map(View::Tree)
            } else if reinforce::page(f) {
                self.reinforcement
                    .as_ref()?
                    .read(f)
                    .map(View::Reinforcement)
            } else {
                None
            };
        }
        let rows = std::array::from_fn(|i| {
            let target = self.targets[i]?;
            let active = active(f, i)?;
            Some(Reading { target, active })
        });
        rows.iter().any(Option::is_some).then_some(View::Home(rows))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reading {
    target: &'static str,
    active: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum View {
    Home([Option<Reading>; 2]),
    Tree(tree::Reading),
    Reinforcement(reinforce::Reading),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Line {
        x: i32,
        y: i32,
        w: i32,
        matched: bool,
    },
    Ring {
        x: i32,
        y: i32,
        radius: i32,
        matched: bool,
    },
}

impl View {
    pub(crate) fn marks(self) -> [Option<Mark>; 6] {
        let rows = match self {
            Self::Home(rows) => rows,
            Self::Tree(tree) => return tree.marks(),
            Self::Reinforcement(view) => return view.marks(),
        };
        let mut marks = [None; 6];
        for (i, row) in rows.into_iter().enumerate() {
            let Some(row) = row else { continue };
            // A mismatch points to the role caption, never the wrong name.
            let matched = row.active == row.target;
            let (x, y, w) = match (i, matched) {
                (0, true) => (2006, 414, 67),
                (1, true) if row.active == VARYANA.1 => (2001, 906, 91),
                (1, true) => (2001, 906, 67),
                (0, false) => (1925, 376, 158),
                _ => (1919, 868, 44),
            };
            marks[i] = Some(Mark::Line { x, y, w, matched });
        }
        marks
    }

    pub(crate) fn summary(self) -> String {
        let rows = match self {
            Self::Home(rows) => rows,
            Self::Tree(tree) => return tree.summary(),
            Self::Reinforcement(view) => return view.summary(),
        };
        let mut parts = Vec::new();
        for (role, row) in ["主佣兵", "援兵"].into_iter().zip(rows) {
            let Some(Reading { target, active }) = row else {
                continue;
            };
            parts.push(if target == active {
                format!("{role} {active}已激活 · 符合攻略")
            } else {
                format!("{role} {active}已激活 · 攻略选{target}")
            });
        }
        parts.join("  |  ")
    }
}

fn pixel(f: &Frame<'_>, x: usize, y: usize) -> [u8; 3] {
    let i = (y * f.width + x) * 4;
    [f.pixels[i + 2], f.pixels[i + 1], f.pixels[i]]
}
fn pale([r, g, b]: [u8; 3]) -> bool {
    r >= 143 && g >= 133 && b >= 113
}

// Horizontal sequence of 8×8 binary blocks, sampled on the same pixel grid
// as eternal-mercenary.png. Keep the name, role and active text independent.
fn agrees(
    f: &Frame<'_>,
    (x, y): (usize, usize),
    (dx, dy): (usize, usize),
    ink: impl Fn([u8; 3]) -> bool,
    reference: &[u64],
    tolerance: u32,
) -> bool {
    let mut diff = 0;
    for (block, &expected) in reference.iter().enumerate() {
        let mut sample = 0;
        for i in 0..64 {
            let p = pixel(f, x + dx * (block * 8 + i % 8), y + dy * (i / 8));
            sample |= u64::from(ink(p)) << i;
        }
        diff += (sample ^ expected).count_ones();
        if diff > tolerance {
            return false;
        }
    }
    true
}

pub(crate) fn tab(f: &Frame<'_>) -> bool {
    f.width == 2560
        && f.height == 1440
        && f.pixels.len() == 2560 * 1440 * 4
        && [(2425, 17), (2465, 17), (2426, 59), (2464, 59)]
            .into_iter()
            .all(|(x, y)| {
                let [r, g, b] = pixel(f, x, y);
                r >= 110 && r.saturating_sub(g.max(b)) >= 80
            })
        && agrees(
            f,
            (1680, 27),
            (3, 3),
            pale,
            &[
                0xf4f8b8b8a8a80848,
                0x777370f2f2f2f2e2,
                0xcf8fefcfcfcfcf0f,
                0x180d3f040418000e,
            ],
            4,
        )
}

fn rail(f: &Frame<'_>, row: usize) -> bool {
    let y = 446 + row * 492;
    [1925, 2006, 2133, 2220]
        .into_iter()
        .all(|x| pixel(f, x, y)[1] >= 93 && pixel(f, x, y + 2)[1] < 16)
}

fn home(f: &Frame<'_>) -> bool {
    [1975, 2192].into_iter().all(|x| pixel(f, x, 127)[1] >= 130)
        && (rail(f, 0) || rail(f, 1))
        && agrees(
            f,
            (2034, 123),
            (3, 4),
            |p| p.into_iter().all(|v| v < 85),
            &[
                0x10b4b4b828880840,
                0x0005050707000400,
                0x01a5a5adadfdad87,
                0x00c0804040404000,
                0x001000240410000c,
            ],
            4,
        )
}

pub(crate) fn page(f: &Frame<'_>) -> bool {
    tab(f) && (home(f) || tree::page(f) || reinforce::page(f))
}

// Keep the observed (role, portrait, name) combinations together.
// A different face or status can never be filled in from the author's plan.
fn active(f: &Frame<'_>, row: usize) -> Option<&'static str> {
    const ACTIVE: [u64; 3] = [0x0094e42048949804, 0x004a44048b288e02, 0x007e427e08ff0840];
    const RECRUITED: [u64; 7] = [
        0x00f884047c407c00,
        0x007654f65cacf400,
        0x003c6c2a3c64fe00,
        0x006a4a6a5a5a1400,
        0x007c3636163e7e00,
        0x0032363e37363e00,
        0x00320a2a0a020e00,
    ];
    const SUPPORT: [u64; 2] = [0x00ee7456ac7e7400, 0x0044086424443400];
    // A row-specific list keeps a support portrait out of the recruited slot.
    type Candidate = (&'static str, &'static [u64], [u64; 4]);
    const PRIMARY: &[Candidate] = &[(
        RAHEIR.1,
        &[0x00f8105240002000, 0x0014070f06207e20, 0x0008492a08087e00],
        [
            0xe121226081040014,
            0x0100830303410100,
            0x01c0e0c02040c0c0,
            0x4187070720000702,
        ],
    )];
    const HELPERS: &[Candidate] = &[
        (
            ALDKIN.1,
            &[0x0024fe424a424200, 0x000e4e7f7a601010, 0x007f2a08087f1408],
            [
                0xfe7effffc7c3d7ff,
                0x181d3f0d0301033b,
                0x0100c0f0f8fc7cfe,
                0x408001030308181f,
            ],
        ),
        (
            VARYANA.1,
            &[
                0x009e800004040400,
                0x0000400220407e00,
                0x007f143614141400,
                0x0005040714163d10,
            ],
            [
                0xfffef6260cfce8e0,
                0x3f3f3e03027f5fbf,
                0x11c6e7f25bfefc72,
                0x408307838107010f,
            ],
        ),
    ];
    let (role, candidates): (&[u64], _) = if row == 0 {
        (&RECRUITED, PRIMARY)
    } else {
        (&SUPPORT, HELPERS)
    };
    let y = 492 * row;
    let x = 1922 - 5 * row;
    if !rail(f, row)
        || !agrees(f, (1921 - row * 4, 351 + y), (3, 3), pale, role, 4)
        || !agrees(f, (x, 388 + y), (2, 3), pale, &ACTIVE, 2)
    {
        return None;
    }
    candidates.iter().find_map(|&(member, name, face)| {
        let same = agrees(f, (x + 84, 388 + y), (3, 3), pale, name, 2)
            && (0..2).all(|i| {
                agrees(
                    f,
                    (1776 - row * 4, 348 + y + 40 * i),
                    (5, 5),
                    |p| p[1] >= 90,
                    &face[i * 2..i * 2 + 2],
                    6,
                )
            });
        same.then_some(member)
    })
}

#[cfg(test)]
mod tests;
