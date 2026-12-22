//! zhCN 2560×1440 talisman wheel. The public list describes intended
//! items, never a projection from source indices onto screen sockets.
use crate::{build_data::BuildData, paragon::Frame};

pub(crate) struct Plan {
    pub(crate) seal: Option<String>,
    // Keep the catalog quality next to the name. A shared icon or title
    // cannot establish that a different quality is the requested charm.
    pub(crate) charms: Vec<(String, Option<String>)>,
    groups: String,
    pub(crate) partial: bool,
}

impl Plan {
    pub(crate) fn new(build: &BuildData, variant: usize) -> Option<Self> {
        let source = build.variants.get(variant)?.source.as_ref()?;
        let items = source.fields.get("charms")?.as_array()?;
        if items.len() > 7 {
            return None;
        }
        let mut plan = Self {
            seal: None,
            charms: vec![],
            groups: String::new(),
            partial: false,
        };
        let mut groups = Vec::<(&str, &str, usize)>::new();
        for (index, raw) in items.iter().enumerate() {
            if raw.is_null() || raw.as_object().is_some_and(|m| m.is_empty()) {
                continue;
            }
            let Some(item) = build.charm_target(variant, index) else {
                plan.partial = true;
                continue;
            };
            let name = item.definition["name"].as_str()?.trim();
            plan.partial |= item.unresolved != 0;
            if index == 0 {
                plan.seal = Some(name.to_owned());
                continue;
            }
            let quality = item.definition["quality"].as_str();
            plan.partial |= quality.is_none();
            plan.charms.push((name.to_owned(), quality.map(str::to_owned)));
            // Group by the catalog key, including duplicate requests for
            // one set. Keep distinct shared-icon uniques under their names.
            let (key, label) = if let Some(set) = item.item_set {
                (item.definition["set"].as_str()?, set["name"].as_str()?)
            } else {
                (item.definition["key"].as_str()?, name)
            };
            if let Some(group) = groups.iter_mut().find(|(k, _, _)| *k == key) {
                group.2 += 1;
            } else {
                groups.push((key, label, 1));
            }
        }
        if plan.seal.is_none() && plan.charms.is_empty() {
            return None;
        }
        plan.groups = groups
            .into_iter()
            .map(|(_, title, count)| {
                if count == 1 {
                    title.to_owned()
                } else {
                    format!("{title} ×{count}")
                }
            })
            .collect::<Vec<_>>()
            .join("、");
        Some(plan)
    }

    pub(crate) fn read(&self, frame: &Frame<'_>) -> Option<View> {
        if !page(frame, tab(frame)) {
            return None;
        }
        let mut locks = 0;
        for (i, &(x, y, top, bottom)) in LOCKS.iter().enumerate() {
            if mask(frame, (x - 15, y - 22), (2, 3), gold, &top, 5)
                && mask(frame, (x - 15, y + 2), (2, 3), gold, &bottom, 5)
            {
                locks |= 1 << i;
            }
        }
        Some(View { locks })
    }

    pub(crate) fn summary(&self, view: View) -> String {
        let mut text = String::new();
        if let Some(name) = &self.seal {
            text.push_str(&format!("攻略封印 {name}"));
        }
        if !self.charms.is_empty() {
            if !text.is_empty() {
                text.push_str("  |  ");
            }
            text.push_str(&format!(
                "攻略神符 {} 枚 · {}",
                self.charms.len(),
                self.groups
            ));
        }
        if self.partial {
            text.push_str(" · 部分目标待核");
        }
        text.push_str("  |  ");
        text.push_str(view.status());
        text
    }

    pub(crate) fn card_summary(
        &self,
        view: View,
        readings: [Option<&str>; 2],
        states: [crate::affix::CardStatus; 2],
        issue: Option<crate::affix::AffixIssue>,
    ) -> String {
        use crate::affix::{AffixIssue, CardStatus};
        if issue == Some(AffixIssue::OcrUnavailable) {
            return format!("识别模型不可用  |  {}", self.summary(view));
        }
        if states == [CardStatus::Absent; 2] && readings == [None; 2] {
            return self.summary(view);
        }
        let mut parts = Vec::new();
        for (i, (reading, state)) in readings.into_iter().zip(states).enumerate() {
            if let Some(text) = reading {
                parts.push(text);
            } else if state != CardStatus::Absent {
                parts.push(match (i, state) {
                    (0, CardStatus::Reading) => "读取护身符中",
                    (_, CardStatus::Reading) => "读取对照卡中",
                    (0, _) => "护身符卡面待核",
                    _ => "对照卡待核",
                });
            }
        }
        // A readable equipped card does not prove the entire wheel.
        // Keep the lock count separate from both the set and unlock counts.
        parts.push(match view.locks.count_ones() {
            2 => "可见 2 处锁定",
            1 => "可见 1 处锁定",
            _ => "锁定待核",
        });
        parts.join("  |  ")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct View {
    // Local evidence bits only. Never use as planner slot indices.
    pub(crate) locks: u8,
}

impl View {
    pub(crate) fn status(self) -> &'static str {
        match self.locks.count_ones() {
            2 => "可见 2 处锁定 · 已装待核",
            1 => "可见 1 处锁定 · 已装待核",
            _ => "锁定与已装待核",
        }
    }

    pub(crate) fn lock_centers(self) -> impl Iterator<Item = (i32, i32)> {
        LOCKS
            .iter()
            .enumerate()
            .filter_map(move |(i, &(x, y, ..))| {
                (self.locks & (1 << i) != 0).then_some((x as i32, y as i32))
            })
    }
}

// Only the two observed fixtures have a complete padlock at these
// positions. Test both the shackle and body. A hidden lock is unknown.
const LOCKS: [(usize, usize, [u64; 2], [u64; 2]); 2] = [
    (
        2266,
        415,
        [0xfefe0a0e0c0c38f0, 0x3f0f18083200100f],
        [0x00f40ea6deee7706, 0x002e0021366e2e00],
    ),
    (
        2088,
        712,
        [0xfefecf0c0c0c38f0, 0x3f7f1f083800180f],
        [0x00fc06bedeee7706, 0x001f003b362e1600],
    ),
];

fn pixel(frame: &Frame<'_>, x: usize, y: usize) -> [u8; 3] {
    let i = (y * frame.width + x) * 4;
    [frame.pixels[i + 2], frame.pixels[i + 1], frame.pixels[i]]
}

fn pale([r, g, b]: [u8; 3]) -> bool {
    r >= 143 && g >= 133 && b >= 113
}

fn gold([r, g, b]: [u8; 3]) -> bool {
    r >= 95 && g >= 70 && g < r && u16::from(b) * 13 <= u16::from(g) * 10
}

// Fixed 8×8 bit masks in left-to-right blocks. No template search.
fn mask(
    frame: &Frame<'_>,
    (x, y): (usize, usize),
    (dx, dy): (usize, usize),
    ink: impl Fn([u8; 3]) -> bool,
    expected: &[u64],
    tolerance: u32,
) -> bool {
    let mut diff = 0;
    for (block, bits) in expected.iter().enumerate() {
        let mut sample = 0;
        for i in 0..64 {
            let p = pixel(frame, x + dx * (block * 8 + i % 8), y + dy * (i / 8));
            sample |= u64::from(ink(p)) << i;
        }
        diff += (sample ^ bits).count_ones();
        if diff > tolerance {
            return false;
        }
    }
    true
}

fn native(frame: &Frame<'_>) -> bool {
    frame.width == 2560 && frame.height == 1440 && frame.pixels.len() == 2560 * 1440 * 4
}

pub(crate) fn tab(frame: &Frame<'_>) -> bool {
    native(frame)
        && [(2303, 902), (2303, 943), (2268, 902)]
            .into_iter()
            .all(|(x, y)| {
                let [r, g, b] = pixel(frame, x, y);
                r >= 90 && r.saturating_sub(g.max(b)) >= 64
            })
        && mask(
            frame,
            (2265, 908),
            (2, 5),
            pale,
            &[0x300c3ee0eaf5e8c0, 0x061c1e050b270d01],
            4,
        )
}

fn bronze([r, g, b]: [u8; 3]) -> bool {
    r >= 62 && g >= 42 && g < r && 100 * u16::from(b) <= 74 * u16::from(g)
}

pub(crate) fn page(frame: &Frame<'_>, selected: bool) -> bool {
    if !native(frame) {
        return false;
    }
    let title = mask(
        frame,
        (1686, 26),
        (3, 3),
        pale,
        &[0x9292969697de7c0c, 0xf80808282c48f810],
        4,
    );
    let fin = || mask(
        frame,
        (2350, 381),
        (4, 8),
        bronze,
        &[0x080cfff7720c0100, 0x207c3f0300400000],
        4,
    );
    if !title {
        // A full-height equipped card covers both 角色 and the crown.
        // Require the selected tab and two separate bronze ornaments,
        // independent of the items, glow and locks on the wheel.
        return selected && fin() && mask(
            frame,
            (2278, 838),
            (5, 6),
            bronze,
            &[0xc5ee010000000000, 0x030f1e3040000000],
            4,
        );
    }
    // With 角色 visible a bag comparison can cover either tab or crown.
    let crown = mask(
        frame,
        (2010, 193),
        (5, 5),
        gold,
        &[0xfefcf8f0c0000000, 0x00070ffffdf71208, 0x8000200e07050801],
        5,
    );
    if selected == crown {
        return selected;
    }
    fin()
}

#[cfg(test)]
mod tests;
