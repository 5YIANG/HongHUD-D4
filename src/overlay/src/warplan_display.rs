//! Feedback for the visible part of a war plan. A branch's level and its
//! spendable currency are never a substitute for observing a node's rank.
use crate::build_data::BuildData;
use crate::desktop_session::OverlayState;
use crate::warplan::{WarplanMark, WarplanView};

impl WarplanMark {
    pub fn met(&self) -> bool {
        self.current.is_some_and(|rank| rank >= self.target)
    }

    pub fn badge(&self) -> String {
        let target = self.target;
        if self.met() {
            return format!("✓{target}");
        }
        let prefix = if self.locked == Some(true) { "锁 " } else { "" };
        match self.current {
            None => format!("{prefix}?/{target}"),
            Some(rank) => format!("{prefix}{rank}/{target}"),
        }
    }
}

impl WarplanView {
    // A one-pixel wobble on a lit rim must not force a full layered-window
    // upload. Compare with the last accepted position, never accumulate drift.
    pub fn same_display(&self, other: &Self) -> bool {
        self.branch == other.branch
            && self.level == other.level
            && self.available == other.available
            && self.located == other.located
            && self.has_targets == other.has_targets
            && self.omitted == other.omitted
            && self.marks.len() == other.marks.len()
            && self.marks.iter().zip(&other.marks).all(|(a, b)| {
                a.id == b.id
                    && a.current == b.current
                    && a.target == b.target
                    && a.locked == b.locked
                    && a.radius == b.radius
                    && a.x.abs_diff(b.x) <= 2
                    && a.y.abs_diff(b.y) <= 2
            })
    }

    pub fn state(&self) -> OverlayState {
        if self.branch.is_some() && !self.has_targets {
            OverlayState::MissingWarplan
        } else if self.located && !self.marks.is_empty() {
            OverlayState::WarplanTargets
        } else {
            OverlayState::WaitingWarplan
        }
    }

    pub fn summary(&self, build: &BuildData) -> String {
        let Some(key) = self.branch.as_deref() else {
            return "战争计划 · 未确认当前分支".into();
        };
        let Some(branch) = build.warplan_branch(key) else {
            return "战争计划 · 缺少分支目录，请刷新配装".into();
        };
        let mut line = branch.name.clone();
        if let Some(level) = self.level {
            line.push_str(&format!(" · 等级 {level}"));
        }
        if let Some(points) = self.available {
            line.push_str(&format!(" · 可用 {points} 点"));
        }
        if self.omitted {
            line.push_str(" · 当前攻略变体未提供本分支加点");
        } else if !self.has_targets {
            line.push_str(" · 当前方案无可确认的分支目标");
        } else if !self.located {
            line.push_str(" · 请露出更多分支节点");
        } else if self.marks.is_empty() {
            line.push_str(" · 当前区域未找到目标");
        } else {
            line.push_str(&format!(" · 可见 {} 项 · 实点/目标", self.marks.len()));
            let mut remaining = 0u64;
            let mut unknown = 0usize;
            for mark in &self.marks {
                match mark.current {
                    Some(rank) => remaining += u64::from(mark.target.saturating_sub(rank)),
                    None => unknown += 1,
                }
            }
            match (remaining, unknown) {
                (0, 0) => line.push_str(" · 可见目标已齐"),
                (n, 0) => line.push_str(&format!(" · 可见目标还差 {n} 点")),
                (0, k) => line.push_str(&format!(" · ? 待确认 {k} 项")),
                (n, k) => line.push_str(&format!(" · 至少还差 {n} 点 · ? 待确认 {k} 项")),
            }
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(current: Option<u32>, locked: Option<bool>) -> WarplanMark {
        WarplanMark {
            id: 550,
            x: 110,
            y: 220,
            radius: 20,
            target: 3,
            current,
            locked,
        }
    }

    #[test]
    fn ignore_rim_noise_but_react_immediately_to_rank_lock_or_position() {
        let sample = || WarplanView {
            marks: vec![mark(Some(1), None)],
            ..Default::default()
        };
        let last = sample();
        let mut next = sample();
        next.marks[0].x += 2;
        assert!(last.same_display(&next));
        next.marks[0].x += 1;
        assert!(!last.same_display(&next));
        let mut next = sample();
        next.marks[0].locked = Some(true);
        assert!(!last.same_display(&next));
        next.marks[0].locked = None;
        next.marks[0].current = None;
        assert!(!last.same_display(&next));
    }

    #[test]
    fn rank_and_lock_evidence_are_independent() {
        assert_eq!(mark(None, None).badge(), "?/3");
        assert_eq!(mark(None, Some(true)).badge(), "锁 ?/3");
        assert_eq!(mark(Some(0), Some(true)).badge(), "锁 0/3");
        assert_eq!(mark(Some(0), None).badge(), "0/3");
        assert_eq!(mark(Some(1), Some(false)).badge(), "1/3");
        assert_eq!(mark(Some(3), None).badge(), "✓3");
        assert!(!mark(None, None).met());
    }

    #[test]
    fn only_difference_of_known_ranks_is_reported() {
        let mut build = BuildData::load(std::path::Path::new("../../data/build_25BM.json")).unwrap();
        build.warplan_catalog.push(
            serde_json::from_value(serde_json::json!({
                "key":"branch", "name":"分支", "icon":1, "rootIcon":2, "maxPoints":7, "rulesVersion":2,
                "nodes":[], "edges":[]
            }))
            .unwrap(),
        );
        let mut view = WarplanView {
            branch: Some("branch".into()),
            level: Some(0),
            available: Some(0),
            ..Default::default()
        };
        assert_eq!(view.state(), OverlayState::MissingWarplan);
        view.has_targets = true;
        assert_eq!(view.state(), OverlayState::WaitingWarplan);
        view.located = true;
        view.marks.push(mark(None, None));
        assert_eq!(view.state(), OverlayState::WarplanTargets);
        let text = view.summary(&build);
        assert!(text.contains("可用 0 点") && text.contains("? 待确认"));
        assert!(!text.contains("还差") && !text.contains("锁") && !text.contains("下一"));
        view.marks[0].current = Some(1);
        assert!(view.summary(&build).contains("还差 2 点"));
        view.marks.push(mark(None, Some(true)));
        let text = view.summary(&build);
        assert!(text.contains("至少还差 2 点") && text.contains("待确认 1 项"));
        view.marks.pop();
        view.marks[0].current = Some(3);
        assert!(view.summary(&build).contains("可见目标已齐"));
        view.marks.clear();
        assert!(!view.summary(&build).contains("已齐"));
    }
}
