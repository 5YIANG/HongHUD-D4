//! Varyana's reinforcement slots, zhCN 2560×1440. The upper and lower
//! slots show the current choices. The six icons below are alternatives.
use super::{agrees, identity, pale, pixel, Frame, Mark, VARYANA};
use crate::build_data::mercenary::Support;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Skill {
    Shockwave,
    Bloodthirst,
}

pub(super) struct Target {
    skill: Skill,
    any_cast: bool,
}

impl Target {
    pub(super) fn new(support: &Support<'_>) -> Option<Self> {
        if identity(support.member)? != VARYANA {
            return None;
        }
        let node = support.skill;
        let s = &node.skill;
        // An active and a passive share the name 嗜血. Both the node and the
        // active skill must still describe the audited catalog entry.
        if !s.active || node.no_interact || s.owner != VARYANA.0 {
            return None;
        }
        let skill = match (node.id, s.id, s.icon, s.key.as_str(), s.name.as_str()) {
            (2, 1475286, 1549471669, "Mercenary_BerserkerCrone_Shockwave", "震荡波") => {
                Skill::Shockwave
            }
            (7, 1439338, 2702495960, "Mercenary_BerserkerCrone_Bloodthirst", "嗜血") => {
                Skill::Bloodthirst
            }
            _ => return None,
        };
        let any_cast = support.opportunity.is_some_and(|o| {
            o.key == "Opportunity_Cast_When_Available"
                && o.icon == 3062347201
                && o.desc == "在玩家于战斗中施放任何技能时施放。"
        });
        Some(Self { skill, any_cast })
    }

    pub(super) fn read(&self, f: &Frame<'_>) -> Option<Reading> {
        let shockwave = rim(f, 572, 53, 52)
            && icon(
                f,
                2065,
                541,
                4,
                [
                    0xb0009060584c8000,
                    0x0f01052600181000,
                    0x0080808080009090,
                    0x0101010101000309,
                ],
            );
        let any_cast = self.any_cast
            && rim(f, 743, 64, 65)
            && icon(
                f,
                2073,
                721,
                3,
                [
                    0xd19088bc4040e000,
                    0x0112123e02030700,
                    0x000040000000f050,
                    0x0001020408000700,
                ],
            );
        if !shockwave && !any_cast {
            return None;
        }
        let skill = shockwave.then_some(self.skill);
        let candidate = skill == Some(Skill::Bloodthirst)
            && agrees(
                f,
                (2028, 895),
                (3, 3),
                |p| p[1] > 120,
                &[
                    0x003d26121a222610,
                    0x000908082f181001,
                    0x0000800000008000,
                    0x0080001919110b00,
                    0x0092888c91009009,
                    0x001d041c00160c04,
                ],
                5,
            )
            && icon(
                f,
                2347,
                978,
                4,
                [
                    0xf88878f8e0b8e070,
                    0x1f19061f070d0706,
                    0x00600010b08068d0,
                    0x000604080c01140b,
                ],
            );
        Some(Reading {
            skill,
            candidate,
            any_cast,
        })
    }
}

fn red([r, g, b]: [u8; 3]) -> bool {
    r > 60 && r / 2 > g.max(b)
}

// The caller checks the main tab and frame dimensions. Require the
// specific name, selected 援兵 tab and opening of the reinforcement text.
pub(super) fn page(f: &Frame<'_>) -> bool {
    [(1998, 238), (2072, 238), (1998, 276), (2072, 276)]
        .into_iter()
        .all(|(x, y)| red(pixel(f, x, y)))
        && agrees(
            f,
            (2019, 159),
            (4, 4),
            |p| p[1] <= 100,
            &[
                0x621a222a24040400,
                0x2040080000681010,
                0xf04161606040c100,
                0x4fc14341c5458180,
                0x1212121f16131008,
            ],
            5,
        )
        && agrees(
            f,
            (2012, 249),
            (3, 3),
            pale,
            &[0x4a727a5316025a42, 0x4164007434441c20],
            3,
        )
        && agrees(
            f,
            (1745, 324),
            (3, 3),
            |p| p[1] > 120,
            &[
                0xf268901610f88080,
                0x0440fe4040000000,
                0x814005004044c400,
                0x311121010011a340,
                0x02010000f0111000,
                0x8474a4a0f3a0a000,
            ],
            5,
        )
}

fn rim(f: &Frame<'_>, y: usize, dx: usize, dy: usize) -> bool {
    [
        (2096 - dx, y),
        (2096 + dx, y),
        (2096, y - dy),
        (2096, y + dy),
    ]
    .into_iter()
    .all(|(x, y)| red(pixel(f, x, y)))
}

fn icon(f: &Frame<'_>, x: usize, y: usize, step: usize, mask: [u64; 4]) -> bool {
    (0..2).all(|i| {
        agrees(
            f,
            (x, y + 8 * step * i),
            (step, step),
            |p| p[1] > 120,
            &mask[2 * i..2 * i + 2],
            3,
        )
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reading {
    // Some only when the slotted shockwave itself is visible in this frame.
    skill: Option<Skill>,
    candidate: bool,
    any_cast: bool,
}

impl Reading {
    pub(super) fn marks(self) -> [Option<Mark>; 6] {
        let mut marks = [None; 6];
        if self.skill == Some(Skill::Shockwave) {
            marks[0] = Some(Mark::Ring {
                x: 2096,
                y: 572,
                radius: 69,
                matched: true,
            });
        } else if self.candidate {
            marks[0] = Some(Mark::Ring {
                x: 2376,
                y: 1009,
                radius: 57,
                matched: false,
            });
        }
        if self.any_cast {
            marks[1] = Some(Mark::Ring {
                x: 2096,
                y: 743,
                radius: 83,
                matched: true,
            });
        }
        marks
    }

    pub(super) fn summary(self) -> String {
        let mut parts = Vec::new();
        match self.skill {
            Some(Skill::Shockwave) => parts.push("当前震荡波 · 技能相符"),
            Some(Skill::Bloodthirst) => parts.push("当前震荡波，攻略选嗜血"),
            None => {}
        }
        if self.any_cast {
            parts.push("战斗中施放任意技能 · 时机相符");
        }
        format!("瓦尔亚纳 · {}", parts.join("  |  "))
    }
}
