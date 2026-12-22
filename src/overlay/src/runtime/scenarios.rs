use super::schedule::Observations;
use super::*;
use crate::capture::CaptureStatus;
use crate::character_class::ClassFrame;
use crate::matcher::ViewKind;
use crate::paragon::{Field, Frame};
use crate::scene::Scene;
use std::sync::OnceLock;

// Frozen reference from a2afcc5. The live path must not call this function.
fn legacy_select(actionable: Scene, active: bool, keep_paragon: bool) -> WorkMode {
    let scene = if active { actionable } else { Scene::Idle };
    match scene {
        Scene::Temper => WorkMode::Temper,
        Scene::Equipment => WorkMode::Equipment,
        Scene::Warplan => WorkMode::Warplan,
        Scene::Expertise => WorkMode::Expertise,
        Scene::SoulShards => WorkMode::SoulShards,
        Scene::Mercenary => WorkMode::Mercenary,
        Scene::Talisman => WorkMode::Talisman,
        Scene::Assignment => WorkMode::Assignment,
        Scene::SkillTree(_) => WorkMode::SkillCandidate,
        Scene::Paragon(_) => WorkMode::Paragon,
        _ if active && keep_paragon => WorkMode::Paragon,
        Scene::Idle | Scene::CharacterSelection | Scene::Disconnected | Scene::Unknown => {
            WorkMode::Idle
        }
    }
}

fn page_mode(scene: Scene) -> Option<WorkMode> {
    Some(legacy_select(scene, true, false)).filter(|&m| m != WorkMode::Idle)
}

/// 两个不同视角的巅峰盘。Field 无公开构造，先从真实画面识别，再平移 clip。
fn boards() -> (Field, Field) {
    static BOARD: OnceLock<Field> = OnceLock::new();
    let a = *BOARD.get_or_init(|| {
        let mut image = image::open("../../test/fixtures/class/window-board.png")
            .expect("board fixture")
            .into_rgba8();
        for pixel in image.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let (width, height) = (image.width() as usize, image.height() as usize);
        let frame = Frame {
            pixels: image.as_raw(),
            width: width as _,
            height: height as _,
        };
        let class = ClassFrame::new(image.as_raw(), width, height).expect("class frame");
        match crate::scene::classify(&frame, class) {
            Scene::Paragon(field) => field,
            other => panic!("window-board.png classified as {other:?}"),
        }
    });
    let mut b = a;
    b.clip.x += 1;
    assert_ne!(a, b);
    (a, b)
}

fn all_scenes() -> Vec<Scene> {
    let (a, b) = boards();
    let scenes = vec![
        Scene::Equipment,
        Scene::Expertise,
        Scene::SoulShards,
        Scene::Mercenary,
        Scene::Talisman,
        Scene::Assignment,
        Scene::Warplan,
        Scene::Temper,
        Scene::SkillTree(ViewKind::None),
        Scene::SkillTree(ViewKind::Fullscreen),
        Scene::SkillTree(ViewKind::Panel),
        Scene::Paragon(a),
        Scene::Paragon(b),
        Scene::Idle,
        Scene::CharacterSelection,
        Scene::Disconnected,
        Scene::Unknown,
    ];
    // 新增 Scene 变体时这里编译失败，提醒补充序列。
    for scene in &scenes {
        match scene {
            Scene::Equipment
            | Scene::Expertise
            | Scene::SoulShards
            | Scene::Mercenary
            | Scene::Talisman
            | Scene::Assignment
            | Scene::Warplan
            | Scene::Temper
            | Scene::SkillTree(_)
            | Scene::Paragon(_)
            | Scene::Idle
            | Scene::CharacterSelection
            | Scene::Disconnected
            | Scene::Unknown => {}
        }
    }
    scenes
}

fn work_pages() -> Vec<Scene> {
    all_scenes()
        .into_iter()
        .filter(|&s| page_mode(s).is_some())
        .collect()
}

#[derive(Clone, Copy, Debug)]
enum Tick {
    /// NewFrame 且尺寸匹配：页面观察只在这里发生。
    Fresh(Scene),
    /// Unchanged：沿用已有画面，不能推进确认。
    Cached,
    /// 抓屏失败或尺寸不符：!usable，主循环重置 SceneTracker。
    Lost,
}

/// 对照基线页面判定和当前主循环中的页面确认、业务切换与撤销。
/// 主循环只在 new_frame || need_redraw || !usable 等条件下做决定；
/// 这里每轮都做，select 为纯函数，结果应相同。
struct Replay {
    reference: bool,
    observations: Observations,
    mode: WorkMode,
    visible: bool,
    wrong_class: bool,
    selection_error: bool,
    /// paragon_guide.fading(cursor) 的结果（产品中有副作用，这里只取布尔值）。
    fading: bool,
    switches: usize,
}

impl Replay {
    fn new(reference: bool) -> Self {
        Self {
            reference,
            observations: Observations::default(),
            mode: WorkMode::Idle,
            visible: true,
            wrong_class: false,
            selection_error: false,
            fading: false,
            switches: 0,
        }
    }

    fn step(&mut self, tick: Tick) -> WorkMode {
        let status = match tick {
            Tick::Fresh(_) => CaptureStatus::NewFrame,
            Tick::Cached => CaptureStatus::Unchanged,
            Tick::Lost => CaptureStatus::Error,
        };
        let (_, usable) = self.observations.capture(status, true);
        if let Tick::Fresh(scene) = tick {
            self.observations.scenes.observe_frame(scene, None);
        }
        let active = usable && self.visible && !self.wrong_class && !self.selection_error;
        let actionable = self.observations.scenes.actionable();
        let changing = self.observations.scenes.changing_board_view();
        let obscured = self.observations.scenes.obscured();
        let keep = self.mode == WorkMode::Paragon && (changing || (obscured && self.fading));
        let next = if self.reference {
            legacy_select(actionable, active, keep)
        } else {
            self.mode
                .next(&self.observations.scenes, active, || self.fading)
        };

        // 不变式：断线、选角不处于任何过渡；不可执行时必为 Idle；
        // 巅峰只在本页或明确过渡中保留；其他模式必须由当前可执行页面授权。
        if actionable.ends_character() {
            assert!(
                !changing && !obscured,
                "{tick:?}: character boundary in transition"
            );
        }
        if !active {
            assert_eq!(next, WorkMode::Idle, "{tick:?}: inactive");
        }
        match next {
            WorkMode::Idle => {}
            WorkMode::Paragon => assert!(
                matches!(actionable, Scene::Paragon(_))
                    || (keep && matches!(actionable, Scene::Idle | Scene::Unknown)),
                "{tick:?}: paragon on {actionable:?}"
            ),
            other => assert_eq!(Some(other), page_mode(actionable), "{tick:?}"),
        }

        if next != self.mode {
            self.switches += 1;
            self.mode = next;
        }
        next
    }

    fn run(&mut self, ticks: &[Tick]) -> Vec<WorkMode> {
        ticks.iter().map(|&tick| self.step(tick)).collect()
    }
}

impl Default for Replay {
    fn default() -> Self {
        Self::new(false)
    }
}

fn confirmed(scene: Scene) -> Replay {
    let mut replay = Replay::default();
    replay.run(&[Tick::Fresh(scene), Tick::Fresh(scene)]);
    assert_eq!(replay.observations.scenes.actionable(), scene);
    assert!(!replay.observations.scenes.needs_confirmation());
    replay
}

#[test]
fn select_matches_the_legacy_decision_for_every_input() {
    for scene in all_scenes() {
        for active in [false, true] {
            for keep in [false, true] {
                if scene.ends_character() && keep {
                    assert_eq!(WorkMode::select(scene, active, keep), WorkMode::Idle);
                    continue;
                }
                assert_eq!(
                    WorkMode::select(scene, active, keep),
                    legacy_select(scene, active, keep),
                    "{scene:?} active={active} keep={keep}"
                );
            }
        }
    }
}

#[test]
fn short_sequences_match_the_legacy_replay_and_hold_invariants() {
    let (a, b) = boards();
    let alphabet = [
        Tick::Fresh(Scene::Equipment),
        Tick::Fresh(Scene::SkillTree(ViewKind::Panel)),
        Tick::Fresh(Scene::Paragon(a)),
        Tick::Fresh(Scene::Paragon(b)),
        Tick::Fresh(Scene::Unknown),
        Tick::Fresh(Scene::Idle),
        Tick::Fresh(Scene::Disconnected),
        Tick::Cached,
        Tick::Lost,
    ];
    let n = alphabet.len();
    let prefix = [Tick::Fresh(Scene::Paragon(a)); 2];
    for code in 0..n.pow(4) {
        let ticks: Vec<Tick> = (0..4u32).map(|i| alphabet[code / n.pow(i) % n]).collect();
        for fading in [false, true] {
            let mut new = Replay::new(false);
            let mut old = Replay::new(true);
            new.fading = fading;
            old.fading = fading;
            new.run(&prefix);
            old.run(&prefix);
            assert_eq!(
                new.run(&ticks),
                old.run(&ticks),
                "{ticks:?} fading={fading}"
            );
            assert_eq!(new.switches, old.switches, "{ticks:?} fading={fading}");
        }
    }
}

#[test]
fn a_page_needs_two_fresh_frames_and_cached_ticks_cannot_confirm_it() {
    let skill = Scene::SkillTree(ViewKind::Panel);
    let mut replay = Replay::default();
    // 首张新帧之前的缓存画面不可用。
    assert_eq!(replay.run(&[Tick::Cached; 3]), [WorkMode::Idle; 3]);
    let mut ticks = vec![Tick::Fresh(skill)];
    ticks.extend([Tick::Cached; 8]);
    ticks.push(Tick::Fresh(skill));
    let modes = replay.run(&ticks);
    assert!(modes[..9].iter().all(|&m| m == WorkMode::Idle), "{modes:?}");
    assert_eq!(modes[9], WorkMode::SkillCandidate);
    assert_eq!(replay.switches, 1);
}

#[test]
fn the_first_contradictory_frame_revokes_and_waiting_does_not_restore() {
    // 文档示例：已确认装备 → 疑似技能树 → 多轮无新帧 → 再出现技能树。
    let skill = Scene::SkillTree(ViewKind::Panel);
    let mut replay = confirmed(Scene::Equipment);
    assert_eq!(replay.step(Tick::Fresh(skill)), WorkMode::Idle);
    for _ in 0..20 {
        assert_eq!(replay.step(Tick::Cached), WorkMode::Idle);
        assert!(replay.observations.scenes.needs_confirmation());
        assert_eq!(
            replay.observations.scenes.stable(),
            Scene::Equipment,
            "历史页面仍在，但不授权"
        );
    }
    assert_eq!(replay.step(Tick::Fresh(skill)), WorkMode::SkillCandidate);
}

#[test]
fn returning_to_the_old_page_cancels_the_pending_switch_through_idle() {
    for next in [
        Scene::Unknown,
        Scene::SkillTree(ViewKind::Panel),
        Scene::Warplan,
    ] {
        let mut replay = confirmed(Scene::Equipment);
        let before = replay.switches;
        assert_eq!(
            replay.run(&[
                Tick::Fresh(next),
                Tick::Cached,
                Tick::Fresh(Scene::Equipment)
            ]),
            [WorkMode::Idle, WorkMode::Idle, WorkMode::Equipment],
            "{next:?}"
        );
        assert!(!replay.observations.scenes.needs_confirmation());
        // 两次换模式意味着主循环已清空卡片与搜索，旧卡不能凭历史直接上屏。
        assert_eq!(replay.switches - before, 2, "{next:?}");
    }
}

#[test]
fn repeated_identical_frames_keep_the_decision_without_extra_switches() {
    for page in work_pages() {
        let mut replay = confirmed(page);
        let (mode, switches) = (replay.mode, replay.switches);
        for tick in [
            Tick::Fresh(page),
            Tick::Cached,
            Tick::Fresh(page),
            Tick::Cached,
            Tick::Cached,
        ] {
            assert_eq!(replay.step(tick), mode, "{page:?} {tick:?}");
        }
        assert_eq!(replay.switches, switches, "{page:?}");
    }
}

#[test]
fn disconnect_and_character_selection_exit_at_once_and_cancel_any_transition() {
    let (a, b) = boards();
    for exit in [Scene::Disconnected, Scene::CharacterSelection] {
        for pending in [
            None,
            Some(Scene::Paragon(b)),
            Some(Scene::Unknown),
            Some(Scene::Equipment),
        ] {
            let mut replay = confirmed(Scene::Paragon(a));
            replay.fading = true;
            if let Some(scene) = pending {
                replay.step(Tick::Fresh(scene));
                assert!(replay.observations.scenes.needs_confirmation());
            }
            assert_eq!(
                replay.step(Tick::Fresh(exit)),
                WorkMode::Idle,
                "{exit:?} after {pending:?}"
            );
            assert_eq!(replay.observations.scenes.stable(), exit);
            assert!(!replay.observations.scenes.needs_confirmation());
            for _ in 0..5 {
                assert_eq!(replay.step(Tick::Cached), WorkMode::Idle);
            }
            // 回到游戏必须重新确认，同一张新帧不能直接恢复旧页。
            assert_eq!(replay.step(Tick::Fresh(Scene::Paragon(a))), WorkMode::Idle);
            assert_eq!(
                replay.step(Tick::Fresh(Scene::Paragon(a))),
                WorkMode::Paragon
            );
        }
    }
}

#[test]
fn a_definite_idle_exit_is_not_a_paragon_transition() {
    let (a, _) = boards();
    let mut replay = confirmed(Scene::Paragon(a));
    replay.fading = true;
    assert_eq!(replay.step(Tick::Fresh(Scene::Idle)), WorkMode::Idle);
    assert!(
        !replay.observations.scenes.obscured() && !replay.observations.scenes.changing_board_view()
    );
}

#[test]
fn capture_loss_drops_confirmation_and_the_paragon_carry() {
    let (a, b) = boards();
    for page in [Scene::Equipment, Scene::Paragon(a)] {
        let mut replay = confirmed(page);
        replay.fading = true;
        if matches!(page, Scene::Paragon(_)) {
            assert_eq!(
                replay.step(Tick::Fresh(Scene::Paragon(b))),
                WorkMode::Paragon
            );
        }
        assert_eq!(replay.step(Tick::Lost), WorkMode::Idle, "{page:?}");
        assert_eq!(replay.observations.scenes.stable(), Scene::Unknown);
        // 恢复后的旧像素不算确认；obscured 为真也不能重新接上巅峰。
        assert_eq!(replay.step(Tick::Cached), WorkMode::Idle, "{page:?}");
        assert_eq!(replay.step(Tick::Fresh(page)), WorkMode::Idle, "{page:?}");
        assert_eq!(
            Some(replay.step(Tick::Fresh(page))),
            page_mode(page),
            "{page:?}"
        );
    }
}

#[test]
fn a_board_view_change_carries_paragon_without_authorizing_either_board() {
    let (a, b) = boards();
    let mut replay = confirmed(Scene::Paragon(a));
    let switches = replay.switches;
    assert_eq!(
        replay.step(Tick::Fresh(Scene::Paragon(b))),
        WorkMode::Paragon
    );
    assert!(replay.observations.scenes.changing_board_view());
    // 模式保留只为接门意图；新旧两盘都不能被授权绘制或收结果。
    assert_eq!(replay.observations.scenes.actionable(), Scene::Idle);
    for _ in 0..10 {
        assert_eq!(replay.step(Tick::Cached), WorkMode::Paragon);
        assert_eq!(replay.observations.scenes.actionable(), Scene::Idle);
    }
    assert_eq!(
        replay.step(Tick::Fresh(Scene::Paragon(b))),
        WorkMode::Paragon
    );
    assert_eq!(replay.observations.scenes.actionable(), Scene::Paragon(b));
    assert_eq!(replay.switches, switches, "换盘过渡不能触发模式清理");
}

#[test]
fn an_obscured_board_is_carried_only_while_the_preview_control_fades() {
    let (a, _) = boards();
    for fading in [false, true] {
        let mut replay = confirmed(Scene::Paragon(a));
        replay.fading = fading;
        let carried = if fading {
            WorkMode::Paragon
        } else {
            WorkMode::Idle
        };
        assert_eq!(
            replay.step(Tick::Fresh(Scene::Unknown)),
            carried,
            "pending, fading={fading}"
        );
        assert_eq!(
            replay.step(Tick::Fresh(Scene::Unknown)),
            carried,
            "stable, fading={fading}"
        );
        assert_eq!(replay.observations.scenes.actionable(), Scene::Unknown);
        assert!(replay.observations.scenes.obscured());
        replay.fading = false;
        assert_eq!(replay.step(Tick::Cached), WorkMode::Idle);
        // 一旦离开 Paragon，过渡条件不能把模式拉回来。
        replay.fading = true;
        assert_eq!(replay.step(Tick::Cached), WorkMode::Idle);
        assert_eq!(replay.step(Tick::Fresh(Scene::Paragon(a))), WorkMode::Idle);
        assert_eq!(
            replay.step(Tick::Fresh(Scene::Paragon(a))),
            WorkMode::Paragon
        );
    }
}

#[test]
fn only_board_changes_and_obscured_frames_carry_paragon() {
    let (a, _) = boards();
    for next in all_scenes() {
        if matches!(next, Scene::Paragon(_) | Scene::Unknown) {
            continue;
        }
        let mut replay = confirmed(Scene::Paragon(a));
        replay.fading = true;
        assert_eq!(replay.step(Tick::Fresh(next)), WorkMode::Idle, "{next:?}");
    }
}

#[test]
fn switching_between_work_pages_always_passes_through_idle() {
    let pages = work_pages();
    for &from in &pages {
        for &to in &pages {
            if from == to {
                continue;
            }
            let mut replay = confirmed(from);
            replay.fading = true;
            let first = replay.step(Tick::Fresh(to));
            let second = replay.step(Tick::Fresh(to));
            assert_eq!(Some(second), page_mode(to), "{from:?} -> {to:?}");
            let board_change = matches!((from, to), (Scene::Paragon(_), Scene::Paragon(_)));
            let expected = if board_change {
                WorkMode::Paragon
            } else {
                WorkMode::Idle
            };
            assert_eq!(first, expected, "{from:?} -> {to:?}");
        }
    }
}

#[test]
fn inactive_gates_force_idle_but_keep_the_page_confirmation() {
    let (a, b) = boards();
    let gate = |replay: &mut Replay, which: usize, on: bool| match which {
        0 => replay.visible = !on,
        1 => replay.wrong_class = on,
        _ => replay.selection_error = on,
    };
    for which in 0..3 {
        for page in work_pages() {
            let mut replay = confirmed(page);
            gate(&mut replay, which, true);
            assert_eq!(
                replay.step(Tick::Cached),
                WorkMode::Idle,
                "gate {which} {page:?}"
            );
            assert_eq!(
                replay.observations.scenes.actionable(),
                page,
                "开关不改写页面确认"
            );
            gate(&mut replay, which, false);
            // 现状：页面已确认时，解除门控无需新帧即恢复。改变须单独决策。
            assert_eq!(
                Some(replay.step(Tick::Cached)),
                page_mode(page),
                "gate {which} {page:?}"
            );
        }
        // 换盘过渡中被关闭：接门模式同样放弃。
        let mut replay = confirmed(Scene::Paragon(a));
        replay.fading = true;
        gate(&mut replay, which, true);
        assert_eq!(
            replay.step(Tick::Fresh(Scene::Paragon(b))),
            WorkMode::Idle,
            "gate {which}"
        );
    }
}
