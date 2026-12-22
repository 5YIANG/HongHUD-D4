//! Display decisions are derived from the two current readings. No timers or
//! notification queues: repeated samples produce the same immutable state.
use crate::affix::{AffixIssue, CardStatus};
use crate::desktop_session::OverlayState;
use crate::matcher::RectI;
use crate::scene::Scene;

pub(crate) fn status_visible(scene: Scene, enabled: bool) -> bool {
    enabled && !scene.ends_character()
}

#[test]
fn status_survives_empty_pages_without_enabling_marks() {
    for scene in [Scene::Idle, Scene::Unknown, Scene::Equipment, Scene::Mercenary] {
        assert!(status_visible(scene, true));
        assert!(!status_visible(scene, false));
        assert!(!Feedback::default().visible_in(scene, true, false));
    }
    for scene in [Scene::Disconnected, Scene::CharacterSelection] {
        assert!(!status_visible(scene, true));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) struct Feedback {
    pub cards: [CardStatus; 2],
    pub bounds: [Option<RectI>; 2],
    pub hover_x: Option<i32>,
    pub body_edges: Option<crate::affix_card::BodyEdges>,
    pub issue: Option<AffixIssue>,
    pub temper: Option<crate::temper::View>,
    pub mercenary: Option<crate::mercenary_panel::View>,
    pub talisman: Option<crate::talisman::View>,
    pub assignment: Option<crate::skill_progress::assignment::View>,
    pub shards: Option<crate::expertise::soul_shards::View>,
    pub arsenal: Option<crate::arsenal::View>,
}

impl Feedback {
    pub fn visible_in(self, scene: Scene, enabled: bool, wrong_class: bool) -> bool {
        enabled
            && (self.shards.is_none() || (scene == Scene::SoulShards && !wrong_class))
            && (self.mercenary.is_none() || (scene == Scene::Mercenary && !wrong_class))
            && (self.talisman.is_none() || (scene == Scene::Talisman && !wrong_class))
            && (self.assignment.is_none() || (scene == Scene::Assignment && !wrong_class))
            && (self.arsenal.is_none() || (scene == Scene::Assignment && !wrong_class && self.assignment.is_none()))
            && match scene {
                Scene::Assignment => wrong_class || self.assignment.is_some() || self.arsenal.is_some(),
                Scene::Talisman => wrong_class || self.talisman.is_some(),
                Scene::SoulShards => wrong_class || self.shards.is_some(),
                Scene::Mercenary => wrong_class || self.mercenary.is_some(),
                Scene::Temper => wrong_class || self.temper.is_some(),
                Scene::Equipment => wrong_class || (self.temper.is_none() && !self.empty()),
                Scene::SkillTree(_) | Scene::Paragon(_) | Scene::Warplan | Scene::Expertise => true,
                Scene::Idle | Scene::Unknown | Scene::CharacterSelection | Scene::Disconnected => false,
            }
    }

    pub fn empty(self) -> bool {
        self.cards == [CardStatus::Absent; 2] && self.issue.is_none()
            && self.temper.is_none() && self.mercenary.is_none() && self.talisman.is_none()
            && self.assignment.is_none() && self.arsenal.is_none() && self.shards.is_none()
    }

    pub fn state(self) -> OverlayState {
        use CardStatus::*;
        // The focus card is primary. An equipped match cannot turn a zero
        // result on the focus card into a successful match in the desktop.
        let current = if self.cards[0] == Absent {
            self.cards[1]
        } else {
            self.cards[0]
        };
        match current {
            Absent if self.issue.is_some() => OverlayState::EquipmentUnknown,
            Absent => OverlayState::WaitingEquipment,
            Reading => OverlayState::ReadingEquipment,
            NoMatch => OverlayState::NoAffixMatch,
            NoTarget => OverlayState::NoAffixTarget,
            Unknown
            | Matched {
                uncertain: true, ..
            } => OverlayState::EquipmentUnknown,
            Matched { .. } => OverlayState::Affixes,
            MarkedOnly => OverlayState::OtherMarks,
        }
    }

    #[cfg(test)]
    pub fn summary(self) -> String {
        self.summary_with_power([None; 2])
    }

    pub fn summary_with_power(self, power: [Option<(u32, u32)>; 2]) -> String {
        use CardStatus::*;
        if let Some(view) = self.talisman { return view.status().to_owned(); }
        if let Some(view) = self.mercenary { return view.summary(); }
        if let Some(view) = self.temper { return view.summary(); }
        if self.cards == [Absent; 2] {
            return self
                .issue
                .map_or_else(String::new, |issue| issue.message().into());
        }
        let mut parts = Vec::with_capacity(2);
        for ((role, card), reading) in ["焦点", "已装"].into_iter().zip(self.cards).zip(power) {
            let detail = match card {
                Absent => continue,
                Reading => "读取中".into(),
                Unknown => "无法判断".into(),
                NoTarget => "无攻略词条".into(),
                NoMatch => "已读无命中".into(),
                MarkedOnly => "另有标记".into(),
                Matched {
                    hits,
                    total,
                    uncertain,
                } => {
                    let status = if uncertain {
                        "待确认"
                    } else if hits == total {
                        "词条名已齐"
                    } else {
                        "部分命中"
                    };
                    format!("{status} {hits}/{total}")
                }
            };
            parts.push(match reading {
                Some((actual, target)) => format!("{role} {detail}  强度 {actual} 目标 {target}"),
                None => format!("{role} {detail}"),
            });
        }
        parts.join("  ·  ")
    }

    // Rail edges can wander a few pixels between captures even though the
    // verified text has not moved. Keep a safe layout until a card enters it.
    pub fn overlaps(self, panel: RectI) -> bool {
        self.bounds.into_iter().flatten().any(|r| {
            panel.x < r.x + r.w
                && panel.x + panel.w > r.x
                && panel.y < r.y + r.h
                && panel.y + panel.h > r.y
        })
    }

    // Native cards can be aligned above the usual 52px clearance. First
    // try lifting the one-line status, then use the compact comparison.
    pub fn status_bounds(self, pill: i32, detail: Option<RectI>, width: i32) -> RectI {
        let mut status = RectI { x: 14, y: 12, w: pill, h: 28 };
        let cards = [
            self.card_edges().map(|(left, right, top, _)| (left, right, top)),
            detail.map(|r| (r.x, r.x + r.w, r.y)),
        ];
        let top = cards.into_iter().flatten()
            .filter(|&(left, _, _)| left < pill + 20)
            .map(|(_, _, y)| y).min().unwrap_or(52);
        if top >= 44 { return status; }
        status.y = 4;
        if top >= 36 { return status; }
        let mut left = width;
        let mut right = 0;
        for (l, r, _) in cards.into_iter().flatten().filter(|c| c.2 < 52) {
            left = left.min(l);
            right = right.max(r);
        }
        let mut available = left - 20;
        if available < 46 && width - right >= 66 {
            status.x = right + 6;
            available = width - right - 20;
        }
        status.w = pill.min(available.max(46));
        if status.w < pill && status.w >= 120 { status.h = 44; }
        status
    }

    pub fn comparison_status(
        self, width: i32, power: [Option<(u32, u32)>; 2], key: &str, cycle: bool,
    ) -> String {
        let row = |index: usize, label: &str, hint: &str| {
            let state = match self.cards[index] {
                CardStatus::Reading => "读取中".into(),
                CardStatus::Unknown | CardStatus::Absent => "无法判断".into(),
                CardStatus::NoTarget => "无目标".into(),
                CardStatus::NoMatch => "无命中".into(),
                CardStatus::MarkedOnly => "另有标记".into(),
                CardStatus::Matched { uncertain: true, .. } => "待确认".into(),
                CardStatus::Matched { hits, total, .. } => format!("{hits}/{total}"),
            };
            let mut text = format!("{label} {state}{hint}");
            if let Some((actual, target)) = power[index] {
                let full = format!("{text}  强度 {actual} 目标 {target}");
                if single_line(&full, width - 18) == full {
                    text = full;
                }
            }
            text
        };
        let focus = row(0, "焦点", key);
        if self.cards[1] == CardStatus::Absent { return focus; }
        let worn = row(1, "已装", if cycle { " Alt 切换" } else { "" });
        if self.cards[0] == CardStatus::Absent { return worn; }
        format!("{focus}\n{worn}")
    }

    fn card_edges(self) -> Option<(i32, i32, i32, i32)> {
        // The equipped rail may be the only one still visible during a fade.
        let mut cards = self.bounds.into_iter().flatten();
        let first = cards.next()?;
        let (mut left, mut right, mut top, mut bottom) =
            (first.x, first.x + first.w, first.y, first.y + first.h);
        if let Some(other) = cards.next() {
            left = left.min(other.x);
            right = right.max(other.x + other.w);
            top = top.min(other.y);
            bottom = bottom.max(other.y + other.h);
        }
        if let Some(edges) = self.body_edges {
            left = left.min(edges.left);
            right = right.max(edges.right);
            top = top.min(edges.left_top.min(edges.right_top) - first.w / 8);
        }
        Some((left, right, top, bottom))
    }

    // The equipped card extends the row away from the source item. This
    // also works for controller focus, where the mouse may be unrelated.
    pub(crate) fn expansion_right(self) -> Option<bool> {
        let focus = self.bounds[0]?;
        if let Some(other) = self.bounds[1] {
            return Some(other.x > focus.x);
        }
        // The other rail can already be visible before its OCR track opens.
        if let Some(edges) = self.body_edges {
            let left = focus.x - edges.left > focus.w / 2;
            let right = edges.right - (focus.x + focus.w) > focus.w / 2;
            if left != right {
                // A speculative rail across the hovered equipment slot can
                // be the inventory divider. Keep its clearance, but expand
                // away from the slot. A tracked comparison wins above.
                if let Some(x) = self.hover_x {
                    if right && (focus.x + focus.w..edges.right).contains(&x) {
                        return Some(false);
                    }
                    if left && (edges.left..focus.x).contains(&x) {
                        return Some(true);
                    }
                }
                return Some(right);
            }
        }
        let x = self.hover_x?;
        if x < focus.x { Some(true) }
        else if x >= focus.x + focus.w { Some(false) }
        else { None }
    }

    // The HUD font is fixed at 13px. Narrow the panel before losing a
    // column beside the cards, then try the spaces above and below.
    pub fn detail_space(self, screen: (i32, i32)) -> Option<(i32, i32)> {
        self.bounds[0]?;
        let (width, height) = screen;
        let (left, right, top, bottom) = self.card_edges()?;
        let limit = height * 7 / 8;
        let max_width = (height / 4).clamp(276, 320).min(width - 24);
        let available = match (self.hover_x, self.expansion_right()) {
            (Some(_), Some(true)) => width - right,
            (Some(_), Some(false)) => left,
            _ => left.max(width - right),
        };
        let side = (available - 24).min(max_width);
        let (w, h) = if side >= 192 {
            (side, limit - 52)
        } else {
            (max_width, (top - 52 - 12).max(limit - bottom - 12))
        };
        (w >= 192 && h >= 60).then_some((w, h))
    }

    // Avoid both observed card rails, even while the second OCR is pending.
    // Keep the upper status strip and the bottom action bar clear.
    pub fn details(self, screen: (i32, i32), size: (i32, i32)) -> Option<RectI> {
        let (width, height) = screen;
        let (w, h) = size;
        let focus = self.bounds[0]?;
        let (left, right, top, bottom) = self.card_edges()?;
        let gap = 12;
        let last_y = height * 7 / 8 - h;
        if width < w + 2 * gap || last_y < 52 {
            return None;
        }
        // The smith's tabs are above the left work area. Prefer the
        // space below them; never move into the bottom action bar.
        let y = focus.y.clamp(52, last_y);
        let mut left_y = y.max((height * 19 / 100).min(last_y));
        let mut left_x = left - w - gap;
        // A long card can push us over the central hammer and action
        // buttons. Use the outer gutter when the measured text fits.
        if left_x < width * 27 / 100 && gap + w < width * 95 / 1000 && left_x >= gap {
            left_x = gap;
        }
        // The inventory leaves the party portraits visible in the left
        // margin. Fit below them or above them without covering smith tabs.
        let party_top = height * 38 / 100;
        let party_end = height * 49 / 100;
        if left_x < width * 12 / 100 && left_y < party_end && left_y + h > party_top {
            if party_end <= last_y {
                left_y = party_end;
            } else if party_top - h >= height * 19 / 100 {
                left_y = party_top - h;
            }
        }
        let x = focus.x.clamp(gap, width - w - gap);
        let direction = self.expansion_right();
        let mut sides = [(left_x, left_y), (right + gap, y)];
        if direction == Some(true) {
            sides.swap(0, 1);
        }
        // Never flip back onto the hovered slot. Let native layout retry
        // at a smaller width first, keeping the same expansion direction.
        let strict = self.hover_x.is_some() && direction.is_some();
        sides.into_iter()
            .take(if strict { 1 } else { 2 })
            .chain([(x, top - h - gap), (x, bottom + gap)])
            .find(|&(x, y)| x >= gap && x + w <= width - gap && y >= 52 && y <= last_y)
            .map(|(x, y)| RectI { x, y, w, h })
    }
}

// Bound text before DirectWrite lays it out. Planner labels may contain long
// descriptions or explicit line breaks, but each feedback row is one line.
pub(crate) fn single_line(text: &str, width: i32) -> String {
    let mut line = String::new();
    let mut room = width - 15;
    for c in text.chars() {
        let c = if c.is_control() { ' ' } else { c };
        room -= if c.is_ascii() { 10 } else { 14 };
        if room < 0 {
            line.push('…');
            break;
        }
        line.push(c);
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use CardStatus::*;

    #[test]
    fn the_smith_never_infers_an_action_from_a_zero_match() {
        let mut f = Feedback {
            cards: [NoMatch, Reading],
            ..Default::default()
        };
        assert_eq!(f.summary(), "焦点 已读无命中  ·  已装 读取中");
        f.cards[1] = Matched {
            hits: 2,
            total: 5,
            uncertain: false,
        };
        assert_eq!(f.summary(), "焦点 已读无命中  ·  已装 部分命中 2/5");
        assert_eq!(f.summary_with_power([Some((409, 900)), Some((714, 900))]),
            "焦点 已读无命中  强度 409 目标 900  ·  已装 部分命中 2/5  强度 714 目标 900");
        assert_eq!(f.state(), OverlayState::NoAffixMatch);
        for (card, text) in [
            (Reading, "读取中"),
            (Unknown, "无法判断"),
            (NoTarget, "无攻略词条"),
            (MarkedOnly, "另有标记"),
            (
                Matched {
                    hits: 2,
                    total: 2,
                    uncertain: true,
                },
                "待确认",
            ),
            (
                Matched {
                    hits: 2,
                    total: 2,
                    uncertain: false,
                },
                "词条名已齐",
            ),
        ] {
            f.cards = [card, Absent];
            let message = f.summary();
            assert!(message.contains(text));
            assert!(!message.contains("分解") && !message.contains("已装"));
        }
        f.cards = [Absent; 2];
        assert!(f.empty() && f.summary().is_empty());
    }

    #[test]
    fn hidden_or_combat_frames_never_show_a_retained_message() {
        let reading = Feedback {
            cards: [Reading, Absent],
            ..Default::default()
        };
        assert!(!Feedback::default().visible_in(Scene::Equipment, true, false));
        assert!(Feedback::default().visible_in(Scene::Equipment, true, true));
        assert!(!Feedback::default().visible_in(Scene::Equipment, false, true));
        assert!(reading.visible_in(Scene::Equipment, true, false));
        assert!(!reading.visible_in(Scene::Equipment, false, false));
        for scene in [Scene::Idle, Scene::Unknown, Scene::CharacterSelection, Scene::Disconnected] {
            assert!(!reading.visible_in(scene, true, false));
            assert!(!reading.visible_in(scene, true, true));
        }
    }

    #[test]
    fn stationary_text_keeps_its_panel_until_a_card_reaches_it() {
        let mut f = Feedback::default();
        f.bounds[0] = Some(RectI {
            x: 580,
            y: 130,
            w: 230,
            h: 330,
        });
        let panel = f.details((1024, 576), (256, 210)).unwrap();
        f.bounds[0] = Some(RectI {
            x: 570,
            y: 105,
            w: 242,
            h: 360,
        });
        assert!(!f.overlaps(panel));
        f.bounds[1] = Some(RectI {
            x: 338,
            y: 90,
            w: 226,
            h: 335,
        });
        assert!(f.overlaps(panel));
        assert!(!f.overlaps(f.details((1024, 576), (256, 210)).unwrap()));
    }

    #[test]
    fn smith_details_leave_tabs_and_action_buttons_visible() {
        for (left, top, height) in [(810, 120, 360), (877, 191, 385), (596, 18, 420)] {
            let f = Feedback {
                bounds: [Some(RectI { x: left + 540, y: top, w: 540, h: 1200 }),
                         Some(RectI { x: left, y: top, w: 530, h: 750 })],
                ..Default::default()
            };
            let p = f.details((2560, 1440), (223, height)).unwrap();
            assert!(!f.overlaps(p));
            assert!(p.y > 250 && (p.x + p.w < 243 || p.x > 690));
            assert!(p.x > 300 || p.y > 690 || p.y + p.h < 555);
            assert!(p.y + p.h <= 1260);
        }
    }

    #[test]
    fn comparison_summary_clears_both_card_strips_and_the_stash_tabs() {
        let card = |x, y, w| Some(RectI { x, y, w, h: 500 });
        // Archived 06 CPU crops. The pointer can remain on the opposite side.
        for (bounds, gutter) in [
            ([card(430, 0, 213), card(210, 0, 217)], 190),
            ([card(66, 15, 225), card(262, 19, 228)], 46),
        ] {
            let mut f = Feedback { bounds, cards: [Reading, NoMatch], ..Default::default() };
            let w = f.status_bounds(500, None, 1152).w;
            assert_eq!(w, gutter);
            assert!(!f.overlaps(RectI { x: 14, y: 4, w, h: 44 }));
            assert_eq!(f.comparison_status(w, [None; 2], "", false), "焦点 读取中\n已装 无命中");
            f.cards = [Unknown, NoTarget];
            assert_eq!(f.comparison_status(w, [None; 2], "", false), "焦点 无法判断\n已装 无目标");
            f.bounds[1] = None;
            f.cards = [Reading, Absent];
            let single = f.status_bounds(500, None, 1152);
            assert!(!f.overlaps(single));
            assert_eq!(f.comparison_status(single.w, [None; 2], "", false), "焦点 读取中");
        }
        for (x, y) in [(100, 90), (720, 0)] {
            let f = Feedback { bounds: [card(x, y, 260), card(x + 270, y, 260)], ..Default::default() };
            assert_eq!(f.status_bounds(500, None, 1440).w, 500);
        }
        let f = Feedback { bounds: [card(192, 0, 325), card(518, 0, 325)], ..Default::default() };
        assert_eq!(f.status_bounds(500, None, 1440).w, 172);
    }

    #[test]
    fn status_avoids_the_equipped_card_after_the_focus_disappears() {
        let worn = RectI { x: 192, y: 0, w: 325, h: 500 };
        let feedback = Feedback {
            bounds: [None, Some(worn)],
            cards: [Absent, Reading],
            ..Default::default()
        };
        let status = feedback.status_bounds(500, None, 1440);
        assert!(!feedback.overlaps(status), "{status:?}");
        assert_eq!(status.w, 172);
        assert_eq!(feedback.comparison_status(status.w, [None; 2], "", false), "已装 读取中");
        assert!(feedback.detail_space((1440, 810)).is_none());
        assert!(feedback.details((1440, 810), (240, 320)).is_none());
    }

    #[test]
    fn status_keeps_the_native_target_title_clear_on_either_side() {
        let f = Feedback::default();
        let left = RectI { x: 277, y: 30, w: 423, h: 568 };
        let compact = f.status_bounds(700, Some(left), 2048);
        assert_eq!((compact.x + compact.w, compact.h), (271, 44));
        let lifted = f.status_bounds(700, Some(RectI { y: 38, ..left }), 2560);
        assert_eq!((lifted.y + lifted.h, lifted.w), (32, 700));
        let edge = f.status_bounds(700, Some(RectI { x: 22, ..left }), 2048);
        assert!(edge.x >= 22 + left.w + 6);
        let right = RectI { x: 1445, ..left };
        assert_eq!(f.status_bounds(700, Some(right), 2048), f.status_bounds(700, None, 2048));
    }

    #[test]
    fn inventory_divider_across_the_hovered_slot_cannot_reverse_expansion() {
        let mut feedback = Feedback {
            bounds: [Some(RectI { x: 1395, y: 412, w: 532, h: 830 }), None],
            hover_x: Some(1987),
            body_edges: Some(crate::affix_card::BodyEdges {
                left: 1393, right: 2469, left_top: 526, right_top: 885,
            }),
            ..Default::default()
        };
        let panel = feedback.details((2560, 1440), (536, 869)).unwrap();
        assert!(panel.x + panel.w < 1393);
        feedback.bounds[1] = Some(RectI { x: 1935, y: 412, w: 532, h: 830 });
        assert_eq!(feedback.expansion_right(), Some(true));
    }

    #[test]
    fn detail_panel_avoids_either_card_or_collapses() {
        let rail = |x| {
            Some(RectI {
                x,
                y: 42,
                w: 212,
                h: 480,
            })
        };
        for (focus, comparison) in [(65, 280), (432, 217), (570, 356)] {
            let f = Feedback {
                bounds: [rail(focus), rail(comparison)],
                ..Default::default()
            };
            let p = f.details((1024, 576), (256, 210)).unwrap();
            assert!(p.x > 0 && p.x + p.w < 1024 && p.y >= 52 && p.y + p.h < 576);
            for card in f.bounds.into_iter().flatten() {
                assert!(p.x + p.w < card.x || p.x > card.x + card.w);
            }
            assert!(f.details((1024, 576), (256, 900)).is_none());
        }
        let f = Feedback {
            bounds: [rail(60), rail(285)],
            ..Default::default()
        };
        assert!(f.details((640, 480), (256, 210)).is_none());
        assert_eq!(single_line("攻略\n标题", 200), "攻略 标题");
        assert!(single_line(&"很长的词条".repeat(40), 170).ends_with('…'));
    }
}
