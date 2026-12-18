//! Centered skill assignment popup, verified Simplified Chinese mouse layout at
//! 1440p. The Kick tooltip covers most of the title but leaves the left column
//! and the separate six-slot action bar exposed. Never read the skill grid
//! as bindings or treat an item-granted rank as a learned skill.
use super::{observe_bar, supported, Bar, Binding, RimFrame, ViewKind};
use crate::build_data::{BuildData, BuildVariant};
use crate::paragon::Frame;

pub(crate) fn page(f: &Frame<'_>) -> bool {
    if (f.width, f.height, f.pixels.len()) != (2560, 1440, 2560 * 1440 * 4) {
        return false;
    }
    let bright = |x: usize, y: usize| {
        let p = &f.pixels[4 * (y * f.width + x)..];
        p[2] > 114 && p[1] > 104 && p[0] > 82
    };
    // Fast reject before sampling the two top category emblems and ultimate.
    if !bright(1065, 650) || bright(1065, 654) || !bright(1065, 758) {
        return false;
    }
    for (y, rows) in [
        (642, [0x0424400810c00000u64, 0x2000121008030000]),
        (738, [0xa4c4e81020408000, 0x0523170904020100]),
        (1154, [0x0000f0201000c8c0, 0x00000f0508041312]),
    ] {
        let mut errors = 0;
        for (block, expected) in rows.into_iter().enumerate() {
            let mut actual = 0u64;
            for i in 0..64 {
                if bright(1033 + 32 * block + (i % 8) * 4, y + (i / 8) * 4) {
                    actual |= 1 << i;
                }
            }
            errors += (actual ^ expected).count_ones();
        }
        if errors > 4 {
            return false;
        }
    }
    true
}

pub(crate) fn available(variant: &BuildVariant) -> bool {
    variant
        .skill_plan
        .as_ref()
        .is_some_and(|p| p.class == "Barbarian" && p.slots.iter().any(Option::is_some))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct View(Bar);

impl View {
    pub(crate) fn summary(self, variant: &BuildVariant) -> Option<String> {
        self.0.summary(variant.skill_plan.as_deref()?)
    }

    // Numbers run from left to right, including the mouse bindings. Position
    // each correction above its actual icon, outside its art and key cap.
    pub(crate) fn marks(self, variant: &BuildVariant) -> impl Iterator<Item = (i32, usize)> + '_ {
        variant.skill_plan.iter().flat_map(move |plan| {
            plan.slots
                .iter()
                .enumerate()
                .filter_map(move |(i, target)| {
                    let Binding::Equipped(pos) = self.0.binding(target.as_ref()?.icon) else {
                        return None;
                    };
                    (pos != i + 1).then(|| ([1070, 1154, 1238, 1322, 1406, 1490][pos - 1], i + 1))
                })
        })
    }
}

#[derive(Default)]
pub(crate) struct Reader {
    pixels: Vec<u8>,
    bar: Bar,
}

impl Reader {
    // A verified weapon card owns this frame even when the selected variant
    // has no weapon goal. Do not reuse an earlier bar reading underneath it.
    pub(crate) fn views(
        &mut self,
        f: &Frame<'_>,
        build: &BuildData,
        index: usize,
        class: Option<&str>,
    ) -> (Option<View>, Option<crate::arsenal::View>) {
        let bar = build.variants.get(index).and_then(|v| self.read(f, v, class));
        if bar.is_some() && !crate::arsenal::page(f) {
            (bar, None)
        } else {
            (None, crate::arsenal::read(f, build, index, class))
        }
    }

    pub(crate) fn read(
        &mut self,
        f: &Frame<'_>,
        variant: &BuildVariant,
        class: Option<&str>,
    ) -> Option<View> {
        if class != Some("Barbarian") || !available(variant) || !page(f) {
            return None;
        }
        // Includes every icon_at sample, with room for all nine offsets.
        // Reuse observations only on byte-for-byte identity, never the plan.
        let rows = || {
            (1306..1376).map(|y| {
                let i = 4 * (y * f.width + 1034);
                &f.pixels[i..i + 492 * 4]
            })
        };
        if !self.pixels.chunks_exact(492 * 4).eq(rows()) {
            self.pixels.clear();
            self.pixels.reserve(70 * 492 * 4);
            for row in rows() {
                self.pixels.extend_from_slice(row);
            }
            self.bar = observe_bar(
                &RimFrame {
                    pixels: f.pixels,
                    width: f.width,
                    height: f.height,
                },
                "Barbarian",
                ViewKind::Panel,
            );
        }
        let plan = variant.skill_plan.as_deref()?;
        plan.slots
            .iter()
            .flatten()
            .any(|goal| {
                supported(&plan.class, goal.icon) && self.bar.binding(goal.icon) != Binding::Unknown
            })
            .then_some(View(self.bar))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_data::{SkillGoal, SkillPlan};

    #[test]
    fn badges_follow_actual_icons_and_never_invent_a_missing_slot() {
        let mut variant: BuildVariant =
            serde_json::from_str(r#"{"name":"test","totalPoints":0,"nodes":[]}"#).unwrap();
        assert!(!available(&variant));
        let target = |icon| {
            Some(SkillGoal {
                icon,
                name: String::new(),
            })
        };
        variant.skill_plan = Some(Box::new(SkillPlan {
            class: "Barbarian".into(),
            requested: 3,
            slots: [target(7), target(9), None, None, None, target(5)],
            rewards: Default::default(),
        }));
        let marks = |bar| View(Bar(bar)).marks(&variant).collect::<Vec<_>>();
        assert_eq!(
            marks([Some(9), None, None, None, Some(7), Some(5)]),
            [(1406, 1), (1070, 2)]
        );
        assert!(marks([Some(7), Some(9), None, None, None, None]).is_empty());
        assert!(marks([None, None, Some(7), None, Some(7), None]).is_empty());
    }
}
