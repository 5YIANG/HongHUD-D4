//! Simplified Chinese, keyboard and mouse, 2560×1440. The planner and game
//! place the same choices at different positions. Only use game anchors.
use super::{agrees, pixel, Frame, Mark, Plan, RAHEIR};
use crate::build_data::mercenary::Node;

// The parent checks the mercenary tab and the dimensions first. Check
// Raheir, Skills and Available points, separately from the node evidence.
pub(super) fn page(f: &Frame<'_>) -> bool {
    agrees(
        f,
        (2038, 159),
        (4, 4),
        |p| p[1] <= 100,
        &[
            0x020212535202a226,
            0x10581cfc9890f890,
            0x810123414122c340,
            0x0001050503010700,
        ],
        5,
    ) && agrees(
        f,
        (2012, 250),
        (3, 3),
        |p| p[1] > 140,
        &[0x00f322537e22fa26, 0x00fe1a5a6a387a14],
        4,
    ) && agrees(
        f,
        (1821, 328),
        (3, 3),
        |p| p[1] > 120,
        &[
            0x704256525240fe00,
            0x2428f828f828f800,
            0x51113131d1c1c100,
            0xc7a0f252e2f0e200,
            0x0e04050f0a0f0300,
        ],
        6,
    )
}

struct Anchor {
    node: u32,
    skill: u32,
    x: usize,
    y: usize,
    icon: u64,
    square: bool,
}

// In-game pixel centers and local contrast patterns of the eleven paid
// nodes requested by the three Raheir builds in the public sample. The
// permanent Valiance trait has no action and no target ring.
const fn anchor(node: u32, skill: u32, x: usize, y: usize, icon: u64) -> Anchor {
    Anchor {
        node,
        skill,
        x,
        y,
        icon,
        square: matches!(node, 1 | 2 | 7 | 8 | 9),
    }
}
const ANCHORS: [Anchor; 11] = [
    anchor(1, 1401573, 1939, 595, 0x4098a5e0f5bd0860),
    anchor(2, 1404603, 2251, 595, 0x7c6118380831428b),
    anchor(3, 1456571, 1861, 706, 0x00807a1cad760181),
    anchor(4, 1458593, 2018, 706, 0x002076761c3c2c89),
    anchor(5, 1458350, 2173, 705, 0x02242e4eac5ee801),
    anchor(7, 1294159, 1861, 891, 0x1c2c6c6ceb2d4430),
    anchor(8, 1450903, 2018, 924, 0x79675f61733a223e),
    anchor(9, 1389926, 2173, 924, 0x005a7f8166c76542),
    anchor(11, 1458607, 1782, 1000, 0x00b02c643c1e4c80),
    anchor(14, 1458750, 2018, 1117, 0x0090721c2e7e1481),
    anchor(15, 1459276, 2173, 1117, 0x000066523c243d02),
];

pub(super) fn supported(n: &Node) -> bool {
    !n.no_interact
        && n.skill.owner == RAHEIR.0
        && n.total_rank == 1
        && ANCHORS
            .iter()
            .any(|a| a.node == n.id && a.skill == n.skill.id)
}

impl Anchor {
    // An obscured tile or a cross in the middle of an alternative cannot
    // stand in for the icon. Never infer selection from the icon alone.
    fn visible(&self, f: &Frame<'_>) -> bool {
        let values: [u8; 64] = std::array::from_fn(|i| {
            pixel(f, self.x - 20 + 6 * (i % 8), self.y - 20 + 6 * (i / 8))[1]
        });
        let mean = (values.iter().map(|&v| u32::from(v)).sum::<u32>() / 64) as u8;
        let mut mask = 0u64;
        for (i, g) in values.into_iter().enumerate() {
            mask |= u64::from(g > mean) << i;
        }
        (mask ^ self.icon).count_ones() <= 6
    }

    // Inspect four different rim sectors. A red progression line or an
    // exclusion cross can touch one sector without proving investment.
    fn selected(&self, f: &Frame<'_>) -> bool {
        let (x, y) = (self.x, self.y);
        let radius = if self.square { 40 } else { 32 };
        let mut sectors = [0u8; 4];
        for r in radius - 1..=radius + 1 {
            for d in [0, 2, 4] {
                for (hits, (a, b)) in sectors.iter_mut().zip([
                    (x - r, y + d),
                    (x + r, y - d),
                    (x + d, y - r),
                    (x - d, y + r),
                ]) {
                    let [red, green, blue] = pixel(f, a, b);
                    *hits += u8::from(red >= 60 && red / 2 > green.max(blue));
                }
            }
        }
        sectors.into_iter().all(|n| n >= 4)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reading {
    visible: u16,
    selected: u16,
    total: u8,
}

pub(super) fn read(plan: &Plan, f: &Frame<'_>) -> Option<Reading> {
    if plan.primary != RAHEIR.0 || plan.selected.is_empty() || plan.selected.len() > 4 {
        return None;
    }
    let mut result = Reading {
        visible: 0,
        selected: 0,
        total: plan.selected.len() as u8,
    };
    for a in &ANCHORS {
        if plan.selected.contains(&a.node) && a.visible(f) {
            result.visible |= 1 << a.node;
            if a.selected(f) {
                result.selected |= 1 << a.node
            }
        }
    }
    (result.visible != 0).then_some(result)
}

impl Reading {
    pub(super) fn marks(self) -> [Option<Mark>; 6] {
        let mut marks = [None; 6];
        for (target, a) in marks
            .iter_mut()
            .zip(ANCHORS.iter().filter(|a| self.visible & (1 << a.node) != 0))
        {
            *target = Some(Mark::Ring {
                x: a.x as i32,
                y: a.y as i32,
                radius: if a.square { 52 } else { 40 },
                matched: self.selected & (1 << a.node) != 0,
            });
        }
        marks
    }
    pub(super) fn summary(self) -> String {
        let n = self.selected.count_ones();
        let mut s = format!("拉赫尔 · 攻略技能确认已选 {n}/{}", self.total);
        if self.visible != self.selected {
            s.push_str(" · 金圈为攻略目标")
        }
        let hidden = u32::from(self.total) - self.visible.count_ones();
        if hidden > 0 {
            s.push_str(&format!(" · {hidden} 处待核"))
        }
        s
    }
}
