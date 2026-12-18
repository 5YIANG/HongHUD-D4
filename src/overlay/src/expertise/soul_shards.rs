//! zhCN, 2560×1440. The four main crystals are stable across the five hover
//! states. A white ring is only pointer focus. Fragment icons change by group.
use super::{amber, distance, mask, pixel, white, BuildData, CharacterClass, Frame, Mask};

const TAB: Mask = [
    0xc874b430fc808080,
    0xa4fc94e8a8a0a080,
    0x3033323bb292fa00,
    0x23434b4a47444f43,
];
const TITLE: Mask = [
    0x40641a4808202070,
    0x00a4d4c028f02040,
    0x00424051f1212100,
    0x0082828202000402,
];

pub(crate) fn tab(f: &Frame<'_>) -> bool {
    f.width == 2560
        && f.height == 1440
        && f.pixels.len() == 2560 * 1440 * 4
        && [2269, 2284, 2314].into_iter().all(|x| amber(pixel(f, x, 16)))
        && distance(mask(f, (1685, 26), (3, 3), white), TAB) <= 4
}

pub(crate) fn page(f: &Frame<'_>) -> bool {
    tab(f)
        && distance(
            mask(f, (2019, 123), (4, 4), |[r, g, b]| r.max(g).max(b) <= 88),
            TITLE,
        ) <= 4
}

struct Shard {
    key: &'static str,
    name: &'static str,
    x: usize,
    ink: fn([u8; 3]) -> bool,
    glyph: Mask,
}

// In client order. Each position is identified by a separate tooltip title,
// not table order or the accessory's A/B/C suffix. Sample the whole crystal,
// including the top part hidden by a fragment description.
#[rustfmt::skip]
const SHARDS: [Shard; 4] = [
    Shard { key:"Warlock_ClassMechanic_Legion", name:"军团碎片", x:1840,
        ink:|[r,g,b]| b > 58 && r.saturating_sub(b) > 12 && b.saturating_sub(g) > 20,
        glyph:[0x0000000080000000,0xe0d8c4fffcfc4000,0x073ffffffffffc62,0x000001070f030100] },
    Shard { key:"Warlock_ClassMechanic_Vanguard", name:"先锋碎片", x:2010,
        ink:|[r,g,b]| r >= 110 && r.saturating_sub(g) > 20 && g.saturating_sub(b) > 27,
        glyph:[0x00c0f0fe00000000,0xe0fffff0fffff078,0xffffffffffdd6200,0x000767671f6f0000] },
    Shard { key:"Warlock_ClassMechanic_Mastermind", name:"战术大师碎片", x:2180,
        ink:|[r,g,b]| b >= 95 && b.saturating_sub(r) > 16 && b.saturating_sub(g) > 35,
        glyph:[0xf0fcfbfce0000000,0x67ffffff7f273ce0,0x139fc3f90306180b,0x0001357ffc000000] },
    Shard { key:"Warlock_ClassMechanic_Ritualist", name:"仪祭者碎片", x:2350,
        ink:|[r,g,b]| r >= 95 && r.saturating_sub(g) > 68 && r.saturating_sub(b) > 50,
        glyph:[0x000000a0f8f0c040,0x80e8fffffff9ff12,0xffffffffffff1402,0x0307070707010000] },
];

impl Shard {
    fn visible(&self, f: &Frame<'_>) -> bool {
        distance(mask(f, (self.x - 46, 1055), (3, 16), self.ink), self.glyph) <= 6
    }
}

fn selected(f: &Frame<'_>) -> Option<usize> {
    // A single connected red path must run from a visible main crystal to
    // one lower socket. The endpoint identifies a socket, never its name.
    let red = |x, y| {
        let [r, g, b] = pixel(f, x, y);
        r.saturating_sub(g.max(b)) >= 95
    };
    let mut top = SHARDS
        .iter()
        .enumerate()
        .filter(|(_, s)| (1186..1194).all(|y| red(s.x, y)));
    let (i, shard) = top.next()?;
    let mut ends = [1958, 2095, 2232]
        .into_iter()
        .filter(|&x| (1201..1206).all(|y| red(x, y)));
    let end = ends.next()?;
    if top.next().is_some() || ends.next().is_some() || !shard.visible(f) {
        return None;
    }
    (shard.x.min(end)..=shard.x.max(end))
        .step_by(6)
        .all(|x| red(x, 1197))
        .then_some(i)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    target: usize,
    fragment: bool,
}

impl Plan {
    pub(crate) fn new(build: &BuildData, index: usize) -> Option<Self> {
        if build.class_name != "Warlock" {
            return None;
        }
        // The shared decoder checks version, variant number, unique class
        // keys and group/category consistency, regardless of source order.
        let plan = build.class_plan(index)?;
        let target = SHARDS
            .iter()
            .position(|s| plan.choices.iter().any(|c| c.key == s.key && c.name == s.name))?;
        let fragment = plan.choices.len() == 2;
        if fragment && !plan.choices.iter().any(|c| c.name.ends_with("残片")) {
            return None;
        }
        Some(Self { target, fragment })
    }

    pub(crate) fn read(self, f: &Frame<'_>, class: Option<CharacterClass>) -> Option<View> {
        if class != Some(CharacterClass::Warlock) || !page(f) || !SHARDS[self.target].visible(f) {
            return None;
        }
        Some(View {
            plan: self,
            selected: selected(f),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct View {
    plan: Plan,
    selected: Option<usize>,
}

impl View {
    pub(crate) fn matched(self) -> bool {
        self.selected == Some(self.plan.target)
    }

    // Between the bottom of a hovered main tooltip and the top of the gem.
    pub(crate) fn line(self) -> (i32, i32, i32) {
        (SHARDS[self.plan.target].x as i32 - 48, 1023, 96)
    }

    pub(crate) fn summary(self, build: &BuildData, index: usize) -> String {
        let target = build
            .class_hint(index, Some("Warlock"))
            .unwrap_or(SHARDS[self.plan.target].name);
        let current = match self.selected {
            Some(_) if self.matched() => "主碎片已选".to_owned(),
            Some(i) => format!("当前为{}", SHARDS[i].name),
            None => "当前主碎片待确认".to_owned(),
        };
        let next = match (self.plan.fragment, self.selected) {
            (false, _) => "",
            (true, Some(_)) if !self.matched() => " · 换组后再核对残片",
            _ => " · 残片待核对",
        };
        format!("攻略 · {target}  |  {current}{next}")
    }
}

#[cfg(test)]
mod tests;
