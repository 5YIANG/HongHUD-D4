use crate::affix::AffixStyle;
#[path = "../../shared/boss_notice.rs"]
mod boss_notice;
use boss_notice::{BossNotice, PERIOD};
use crate::build_data::BuildData;
use crate::telemetry::{self, Level};
use serde::{Deserialize, Serialize};
use std::{fs, io};
use std::path::PathBuf;
use std::time::{Duration, Instant};

include!("../../shared/overlay_states.rs");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossBadge {
    Next(i64),
    Alert(i64),
    Spawn { elapsed: i64, next: Option<i64> },
    Preview(i64),
}

impl BossBadge {
    pub fn pulses(self) -> bool {
        match self {
            Self::Next(_) => false,
            Self::Preview(_) => true,
            Self::Spawn { elapsed, .. } => elapsed < 10,
            Self::Alert(t) => t <= 60 || (t % 60 == 0 || t % 60 > 54),
        }
    }
}

macro_rules! status_enum {
    ($($state:ident => $wire:literal, $tone:literal, $label:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
        pub enum OverlayState {
            $(#[serde(rename = $wire)] $state),*
        }

        impl OverlayState {
            pub fn id(self) -> &'static str {
                match self { $(Self::$state => $wire),* }
            }
        }

        #[cfg(test)]
        const STATE_IDS: &[(OverlayState, &str)] = &[$((OverlayState::$state, $wire)),*];
    };
}

overlay_states!(status_enum);

#[derive(Deserialize)]
pub struct Selection {
    pub revision: u64,
    pub build_key: String,
    pub build: BuildData,
    pub variant: usize,
    // Older snapshots always include an explicit choice. An omitted field on
    // a running session means keep the most recent F9 or tray choice.
    pub visible: Option<bool>,
    #[serde(default)]
    pub affix_style: AffixStyle,
}

impl Selection {
    /// Validate the desktop snapshot before resolving local choices. Returns
    /// whether the caller needs to load a different guide.
    pub(crate) fn prepare_update(
        &mut self, current: &BuildData, key: &str, applied_revision: u64, active_variant: usize,
    ) -> Result<bool, &'static str> {
        self.build.validate_selection(self.variant)?;
        let changed = self.build_key != key || self.build.class_name != current.class_name
            || self.build.bd != current.bd
            || self.build.source.as_ref().map(|s| (&s.channel, &s.revision))
                != current.source.as_ref().map(|s| (&s.channel, &s.revision));
        if !changed {
            // A snapshot cannot add a variant to an unchanged guide identity.
            if self.variant >= current.variants.len() { return Err("方案序号越界"); }
            if self.revision == applied_revision {
                // Re-reading a file after a transient error must not replay
                // startup commands over newer hotkey or tray choices.
                self.variant = active_variant;
                self.visible = None;
            }
        }
        Ok(changed)
    }
}

#[derive(PartialEq, Eq, Serialize)]
pub struct DesktopStatus {
    pub revision: u64,
    pub bd: String,
    pub variant: usize,
    pub visible: bool,
    pub visibility_requested: bool,
    pub state: OverlayState,
    pub game_class: Option<&'static str>,
    // Part of internal change detection even when class and state are
    // already None/Idle. There is no new desktop protocol state.
    #[serde(skip)]
    pub reset_character: bool,
    pub error: Option<String>,
    pub affix_issue: Option<&'static str>,
}

#[derive(PartialEq, Eq, Serialize)]
struct Snapshot {
    #[serde(flatten)]
    current: DesktopStatus,
    last_match: Option<OverlayState>,
    last_problem: Option<String>,
}

impl Snapshot {
    fn next(current: DesktopStatus, previous: Option<&Self>) -> Self {
        if current.reset_character {
            return Self { current, last_match: None, last_problem: None };
        }
        // A background status may show where the player left off. On
        // return the same HWND need not belong to the same character.
        let previous = previous.filter(|old| current.state == OverlayState::WaitingGame
            || (old.current.state != OverlayState::WaitingGame
                && old.current.game_class == current.game_class));
        let previous = previous.filter(|old| old.current.revision == current.revision
            && old.current.variant == current.variant && old.current.bd == current.bd);
        let recognized = current.visible && current.error.is_none()
            && matches!(current.state, OverlayState::TemperCandidates | OverlayState::Affixes | OverlayState::Locked
                | OverlayState::ParagonLocked | OverlayState::WarplanTargets | OverlayState::ExpertiseTarget | OverlayState::MercenaryTargets | OverlayState::TalismanTargets
                | OverlayState::AssignmentTargets | OverlayState::ArsenalTarget | OverlayState::SoulShardTarget);
        let last_match = if recognized { Some(current.state) } else { previous.and_then(|s| s.last_match) };
        let last_problem = if current.state == OverlayState::WaitingGame || !current.visible {
            previous.and_then(|s| s.last_problem.clone())
        } else {
            current.error.as_deref().or(current.affix_issue).or(match current.state {
                OverlayState::CaptureError => Some("画面捕获失败，请检查游戏显示模式"),
                OverlayState::RenderError => Some("高亮提交失败，已隐藏旧标记"),
                OverlayState::ClassMismatch => Some("游戏职业与配装不符，请切换角色或配装"),
                OverlayState::WaitingParagonClass => Some("尚未确认职业，打开角色面板后再回到巅峰盘"),
                OverlayState::WaitingParagon => Some("巅峰盘定位中，可缩小视野露出盘边或接门"),
                OverlayState::WaitingTree if current.game_class.is_none() =>
                    Some("尚未确认职业，打开角色面板后再回到技能树"),
                OverlayState::WaitingTree => Some("技能树正在定位"),
                OverlayState::TreeUnavailable => Some("技能定位模板不可用"),
                OverlayState::WaitingEquipment => Some("装备页等待悬停装备"),
                OverlayState::WaitingAssignment => Some("技能分配 · 请确认职业、攻略目标及底栏或兵器选择栏"),
                OverlayState::WaitingTalisman => Some("护身符 · 当前方案无可确认的封印或神符"),
                OverlayState::WaitingMercenary => Some("雇佣兵 · 未确认可见状态或攻略目标"),
                OverlayState::WaitingSoulShards => Some("灵魂碎片 · 请检查方案和碎片遮挡"),
                OverlayState::WaitingExpertise => Some("武器专精 · 未确认攻略行，请检查方案和遮挡"),
                OverlayState::WaitingWarplan => Some("请露出战争计划分支标题和节点"),
                OverlayState::MissingWarplan => Some("当前方案无可确认的分支目标"),
                _ => None,
            }).map(str::to_owned)
        };
        Self { current, last_match, last_problem }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boss_notice_expires_and_rejects_stale_or_unreadable_sessions() {
        use BossBadge::*;
        let text = DesktopSession::boss_badge;
        let event = br#"{"target":3600}"#;
        assert_eq!(text(event, -1), None);
        assert_eq!(text(event, 0), Some(Alert(3600)));
        assert_eq!(text(event, 1800), Some(Alert(1800)));
        assert_eq!(text(event, 3599), Some(Alert(1)));
        assert_eq!(text(event, 3600), Some(Spawn { elapsed: 0, next: None }));
        assert_eq!(text(event, 3660), None);
        let preview = br#"{"preview_until":10}"#;
        assert_eq!(text(preview, 0), Some(Preview(10)));
        assert_eq!(text(preview, 10), None);
        assert_eq!(text(b"null", 0), None);
        assert_eq!(text(b"[", 0), None);
    }

    #[test]
    fn pinned_countdown_rolls_over_without_hiding_the_spawn() {
        use BossBadge::*;
        let text = DesktopSession::boss_badge;
        let quiet = br#"{"pinned_next":12600}"#;
        let spawn = br#"{"target":0,"pinned_next":12600}"#;
        assert_eq!(text(quiet, 0), Some(Next(12600)));
        assert_eq!(text(spawn, 0), Some(Spawn { elapsed: 0, next: Some(12600) }));
        assert_eq!(text(spawn, 60), text(quiet, 60));
        assert_eq!(text(quiet, 12599), Some(Next(1)));
        assert_eq!(text(quiet, 12600), Some(Next(12600)));
        assert_eq!(text(quiet, 12601), None);
        assert_eq!(text(br#"{"target":0,"pinned_next":0}"#, 0), text(spawn, 0));
        assert_eq!(text(quiet, -1), None);
    }

    #[test]
    fn boss_pulse_only_runs_during_reminder_bursts() {
        use BossBadge::*;
        assert!(!Next(10).pulses());
        assert!(Preview(10).pulses());
        assert!(Alert(3600).pulses());
        assert!(Alert(295).pulses());
        assert!(!Alert(294).pulses());
        assert!(Alert(45).pulses());
        assert!(Spawn { elapsed: 9, next: None }.pulses());
        assert!(!Spawn { elapsed: 10, next: Some(12590) }.pulses());
    }

    #[test]
    fn partial_build_can_keep_equipment_without_a_tree_or_legacy_fallback() {
        let data = serde_json::json!({
            "bd":"25At","class":"Spiritborn","title":"partial",
            "source":{"version":1,"revision":"123","catalogs":{},"issues":["missing skilltree"]},
            "variants":[{
                "name":"test","totalPoints":0,"nodes":[],
                "gearAffixes":[{"slot":"护符","name":"太阳鸟颈饰","labels":[],"unresolved":0}],
                "source":{"number":1,"name":"test",
                    "gear":{"8":{"key":"Amulet_Unique_Spiritborn_100"}},
                    "charms":[{"key":"Talisman_Charm_Unique_Amulet_Unique_Spiritborn_100"}]}
            }]
        });
        let mut build: BuildData = serde_json::from_value(data).unwrap();
        build.validate_selection(0).unwrap();
        assert!(build.validate_selection(1).is_err());
        let plan = &build.variants[0];
        assert_eq!(plan.gear_affixes[0].slot, "护符");
        let original = &plan.source.as_ref().unwrap().fields;
        assert_ne!(original["gear"]["8"]["key"], original["charms"][0]["key"]);
        assert!(!original.contains_key("skillOrder"));
        let assets = std::path::Path::new("../../data/assets");
        for class in ["Spiritborn", "Barbarian"] {
            build.class_name = class.into();
            assert!(crate::load_skill_matcher(assets, assets, &build).is_none());
        }
        build.variants[0].source.as_mut().unwrap().number = 2;
        assert!(build.validate_selection(0).is_err());
        let legacy = BuildData::load(std::path::Path::new("../../data/build_25BM.json")).unwrap();
        assert!(crate::load_skill_matcher(assets, assets, &legacy).is_some());
    }

    #[test]
    fn item_power_uses_explicit_gear_values_only() {
        let mut data = serde_json::json!({
            "bd":"test","title":"partial",
            "source":{"version":1,"revision":"1","catalogs":{},"issues":[]},
            "variants":[{"name":"a","totalPoints":0,"nodes":[],
                "gearAffixes":[
                    {"slot":"剑","name":"同名","labels":[],"unresolved":0},
                    {"slot":"剑","name":"同名","labels":[],"unresolved":0},
                    {"slot":"头盔","name":"头","labels":[],"unresolved":0,"itemPower":900}],
                "source":{"number":1,"gear":{
                    "0":{"name":"头","itemPower":"900","mods":[]},
                    "1":{"name":"衣","itemPower":850,"mods":[]},
                    "5":{"name":"同名","itemType":"Sword","mods":[]},
                    "12":{"name":"同名","itemType":"Sword","itemPower":901,"mods":[]},
                    "99":{"name":"同名","itemType":"Sword","itemPower":900,"mods":[]}},
                    "charms":[{"itemPower":900}]}
            }]
        });
        let project = |raw| {
            let build = serde_json::from_value::<BuildData>(raw).unwrap().with_item_power();
            build.variants[0].gear_affixes.iter().map(|g| g.item_power).collect::<Vec<_>>()
        };
        assert_eq!(project(data.clone()), [None, Some(901), None, Some(850)]);
        data["source"] = serde_json::Value::Null;
        data["variants"][0]["source"] = serde_json::Value::Null;
        assert_eq!(project(data), [None; 3]);
    }

    #[test]
    #[ignore = "requires the desktop round trip in D4_IMPORT_EXPORT"]
    fn class_mechanics_reach_the_selected_overlay_session() {
        let root = std::env::var_os("D4_IMPORT_EXPORT").unwrap();
        let mut classes = std::collections::HashSet::new();
        let (mut total, mut choices, mut bindings, mut empty) = (0, 0, 0, 0);
        for entry in fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") { continue; }
            let sel: Selection = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            let i = sel.variant;
            sel.build.validate_selection(i).unwrap();
            let b = sel.build.with_class_hints();
            assert_eq!(path.file_stem().unwrap().to_str().unwrap(), format!("{}-{}", b.bd, i + 1));
            let raw = &b.variants[i].source.as_ref().unwrap().fields;
            let plan = b.class_plan(i).unwrap();
            assert!(!plan.incomplete, "{} #{}", b.bd, i + 1);
            assert!(b.class_hint(i, None).is_none());
            let text = b.class_hint(i, Some(&b.class_name));
            assert_eq!(text, plan.summary().as_deref());
            if text.is_none() {
                assert_eq!((b.bd.as_str(), i), ("25xz", 5));
                empty += 1;
            }
            for choice in &plan.choices {
                assert!(raw["expertise"].as_array().unwrap().iter().any(|v|
                    v == choice.key || v.as_array().is_some_and(|list| list.iter().any(|k| k == choice.key))));
            }
            for w in &plan.weapons {
                assert_eq!(b.class_name, "Barbarian");
                let slot = &raw["equipSkills"][w.position - 1];
                assert_eq!(slot["key"], w.key);
                assert!(slot["arsenal"].is_string());
                assert_eq!(slot["icon"], w.icon);
                assert_eq!(slot["rank"].as_u64(), w.rank.map(u64::from));
            }
            choices += plan.choices.len();
            bindings += plan.weapons.len();
            classes.insert(b.class_name.clone());
            total += 1;
        }
        assert_eq!((classes.len(), total, choices, bindings, empty), (8, 55, 118, 6, 1));
    }

    #[test]
    #[ignore = "requires the desktop round trip in D4_IMPORT_EXPORT"]
    fn exported_plans_reach_the_overlay_with_their_original_keys() {
        let root = std::env::var_os("D4_IMPORT_EXPORT").unwrap();
        let mut ids = std::collections::HashSet::new();
        let mut partial = 0;
        let mut powers = std::collections::BTreeMap::new();
        let mut empty = 0;
        for entry in fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") { continue; }
            let selection: Selection = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            selection.build.validate_selection(selection.variant).unwrap();
            let build = selection.build.with_item_power();
            let meta = build.source.unwrap();
            assert_eq!(meta.season, Some(16));
            assert!(meta.catalogs["skilltree"].contains("/74415/"));
            assert_eq!(!meta.issues.is_empty(), matches!(build.bd.as_str(), "25GM" | "26b0"));
            partial += usize::from(!meta.issues.is_empty());
            let plan = &build.variants[selection.variant];
            let original = plan.source.as_ref().unwrap();
            let fields = &original.fields;
            let gear = fields["gear"].as_object().unwrap();
            let mut raw: Vec<_> = gear.values().map(|item| {
                (item["name"].as_str().unwrap(), item["itemPower"].as_u64().unwrap())
            }).collect();
            let mut projected: Vec<_> = plan.gear_affixes.iter().map(|target| {
                let power = target.item_power.unwrap();
                *powers.entry(power).or_insert(0) += 1;
                empty += usize::from(target.labels.is_empty() && target.unresolved == 0);
                (target.name.as_str(), u64::from(power))
            }).collect();
            raw.sort_unstable();
            projected.sort_unstable();
            assert_eq!(raw, projected, "{} variant {}", build.bd, original.number);
            match (build.bd.as_str(), original.number) {
                ("25BM", 5) => {
                    assert_eq!(fields["gear"]["0"]["mods"][4]["value"], 2000);
                    assert_eq!(fields["warplan"]["Warplans_Seasonal_General"]["816"], 25);
                    assert_eq!(fields["gear"]["0"]["sockets"].as_array().unwrap().len(), 2);
                    assert!(fields["skillOrder"].is_null());
                }
                ("25xz", 1) => {
                    assert_eq!(fields["skillOrder"].as_array().unwrap().len(), 131);
                    assert_eq!(fields["skillOrder"][3]["remove"], true);
                }
                ("26b0", 2) => assert!(!plan.paragon_topology_complete),
                _ => {}
            }
            assert!(ids.insert((build.bd, original.number)));
        }
        assert_eq!((ids.len(), partial, empty), (55, 7, 29));
        assert_eq!(powers.into_iter().collect::<Vec<_>>(),
            [(666, 2), (850, 40), (900, 487), (901, 1)]);
    }

    fn status(state: OverlayState) -> DesktopStatus {
        DesktopStatus { revision: 1, bd: "25BM".into(), variant: 1, visible: true, visibility_requested: true,
            state, game_class: None, reset_character: false, error: None, affix_issue: None }
    }

    #[test]
    fn desktop_refresh_preserves_f9_but_explicit_visibility_still_wins() {
        let mut selection = serde_json::json!({
            "revision":1,"build_key":"a","variant":0,
            "build":{"bd":"test","title":"test","variants":[{"name":"a","totalPoints":0,"nodes":[]}]}
        });
        let mut mode = crate::runtime::Visibility::new(true);
        mode.toggle();
        for (command, requested) in [(None, false), (Some(true), true), (None, true), (Some(false), false)] {
            if let Some(command) = command {
                selection["visible"] = serde_json::json!(command);
            } else {
                selection.as_object_mut().unwrap().remove("visible");
            }
            let update: Selection = serde_json::from_value(selection.clone()).unwrap();
            mode.apply_selection(update.visible);
            assert_eq!(mode.requested(), requested);
            mode.update(true, false);
            let snapshot = Snapshot::next(DesktopStatus {
                visible: mode.enabled(), visibility_requested: mode.requested(),
                ..status(OverlayState::Idle)
            }, None);
            let wire = serde_json::to_value(snapshot).unwrap();
            assert_eq!(wire["visible"], false);
            assert_eq!(wire["visibility_requested"], requested);
            mode.update(true, true);
            assert_eq!(mode.enabled(), requested);
        }
    }

    #[test]
    fn unreadable_replacement_suspends_the_old_selection_until_a_valid_snapshot() {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
        let dir = std::env::temp_dir().join(format!("honghud-session-{}-{}", std::process::id(), nonce.as_nanos()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("selection.json");
        let mut session = DesktopSession::new(dir.clone());
        let plan = serde_json::json!({
            "revision":1, "build_key":"a", "variant":0, "visible":true,
            "build":{"bd":"test","title":"test","variants":[
                {"name":"a","totalPoints":0,"nodes":[]},
                {"name":"b","totalPoints":0,"nodes":[]}
            ]}
        });
        fs::write(&path, plan.to_string()).unwrap();
        let first = session.poll().unwrap();
        assert_eq!(first.build_key, "a");
        assert_eq!(first.visible, Some(true));
        let mut visibility = crate::runtime::Visibility::new(first.visible.unwrap());
        visibility.toggle(); // F9 while the first selection is active.
        // A missing file during replacement must also clear the cached mtime.
        fs::remove_file(&path).unwrap();
        session.next_poll = Instant::now();
        assert!(session.poll().is_none() && session.read_failed);
        visibility.update(false, true);
        fs::write(&path, "{").unwrap();
        session.next_poll = Instant::now();
        assert!(session.poll().is_none() && session.read_failed);
        fs::write(&path, plan.to_string()).unwrap();
        session.next_poll = Instant::now();
        let mut recovered = session.poll().unwrap();
        assert!(!session.read_failed);
        // The overlay selected the second variant without rewriting selection.json.
        assert!(!recovered.prepare_update(&first.build, &first.build_key, first.revision, 1).unwrap());
        assert_eq!(recovered.variant, 1);
        visibility.apply_selection(recovered.visible);
        visibility.update(true, true);

        // A new desktop command must still take effect after the recovery.
        let mut next = plan;
        next["revision"] = 2.into();
        fs::write(&path, next.to_string()).unwrap();
        session.selection_modified = None;
        session.next_poll = Instant::now();
        let mut command = session.poll().unwrap();
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&dir).unwrap();
        assert!(!visibility.enabled(), "re-reading the startup command undid F9");
        assert!(!command.prepare_update(&first.build, &first.build_key, first.revision, 1).unwrap());
        assert_eq!(command.variant, 0);
        visibility.apply_selection(command.visible);
        assert!(visibility.enabled());
    }

    #[test]
    fn replay_never_hides_an_invalid_selection_or_carries_choices_to_another_guide() {
        let snapshot = serde_json::json!({
            "revision":1, "build_key":"a", "variant":0, "visible":false,
            "build":{"bd":"Test","title":"test","class":"Barbarian",
            "source":{"version":1,"revision":"r","channel":"A","catalogs":{},"issues":[]},
            "variants":[
                {"name":"a","totalPoints":0,"nodes":[],"source":{"number":1}},
                {"name":"b","totalPoints":0,"nodes":[],"source":{"number":2}}
            ]}
        });
        let current: BuildData = serde_json::from_value(snapshot["build"].clone()).unwrap();
        let mut update: Selection = serde_json::from_value(snapshot).unwrap();
        update.variant = 2;
        assert!(update.prepare_update(&current, "a", 1, 1).is_err());
        update.variant = 0;
        update.build.bd = "test".into();
        assert!(update.prepare_update(&current, "a", 1, 1).unwrap());
        assert_eq!((update.variant, update.visible), (0, Some(false)));
        update.build.bd = current.bd.clone();
        update.build.source.as_mut().unwrap().channel = Some("B".into());
        assert!(update.prepare_update(&current, "a", 1, 1).unwrap());
        assert_eq!((update.variant, update.visible), (0, Some(false)));
    }

    #[test]
    fn protocol_serializes_the_shared_state_ids() {
        for &(state, id) in STATE_IDS {
            let snapshot = Snapshot::next(status(state), None);
            let json = serde_json::to_value(snapshot).unwrap();
            assert_eq!(json["state"], id);
            assert_eq!(json["last_match"].as_str(), match state {
                OverlayState::TemperCandidates | OverlayState::Affixes | OverlayState::Locked | OverlayState::ParagonLocked
                | OverlayState::WarplanTargets | OverlayState::ExpertiseTarget | OverlayState::MercenaryTargets | OverlayState::TalismanTargets
                | OverlayState::AssignmentTargets | OverlayState::ArsenalTarget | OverlayState::SoulShardTarget => Some(id),
                _ => None,
            });
        }
    }

    #[test]
    fn same_plan_cannot_carry_history_across_characters_or_a_return_to_game() {
        let game = |state, class| DesktopStatus { game_class: class, ..status(state) };
        let matched = Snapshot::next(game(OverlayState::Affixes, Some("Barbarian")), None);
        let idle = Snapshot::next(game(OverlayState::Idle, Some("Barbarian")), Some(&matched));
        assert_eq!(idle.last_match, Some(OverlayState::Affixes));
        let other = Snapshot::next(game(OverlayState::ClassMismatch, Some("Paladin")), Some(&idle));
        assert!(other.last_match.is_none() && other.last_problem.is_some());
        let background = Snapshot::next(status(OverlayState::WaitingGame), Some(&idle));
        assert_eq!(background.last_match, Some(OverlayState::Affixes));
        let back = Snapshot::next(game(OverlayState::Idle, Some("Barbarian")), Some(&background));
        assert!(back.last_match.is_none());

        // The previous character may have matched an item before their
        // class could be read. None -> None is still a character boundary.
        let matched = Snapshot::next(status(OverlayState::Affixes), None);
        let idle = Snapshot::next(status(OverlayState::Idle), Some(&matched));
        let lobby = Snapshot::next(DesktopStatus {
            reset_character: true, ..status(OverlayState::Idle)
        }, Some(&idle));
        assert!(idle.current != lobby.current);
        assert!(lobby.last_match.is_none() && lobby.last_problem.is_none());
        let json = serde_json::to_value(&lobby).unwrap();
        assert!(json.get("reset_character").is_none());
        let next = Snapshot::next(status(OverlayState::Idle), Some(&lobby));
        assert!(next.last_match.is_none());
    }

    #[test]
    fn disconnect_clears_board_history_and_problems_before_reconnecting() {
        let game = |state| DesktopStatus { game_class: Some("Barbarian"), ..status(state) };
        let board = Snapshot::next(game(OverlayState::ParagonLocked), None);
        let problem = Snapshot::next(game(OverlayState::WaitingParagon), Some(&board));
        assert_eq!(problem.last_match, Some(OverlayState::ParagonLocked));
        assert!(problem.last_problem.is_some());
        let dialog = Snapshot::next(DesktopStatus {
            reset_character: crate::scene::Scene::Disconnected.ends_character(),
            ..status(OverlayState::Idle)
        }, Some(&problem));
        let json = serde_json::to_value(&dialog).unwrap();
        assert_eq!(json["state"], "idle");
        assert!(json.get("reset_character").is_none());
        for field in ["game_class", "last_match", "last_problem"] {
            assert_eq!(json.get(field), Some(&serde_json::Value::Null), "{field}");
        }
        let reconnected = Snapshot::next(game(OverlayState::Idle), Some(&dialog));
        assert!(reconnected.last_match.is_none() && reconnected.last_problem.is_none());
    }

    #[test]
    fn background_retains_results_only_for_the_current_plan() {
        let matched = Snapshot::next(status(OverlayState::Locked), None);
        let error = Snapshot::next(status(OverlayState::CaptureError), Some(&matched));
        let background = Snapshot::next(status(OverlayState::WaitingGame), Some(&error));
        assert_eq!(background.last_match, Some(OverlayState::Locked));
        assert!(background.last_problem.is_some());
        let recovered = Snapshot::next(status(OverlayState::ParagonLocked), Some(&background));
        assert_eq!(recovered.last_match, Some(OverlayState::ParagonLocked));
        assert!(recovered.last_problem.is_none());
        for changed in [
            DesktopStatus { variant: 0, ..status(OverlayState::WaitingGame) },
            DesktopStatus { revision: 2, ..status(OverlayState::WaitingGame) },
        ] {
            let next = Snapshot::next(changed, Some(&background));
            assert!(next.last_match.is_none() && next.last_problem.is_none());
        }
        let hidden = Snapshot::next(DesktopStatus { visible: false, ..status(OverlayState::Locked) }, None);
        assert!(hidden.last_match.is_none());
    }
}

pub struct DesktopSession {
    pub stopping: bool,
    pub read_failed: bool,
    dir: PathBuf,
    selection_modified: Option<std::time::SystemTime>,
    next_poll: Instant,
    last_status: Option<Snapshot>,
}

impl DesktopSession {
    // Separate from selection.json: reminders must not reset tracking or visibility.
    pub fn boss_notice(&self, now: i64) -> Option<BossBadge> {
        let raw = fs::read(self.dir.join("boss.json")).ok()?;
        Self::boss_badge(&raw, now)
    }

    fn boss_badge(raw: &[u8], now: i64) -> Option<BossBadge> {
        let notice: BossNotice = serde_json::from_slice(raw).ok()?;
        let remaining = |at: i64| at.saturating_sub(now);
        if let Some(t) = notice.preview_until.map(remaining).filter(|t| (1..=10).contains(t)) {
            return Some(BossBadge::Preview(t));
        }
        // The desktop may publish the next deadline a fraction of a second after the overlay ticks.
        let next = match notice.pinned_next.map(remaining) {
            Some(0) => Some(PERIOD),
            Some(t @ 1..=PERIOD) => Some(t),
            _ => None,
        };
        match notice.target.map(remaining) {
            Some(t @ 1..=3600) => Some(BossBadge::Alert(t)),
            Some(t @ -59..=0) => Some(BossBadge::Spawn { elapsed: -t, next }),
            _ => next.map(BossBadge::Next),
        }
    }

    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            stopping: false,
            read_failed: false,
            selection_modified: None,
            next_poll: Instant::now(),
            last_status: None,
        }
    }

    pub fn poll(&mut self) -> Option<Selection> {
        let now = Instant::now();
        if now < self.next_poll {
            return None;
        }
        self.next_poll = now + Duration::from_millis(120);
        self.stopping = self.dir.join("stop").exists();
        if self.stopping {
            return None;
        }
        match self.read_selection() {
            Ok(selection) => {
                self.read_failed = false;
                selection
            }
            Err(error) => {
                if !self.read_failed {
                    telemetry::event(Level::Error, "overlay_selection_read_failed", error);
                }
                self.read_failed = true;
                self.selection_modified = None;
                None
            }
        }
    }

    fn read_selection(&mut self) -> io::Result<Option<Selection>> {
        let path = self.dir.join("selection.json");
        let modified = fs::metadata(&path)?.modified()?;
        if self.selection_modified == Some(modified) {
            return Ok(None);
        }
        let selection = serde_json::from_slice(&fs::read(path)?)?;
        self.selection_modified = Some(modified);
        Ok(Some(selection))
    }

    pub fn publish(&mut self, status: DesktopStatus) {
        if self.last_status.as_ref().is_some_and(|old| old.current == status) {
            return;
        }
        let status = Snapshot::next(status, self.last_status.as_ref());
        let Ok(data) = serde_json::to_vec(&status) else {
            return;
        };
        let pending = self.dir.join("status.tmp");
        match fs::write(&pending, data).and_then(|()| fs::rename(&pending, self.dir.join("status.json"))) {
            Ok(()) => self.last_status = Some(status),
            Err(error) => {
                telemetry::event(Level::Warn, "overlay_status_write_failed", error);
            }
        }
    }
}