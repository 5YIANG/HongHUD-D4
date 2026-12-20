#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod native_ocr;
mod affix;
mod affix_card;
mod arsenal;
mod affix_trace;
mod card_bench;

#[path = "../../shared/card_event.rs"]
mod card_event;
mod card_mode;
#[path = "../../shared/panel_assets.rs"]
mod panel_assets;
use card_mode::{current as card_mode, CardMode};
mod background;
#[path = "../../shared/build_data/mod.rs"]
mod build_data;
mod capture;
mod character_class;
mod desktop_session;
mod feedback;
mod hellwyrm;
mod temper;
mod icon_rim;
mod matcher;
mod motion;
mod overlay;
mod paragon;
mod paragon_surface;
mod prism_icons;
mod rim_dump;
mod scene;
mod skill_search;
mod skill_progress;
#[path = "../../shared/diagnostics/log.rs"]
mod diagnostics_log;
#[path = "../../shared/diagnostics/settings.rs"]
mod diagnostics_settings;
#[path = "../../shared/hellwyrm_data.rs"]
mod hellwyrm_data;
mod telemetry;
mod expertise;
use expertise::soul_shards;
mod mercenary_panel;
mod talisman;
mod warplan;
mod warplan_display;
mod warplan_trace;

use build_data::BuildData;
use capture::{
    get_foreground_diablo, get_mouse_state, primary_screen_size, CapturePace, CaptureScene, CaptureStatus, ScreenCapturer,
    WindowTarget,
};
use character_class::{ClassFrame, ClassTracker};
use desktop_session::{DesktopSession, DesktopStatus, OverlayState, Selection};
use matcher::{MatchResult, SkillTreeMatcher};
use overlay::{Direct2DOverlay, OverlayEvent};
use rim_dump::RimDumper;
use scene::{Scene, SceneTracker};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use telemetry::Level;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_SINGLETHREADED};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum WorkMode {
    #[default]
    Idle,
    Temper,
    Equipment,
    SkillCandidate,
    Paragon,
    Warplan,
    Expertise,
    SoulShards,
    Mercenary,
    Talisman,
    Assignment,
}

impl WorkMode {
    fn capture_scene(self) -> CaptureScene {
        match self {
            Self::Idle => CaptureScene::Idle,
            Self::Temper | Self::Assignment => CaptureScene::Warplan,
            Self::Equipment | Self::Talisman => CaptureScene::Equipment,
            Self::SkillCandidate | Self::Paragon => CaptureScene::Tree,
            Self::Warplan | Self::Expertise | Self::SoulShards | Self::Mercenary => CaptureScene::Warplan,
        }
    }
}

// Retrying every event-loop tick on device loss can starve the game. Hide
// immediately and only clear the error after a successful presentation.
#[derive(Default)]
struct Presentation {
    retry_at: Option<Instant>,
    cancelled: bool,
    reattach: bool,
}

impl Presentation {
    fn ready(&self, now: Instant) -> bool {
        self.retry_at.is_none_or(|at| now >= at)
    }

    // Run after EndDraw, before either presentation backend. A move only
    // invalidates screen coordinates. Even a short observed focus loss
    // invalidates the session, including a return to the same HWND.
    fn authorize(&mut self, expected: WindowTarget, latest: Option<WindowTarget>) -> bool {
        self.cancelled = latest != Some(expected);
        self.reattach = latest.is_none_or(|w| !w.same_surface(expected));
        !self.cancelled
    }

    fn record(&mut self, submitted: bool, now: Instant) {
        self.retry_at = (!submitted).then(|| now + Duration::from_millis(100));
    }
}

// Focus changes invalidate captured pixels, not the confirmed character.
fn update_foreground(
    active: &mut Option<WindowTarget>,
    next: Option<WindowTarget>,
) -> bool {
    let previous = std::mem::replace(active, next);
    match (previous, next) {
        (Some(previous), Some(next)) => !previous.same_surface(next),
        (None, None) => false,
        _ => true,
    }
}

// A missing local template disables only skill recognition for this snapshot.
fn load_skill_matcher(assets: &Path, cache: &Path, build: &BuildData) -> Option<SkillTreeMatcher> {
    match SkillTreeMatcher::for_build(assets, cache, build) {
        Ok(matcher) => Some(matcher),
        Err(error) => {
            telemetry::event(Level::Warn, "skill_templates_unavailable", error);
            None
        }
    }
}

// Routing only authorizes a search. A locked pose is the evidence used by the renderer.
fn update_skill_candidate(
    matcher: &mut SkillTreeMatcher,
    current: &mut MatchResult,
    scene: Scene,
    class_confirmed: bool,
) -> bool {
    let view = match scene {
        Scene::SkillTree(view) => Some(view),
        _ => None,
    };
    let changed = matcher.set_skill_view(view, class_confirmed && view.is_some());
    if changed {
        *current = MatchResult::idle(0.0);
    }
    changed
}

fn find_data_dir() -> PathBuf {
    let candidates = [PathBuf::from("data"), PathBuf::from("../data"), PathBuf::from("../../data")];
    for c in candidates {
        if c.join("assets/ocr").is_dir() {
            return c;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for rel in ["data", "../data", "../../data", "../../../data", "../../../../data"] {
                let p = dir.join(rel);
                if p.join("assets/ocr").is_dir() {
                    return p;
                }
            }
        }
    }
    PathBuf::from("data")
}

fn working_set_mb() -> f64 {
    unsafe {
        let mut pmc = PROCESS_MEMORY_COUNTERS::default();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb).is_ok() {
            return pmc.WorkingSetSize as f64 / (1024.0 * 1024.0);
        }
        0.0
    }
}

#[cfg(test)]
mod equipment_replay;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "release timing while Diablo IV remains in foreground"]
    fn foreground_recheck_cost() {
        let target = get_foreground_diablo().expect("focus Diablo IV before measuring");
        let mut layer = Presentation::default();
        for round in 1..=2 {
            let mut costs = Vec::with_capacity(200);
            for _ in 0..200 {
                thread::sleep(Duration::from_millis(10));
                let start = Instant::now();
                let accepted = layer.authorize(target, get_foreground_diablo());
                costs.push(start.elapsed().as_nanos());
                assert!(accepted, "target changed, discard this run");
            }
            costs.sort_unstable();
            eprintln!("foreground {round} n=200 p50={} p95={} max={} ns", costs[99], costs[189], costs[199]);
        }
    }

    #[test]
    fn window_change_during_draw_cancels_the_submission() {
        use windows::Win32::Foundation::HWND;
        let a = WindowTarget { hwnd: HWND(std::ptr::dangling_mut()), left: 0, top: 0, width: 2560, height: 1440 };
        let moved = WindowTarget { left: -2560, ..a };
        let mut presentation = Presentation::default();
        for next in [None, Some(WindowTarget { hwnd: HWND::default(), ..a }),
                     Some(WindowTarget { width: 1920, ..a })] {
            assert!(!presentation.authorize(a, next));
            assert!(presentation.cancelled && presentation.reattach);
            // The normal foreground poll now sees the initial surface again.
            // Without remembering the interruption, the queued frame survives.
            let mut active = Some(a);
            assert!(!update_foreground(&mut active, Some(a)));
            assert!(std::mem::take(&mut presentation.reattach));
            assert!(presentation.retry_at.is_none());
        }
        assert!(!presentation.authorize(a, Some(moved)));
        assert!(presentation.cancelled && !presentation.reattach);
        assert!(presentation.authorize(moved, Some(moved)));
        assert!(!presentation.cancelled && !presentation.reattach);
    }

    #[test]
    fn failed_submission_stays_unpublished_until_retry_succeeds() {
        let mut layer = Presentation::default();
        let now = Instant::now();
        layer.record(false, now);
        assert!(!layer.ready(now + Duration::from_millis(99)));
        assert!(layer.ready(now + Duration::from_millis(100)));
        assert!(layer.retry_at.is_some());
        layer.record(true, now + Duration::from_millis(100));
        assert_eq!(layer.retry_at, None);
    }

    #[test]
    fn war_plans_use_a_separate_guide() {
        assert_panel_scene("war-plans.png", Scene::Warplan);
    }

    #[test]
    fn spirit_brazier_stays_idle() {
        assert_panel_scene("spirit-brazier.png", Scene::Idle);
    }

    #[test]
    fn blacksmith_salvage_stays_idle() {
        assert_panel_scene("blacksmith-salvage.png", Scene::Idle);
    }

    #[test]
    fn blacksmith_with_visible_gear_column_enters_equipment_and_locates_cards() {
        let mut image = image::open(Path::new("../../test/fixtures/blacksmith-compare.jpg"))
            .unwrap()
            .into_rgba8();
        for pixel in image.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let (w, h) = (image.width() as usize, image.height() as usize);
        let frame = paragon::Frame { pixels: image.as_raw(), width: w, height: h };
        let class = ClassFrame::new(frame.pixels, w, h).unwrap();
        assert!(class.activity_panel_visible());
        assert!(class.gear_column_visible());
        assert_eq!(class.equipment_pointer((120, 300)), (120, 300));
        assert_eq!(scene::classify(&frame, class), Scene::Equipment);
        let mut locator = affix_card::CardLocator::default();
        let cards = locator
            .find::<false>(frame.pixels, (w, h), (w as i32) * 9 / 10)
            .expect("should locate tooltip cards next to blacksmith");
        assert!(cards.equipped.is_some(), "should locate both comparison cards");
    }

    fn assert_panel_scene(file: &str, expected: Scene) {
        let mut image = image::open(Path::new("../../test/fixtures").join(file)).unwrap().into_rgba8();
        for pixel in image.pixels_mut() { pixel.0.swap(0, 2); }
        let frame = paragon::Frame {
            pixels: image.as_raw(),
            width: image.width() as usize,
            height: image.height() as usize,
        };
        let class = ClassFrame::new(frame.pixels, frame.width, frame.height).unwrap();
        assert_eq!(scene::classify(&frame, class), expected, "{file}");
    }

    #[test]
    fn warehouse_controls_select_equipment_and_town_returns_to_idle() {
        // Only the stash and bag controls are retained from these two 1440p captures.
        for (png, warehouse) in [
            (include_bytes!("../../../test/fixtures/warehouse-stash.png").as_slice(), true),
            (include_bytes!("../../../test/fixtures/warehouse-town.png").as_slice(), false),
        ] {
            let mut image = image::load_from_memory(png).unwrap().into_rgba8();
            for pixel in image.pixels_mut() { pixel.0.swap(0, 2); }
            let (width, height) = (image.width() as usize, image.height() as usize);
            let frame = paragon::Frame { pixels: image.as_raw(), width, height };
            let class = ClassFrame::new(frame.pixels, width, height).unwrap();
            assert_eq!(class.stash_visible(), warehouse);
            let selected = scene::classify(&frame, class);
            if warehouse {
                assert_eq!(selected, Scene::Equipment);
            } else {
                assert_eq!(selected, Scene::Unknown);
            }
        }
    }

    #[test]
    fn ring_card_covering_the_sort_button_stays_on_equipment() {
        let bytes = include_bytes!("../../../test/fixtures/ring-compare-tabs.png");
        let mut image = image::load_from_memory(bytes).unwrap().into_rgba8();
        for pixel in image.pixels_mut() { pixel.0.swap(0, 2); }
        let (w, h) = (image.width() as usize, image.height() as usize);
        let frame = paragon::Frame { pixels: image.as_raw(), width: w, height: h };
        let class = ClassFrame::new(frame.pixels, w, h).unwrap();
        assert_eq!(class.equipment_pointer((120, 300)), (120, 300));
        assert_eq!(scene::classify(&frame, class), Scene::Equipment);
    }

    #[test]
    fn controller_inventory_and_stash_enter_equipment_and_locate_cards() {
        for (jpg, expect_equipment, expect_stash) in [
            (include_bytes!("../../../test/fixtures/controller-inventory.jpg").as_slice(), true, false),
            (include_bytes!("../../../test/fixtures/controller-stash.jpg").as_slice(), false, true),
        ] {
            let mut image = image::load_from_memory(jpg).unwrap().into_rgba8();
            for pixel in image.pixels_mut() { pixel.0.swap(0, 2); }
            let (w, h) = (image.width() as usize, image.height() as usize);
            let frame = paragon::Frame { pixels: image.as_raw(), width: w, height: h };
            let class = ClassFrame::new(frame.pixels, w, h).unwrap();
            assert_eq!(class.equipment_visible(), expect_equipment);
            let pointer = class.equipment_pointer((0, 0));
            if expect_equipment {
                assert_eq!(pointer, class.equipment_pointer((w as i32 - 1, h as i32 - 1)));
                assert_eq!(pointer.1, -1);
            } else {
                assert_eq!(pointer, (0, 0));
            }
            assert_eq!(class.stash_visible(), expect_stash);
            assert_eq!(scene::classify(&frame, class), Scene::Equipment);
            let mut locator = affix_card::CardLocator::default();
            let cards = locator.find::<true>(frame.pixels, (w, h), 0).expect("should locate controller tooltip cards");
            assert!(cards.equipped.is_some(), "should locate both comparison cards in controller mode");
        }
    }

    #[test]
    fn either_equipment_column_alone_can_enable_scanning() {
        for bytes in [
            include_bytes!("../../../test/fixtures/controller-inventory.jpg").as_slice(),
            include_bytes!("../../../test/fixtures/controller-stash.jpg").as_slice(),
        ] {
            let mut image = image::load_from_memory(bytes).unwrap().into_rgba8();
            for pixel in image.pixels_mut() { pixel.0.swap(0, 2); }
            let (w, h) = (image.width() as usize, image.height() as usize);
            // Blank everything except one column, including the red page controls.
            for (near, far) in [(0.30, 0.49), (0.0, 0.12)] {
                let mut pixels = vec![0; w * h * 4];
                for y in h / 16..h * 2 / 3 {
                    let start = (y * w + w - (h as f32 * far) as usize) * 4;
                    let end = (y * w + w - (h as f32 * near) as usize) * 4;
                    pixels[start..end].copy_from_slice(&image.as_raw()[start..end]);
                }
                let class = ClassFrame::new(&pixels, w, h).unwrap();
                assert!(class.gear_column_visible());
                let frame = paragon::Frame { pixels: &pixels, width: w, height: h };
                assert_eq!(scene::classify(&frame, class), Scene::Equipment);
            }
        }
    }

    #[test]
    fn draw_position_is_checked_on_a_pause_or_release() {
        let now = Instant::now();
        let mut drag = DragSettle::default();
        drag.update((20, 30), true, now);
        assert!(!drag.ready(now + Duration::from_secs(1)));

        drag.update((100, 120), true, now + Duration::from_millis(10));
        assert!(!drag.ready(now + Duration::from_millis(50)));
        assert!(drag.ready(now + Duration::from_millis(75)));

        drag.update((102, 124), false, now + Duration::from_millis(80));
        assert!(!drag.ready(now + Duration::from_millis(119)));
        assert!(drag.ready(now + Duration::from_millis(120)));
    }
}

fn markers_moved(old: MatchResult, new: MatchResult, width: usize, height: usize) -> bool {
    if old.locked != new.locked || old.view != new.view || old.clip_rect != new.clip_rect {
        return true;
    }
    if !new.locked {
        return false;
    }

    let ratio = new.scale / old.scale;
    let dx = new.tx - old.tx * ratio;
    let dy = new.ty - old.ty * ratio;
    let right = dx + (ratio - 1.0) * width as f32;
    let bottom = dy + (ratio - 1.0) * height as f32;
    dx.abs().max(dy.abs()).max(right.abs()).max(bottom.abs()) >= 0.65
}

#[derive(Default)]
struct DragSettle {
    cursor: Option<(i32, i32)>,
    pressed: bool,
    check_at: Option<Instant>,
}

impl DragSettle {
    fn update(&mut self, cursor: (i32, i32), pressed: bool, now: Instant) {
        if self.pressed && self.cursor != Some(cursor) {
            self.check_at = Some(now + Duration::from_millis(65));
        }
        if self.pressed && !pressed && self.check_at.is_some() {
            self.check_at = Some(now + Duration::from_millis(40));
        }
        self.cursor = Some(cursor);
        self.pressed = pressed;
    }

    fn ready(&self, now: Instant) -> bool {
        self.check_at.is_some_and(|deadline| now >= deadline)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = RoInitialize(RO_INIT_SINGLETHREADED);
    }

    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--prepare-hellwyrm-index") {
        let dir = args.get(2).ok_or("missing atlas directory")?;
        hellwyrm::precompute(Path::new(dir))?;
        return Ok(());
    }
    // A retired diagnostic command must never start a live overlay.
    if args.iter().any(|arg| arg == "--verify") {
        return Err("--verify 已退役，请在 src/overlay 运行 cargo test --release -- matcher::tests".into());
    }
    let data_dir = find_data_dir();
    let desktop_dir = args
        .iter()
        .position(|arg| arg == "--desktop")
        .and_then(|pos| args.get(pos + 1))
        .map(PathBuf::from);
    if let Some(home) = desktop_dir.as_deref().and_then(Path::parent) {
        telemetry::configure_desktop(home);
    }
    telemetry::event(Level::Info, "overlay_start", "Recognition engine started");
    let result = run_overlay(&args, &data_dir, desktop_dir);
    if let Err(error) = &result {
        telemetry::event(Level::Error, "overlay_failed", error);
    }
    telemetry::event(Level::Info, "overlay_exit", "Recognition engine stopped");
    telemetry::flush();
    result
}

fn run_overlay(
    args: &[String],
    data_dir: &Path,
    desktop_dir: Option<PathBuf>,
) -> Result<(), Box<dyn std::error::Error>> {
    let assets = data_dir.join("assets");
    let force_gdi = args.iter().any(|a| a == "--gdi");
    let hub_dir = desktop_dir
        .as_deref()
        .and_then(Path::parent)
        .map(|path| path.join("hubs"))
        .unwrap_or_else(|| assets.clone());
    let map_dir = desktop_dir.as_deref().and_then(Path::parent).map(Path::to_owned);
    let mut desktop = desktop_dir.clone().map(DesktopSession::new);
    // The desktop writes its selection before spawning the overlay.
    let (build, mut selection_key, mut revision, initial_variant, visible, style) =
        if let Some(session) = desktop.as_mut() {
            let selected = session.poll().ok_or("无法读取桌面端选择的配装")?;
            selected.build.validate_selection(selected.variant)?;
            (selected.build, selected.build_key, selected.revision, selected.variant,
             selected.visible, selected.affix_style)
        } else {
            let path = args.windows(2).find(|pair| pair[0] == "--build")
                .ok_or("请从桌面端选择攻略，或通过 --build 指定配装文件")?;
            (BuildData::load(Path::new(&path[1]))?, String::from("standalone"),
             0, 0, true, affix::AffixStyle::default())
        };
    let mut build = Arc::new(build.with_item_power().with_class_hints().with_skill_plans());
    let mut matcher = load_skill_matcher(&assets, &hub_dir, &build);
    let mut skill_search = skill_search::SkillSearch::new()?;
    let mut capturer = ScreenCapturer::new(force_gdi);
    let (sw, sh) = primary_screen_size();
    let variant_names = build.variants.iter().map(|v| v.name.clone()).collect();
    let mut rim_dumper = args
        .iter()
        .position(|arg| arg == "--rim-dump")
        .and_then(|pos| args.get(pos + 1))
        .map(PathBuf::from)
        // The desktop panel starts the engine itself, so it cannot pass a flag.
        .or_else(|| std::env::var_os("D4_RIM_DUMP").map(PathBuf::from))
        .and_then(|dir| RimDumper::new(&dir).ok());
    let mut overlay = Direct2DOverlay::new(sw as i32, sh as i32, variant_names)?;
    if let Some(dir) = map_dir.as_deref() {
        overlay.hellwyrm.set_options(telemetry::desktop_settings().hellwyrm);
        if let Err(e) = overlay.hellwyrm.start(dir, data_dir) {
            telemetry::event(Level::Warn, "hellwyrm_unavailable", e);
        }
    }
    overlay.variant_idx = initial_variant;
    overlay.visible = visible;
    overlay.affix_style = style;

    let mut frame_bgra = Vec::new();
    let mut current = MatchResult::idle(0.0);
    let mut presented: Option<(WindowTarget, MatchResult, bool)> = None;
    let mut presentation = Presentation::default();
    let mut presented_feedback = feedback::Feedback::default();
    let mut active_target: Option<WindowTarget> = None;
    let mut need_redraw = false;
    let mut last_hud_tick = Instant::now();
    let mut capture_pace = CapturePace::default();
    let mut capture_failed = false;
    let mut was_dragging = false;
    let mut drag_settle = DragSettle::default();
    let mut equipment_pointer: Option<(i32, i32)> = None;
    let mut frame_ready = false;
    let mut selection_error = None;
    let mut paragon_view = None;
    let mut expertise_view = None;
    let mut warplan_view: Option<warplan::WarplanView> = None;
    let mut warplan_departure = None;
    let mut warplan_trace = warplan_trace::Trace::open();
    let mut has_guidance = build.has_guidance(&build.variants[initial_variant]);
    let mut recipes = temper::Plan::new(&build, &build.variants[initial_variant]);
    let mut temper = None;
    let mut shard_plan = soul_shards::Plan::new(&build, initial_variant);
    let mut shards = None;
    let mut mercenary_plan = mercenary_panel::Plan::new(&build, initial_variant);
    let mut mercenary = None;
    overlay.talisman_plan = talisman::Plan::new(&build, initial_variant).map(Arc::new);
    let mut talisman = None;
    let (mut assignment, mut arsenal) = (None, None);
    let mut assignment_reader = skill_progress::assignment::Reader::default();
    let mut class_tracker = ClassTracker::default();
    let mut scene_tracker = SceneTracker::default();
    let mut mode = WorkMode::Idle;
    let mut last_state = None;
    let mut affix_trace = affix_trace::AffixTrace::open();
    let mut card_bench = card_bench::Bench::open();
    let mut paragon_guide = paragon::ParagonGuide::new(data_dir);
    paragon_guide.enable_background(build.clone(), overlay.variant_idx)?;
    let mut affix_scanner = affix::AffixScanner::new(data_dir, affix_trace.is_some());
    affix_scanner.set_build(&build, build.core_affixes.clone());
    affix_scanner.select_sockets(&build, overlay.variant_idx);
    let mut traced_scans = 0;
    let mut affix_help_until = None;
    let mut boss_poll = None;

    loop {
        let mut reset_context = false;
        if let Some(Selection {
            revision: next,
            build_key,
            build: selected,
            variant,
            visible,
            affix_style,
        }) = desktop.as_mut().and_then(DesktopSession::poll)
        {
            revision = next;
            skill_search.reset();
            paragon_guide.invalidate_background();
            capture_pace.wake();
            selection_error = None;
            let core = selected.core_affixes.clone();
            if let Err(error) = selected.validate_selection(variant) {
                selection_error = Some(error.to_owned());
                overlay.visible = false;
                reset_context = true;
                need_redraw = true;
            } else if selection_key != build_key || selected.class_name != build.class_name
                || selected.bd != build.bd
                || selected.source.as_ref().map(|s| &s.revision) != build.source.as_ref().map(|s| &s.revision) {
                reset_context = true;
                matcher = load_skill_matcher(&assets, &hub_dir, &selected);
                build = Arc::new(selected.with_item_power().with_class_hints().with_skill_plans());
                selection_key = build_key.clone();
                overlay.set_variants(build.variants.iter().map(|v| v.name.clone()).collect());
            }
            if selection_error.is_none() && variant < build.variants.len() {
                reset_context |= overlay.variant_idx != variant;
                overlay.variant_idx = variant;
                overlay.visible = visible;
                affix_scanner.set_build(&build, core);
                overlay.affix_style = affix_style;
                overlay.affix_details = false;
                affix_scanner.select_sockets(&build, variant);
                affix_help_until = None;
                need_redraw = true;
            }
        }

        if desktop.as_ref().is_some_and(|d| d.stopping) { break; }
        let second = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default().as_secs() as i64;
        if let Some(session) = desktop.as_ref().filter(|_| boss_poll != Some(second)) {
            boss_poll = Some(second);
            let notice = session.boss_notice(second);
            if overlay.boss_notice != notice {
                overlay.boss_notice = notice;
                need_redraw = true;
            }
        }
        if desktop.as_ref().is_some_and(|d| d.read_failed) && selection_error.is_none() {
            selection_error = Some("无法读取最新配装，已暂停高亮".to_owned());
            reset_context = true;
        }
        let settings = telemetry::desktop_settings();
        let map_options_changed = overlay.hellwyrm.set_options(settings.hellwyrm);
        need_redraw |= map_options_changed;
        if overlay.set_always_show_details(desktop.is_some() && settings.always_show_details) {
            need_redraw = true;
            affix_help_until = None;
        }
        let prior_variant = overlay.variant_idx;
        let cards = affix_scanner.views();
        let primary = cards[0].or(cards[1]);
        let has_details = mode == WorkMode::Equipment && cards[0].is_some();
        let event = match overlay.poll_events(has_details, primary.is_some_and(|v| v.choices.len() > 1)) {
            OverlayEvent::AffixHelp if mode != WorkMode::Equipment => OverlayEvent::None,
            event => event,
        };
        match event {
            OverlayEvent::Quit => break,
            OverlayEvent::Changed | OverlayEvent::AffixHelp => need_redraw = true,
            OverlayEvent::CycleComparison => need_redraw |= affix_scanner.cycle_comparison(),
            OverlayEvent::None => {}
        }
        if matches!(event, OverlayEvent::Changed | OverlayEvent::AffixHelp) {
            skill_search.reset();
            paragon_guide.invalidate_background();
            capture_pace.wake();
        }
        if selection_error.is_some() {
            overlay.visible = false;
        }
        if prior_variant != overlay.variant_idx {
            reset_context = true;
            affix_scanner.select_sockets(&build, overlay.variant_idx);
        }
        paragon_guide.set_context(&build, overlay.variant_idx);
        let variant = &build.variants[overlay.variant_idx];
        let has_affix_targets = !variant.gear_affixes.is_empty();
        if reset_context {
            has_guidance = build.has_guidance(variant);
            recipes = temper::Plan::new(&build, variant);
            shard_plan = soul_shards::Plan::new(&build, overlay.variant_idx);
            mercenary_plan = mercenary_panel::Plan::new(&build, overlay.variant_idx);
            overlay.talisman_plan = talisman::Plan::new(&build, overlay.variant_idx).map(Arc::new);
        }
        if !has_guidance && shard_plan.is_none() && mercenary_plan.is_none() && overlay.talisman_plan.is_none()
            && !skill_progress::assignment::available(variant)
        {
            overlay.visible = false;
        }

        let foreground = get_foreground_diablo();
        let reattach = std::mem::take(&mut presentation.reattach);
        if reattach {
            capturer.detach();
        }
        let surface_changed = update_foreground(&mut active_target, foreground) || reattach;
        if surface_changed {
            class_tracker.interrupt_sampling();
        }
        if reset_context || surface_changed {
            if let Some(trace) = &mut affix_trace { trace.end_hover(); }
            overlay.set_window_active(false);
            if let Some(trace) = &mut warplan_trace { trace.hide(); }
            if let Some(matcher) = &mut matcher { matcher.reset(); }
            current = MatchResult::idle(0.0);
            presented = None;
            presented_feedback = feedback::Feedback::default();
            skill_search.reset();
            capture_pace.wake();
            was_dragging = false;
            drag_settle = DragSettle::default();
            equipment_pointer = None;
            frame_ready = false;
            overlay.hellwyrm.clear();
            paragon_view = None;
            expertise_view = None;
            shards = None;
            mercenary = None;
            talisman = None;
            (assignment, arsenal) = (None, None);
            assignment_reader = Default::default();
            warplan_view = None;
            warplan_departure = None;
            paragon_guide.clear();
            scene_tracker = SceneTracker::default();
            mode = WorkMode::Idle;
            affix_scanner.clear();
            affix_help_until = None;
            overlay.affix_details = false;
        }
        let Some(target) = foreground else {
            if surface_changed { capturer.detach(); }
            note_state(&mut last_state, OverlayState::WaitingGame);
            if let Some(desktop) = &mut desktop {
                desktop.publish(DesktopStatus {
                    revision,
                    bd: build.bd.clone(),
                    variant: overlay.variant_idx,
                    visible: overlay.visible,
                    state: OverlayState::WaitingGame,
                    error: selection_error.clone(),
                    game_class: class_tracker.confirmed().map(|class| class.id()),
                    reset_character: false,
                    affix_issue: affix_scanner.issue().filter(|_| has_affix_targets)
                        .map(affix::AffixIssue::message),
                });
            }
            telemetry::count("waiting_game_tick");
            thread::sleep(Duration::from_millis(60));
            continue;
        };

        capturer.attach_window(target);

        let (x, y, pressed) = get_mouse_state();
        let (x, y) = target.local_pointer(x, y);
        let button_changed = pressed != drag_settle.pressed;
        if mode == WorkMode::Warplan && button_changed && pressed {
            if let Some(trace) = &mut warplan_trace { trace.press(); }
            if let Some(view) = warplan_view.as_ref().filter(|v| v.leaving(x, y, target.width, target.height)) {
                warplan_departure = Some((view.branch.clone(), Instant::now() + Duration::from_millis(200)));
                warplan_view = None;
                need_redraw = true;
                if let Some(trace) = &mut warplan_trace { trace.hide(); }
            }
        }
        let moved_during_drag = (pressed || drag_settle.pressed)
            && (button_changed || drag_settle.cursor != Some((x, y)));
        let now = Instant::now();
        if mode == WorkMode::Warplan && drag_settle.cursor != Some((x, y)) {
            capture_pace.expedite_confirmation(now);
        }
        if mode == WorkMode::Idle && (moved_during_drag || overlay.map_wheel) && overlay.hellwyrm.drag() {
            if overlay.map_wheel { telemetry::count("hellwyrm_zoom_wake"); }
            if button_changed || overlay.map_wheel { capture_pace.wake(); }
            else { capture_pace.expedite_confirmation(now); }
        }
        drag_settle.update((x, y), pressed, now);
        if matches!(mode, WorkMode::Equipment | WorkMode::Talisman) {
            if button_changed || equipment_pointer.is_none_or(|(px, py)| x.abs_diff(px).max(y.abs_diff(py)) > 5) {
                equipment_pointer = Some((x, y));
                if (mode == WorkMode::Equipment && has_affix_targets) || talisman.is_some() {
                    capture_pace.equipment_hover(now);
                } else {
                    capture_pace.activity(now, CaptureScene::Equipment);
                }
            }
        } else if moved_during_drag {
            capture_pace.activity(now, mode.capture_scene());
            if mode == WorkMode::SkillCandidate {
                skill_search.reset();
            }
        }
        let sampled = capture_pace.ready(now);
        let (status, grab_timing) = if sampled {
            let grab_start = (affix_trace.is_some() || warplan_trace.is_some()).then(Instant::now);
            let _grab = telemetry::span(if mode == WorkMode::Idle {
                "capture_grab_idle"
            } else {
                "capture_grab_active"
            });
            let status = capturer.grab(&mut frame_bgra);
            let failed = matches!(status, CaptureStatus::Error);
            if failed && !capture_failed {
                telemetry::event(Level::Warn, "capture_failed", format_args!("{} capture failed", capturer.backend()));
            }
            capture_failed = failed;
            telemetry::count(match status {
                CaptureStatus::NewFrame => "capture_new",
                CaptureStatus::Unchanged => "capture_empty",
                CaptureStatus::Error => "capture_error",
            });
            (status, grab_start.map(|start| (start, Instant::now())))
        } else {
            let status = if capture_failed { CaptureStatus::Error } else { CaptureStatus::Unchanged };
            (status, None)
        };
        let cursor = (x as f32, y as f32);
        let dimensions_match = (target.width, target.height) == (capturer.width, capturer.height);
        let new_frame = matches!(status, CaptureStatus::NewFrame) && dimensions_match;
        if new_frame {
            frame_ready = true;
        }
        let frame = paragon::Frame {
            pixels: &frame_bgra,
            width: target.width,
            height: target.height,
        };
        let usable = frame_ready && dimensions_match && !matches!(status, CaptureStatus::Error);
        let previous_class = class_tracker.confirmed();
        if !usable || !overlay.visible {
            need_redraw |= overlay.hellwyrm.clear();
        }
        if !usable {
            scene_tracker = SceneTracker::default();
        } else if !new_frame && overlay.visible && overlay.hellwyrm.enabled() {
            // WGC may deliver no more pixels while the map stays stationary.
            if map_options_changed || matches!(event, OverlayEvent::Changed) {
                let class = ClassFrame::new(frame.pixels, frame.width, frame.height);
                let scene = class.map_or(Scene::Unknown, |c| scene::classify(&frame, c));
                let hud = scene == Scene::Idle && class.is_some_and(|c| c.hud_center().is_some());
                need_redraw |= overlay.hellwyrm.observe(&frame, scene, hud, now);
            } else {
                need_redraw |= overlay.hellwyrm.poll(&frame, now);
            }
        } else if new_frame {
            let class_frame = ClassFrame::new(frame.pixels, frame.width, frame.height);
            let observed = {
                let _page = telemetry::span("page_probe");
                class_frame.map_or(Scene::Unknown, |class| scene::classify(&frame, class))
            };
            scene_tracker.observe_frame(observed, class_frame);
            if overlay.visible && overlay.hellwyrm.enabled() {
                let _maps = telemetry::span("hellwyrm_map");
                let hud = observed == Scene::Idle && class_frame.is_some_and(|c| c.hud_center().is_some());
                need_redraw |= overlay.hellwyrm.observe(&frame, observed, hud, now);
            }
            if let Some(class) = class_frame {
                let _probe = telemetry::span("class_probe");
                class_tracker.update(
                    class,
                    Instant::now(),
                    scene_tracker.stable().ends_character(),
                );
                class_tracker.remember_panel(scene_tracker.actionable());
            }
        }
        let game_class = class_tracker.confirmed();
        let class_confirmed = game_class.is_some_and(|class| class.id() == build.class_name);
        let wrong_class = game_class.is_some() && !class_confirmed;
        if game_class != previous_class {
            skill_search.reset();
            need_redraw = true;
        }
        if wrong_class && current.locked {
            if let Some(matcher) = &mut matcher { matcher.reset(); }
            current = MatchResult::idle(0.0);
        }
        let mut paragon_redraw = false;
        paragon_guide.poll_background();
        if new_frame || need_redraw || !usable
            || (mode == WorkMode::Paragon && (button_changed || paragon_guide.needs_update()))
            || drag_settle.ready(Instant::now())
        {
            let active = usable && overlay.visible && !wrong_class && selection_error.is_none();
            let scene = if active { scene_tracker.actionable() } else { Scene::Idle };
            if matcher.as_mut().is_some_and(|m| update_skill_candidate(m, &mut current, scene, class_confirmed)) {
                skill_search.reset();
                need_redraw = true;
            }
            let next_mode = match scene {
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
                // Carry the selected gate across the board -> picker animation,
                // but never draw the old board or accept its background reply.
                _ if active && mode == WorkMode::Paragon && (scene_tracker.changing_board_view()
                    || (scene_tracker.obscured() && paragon_guide.fading(cursor))) => WorkMode::Paragon,
                Scene::Idle | Scene::CharacterSelection | Scene::Disconnected | Scene::Unknown => WorkMode::Idle,
            };
            if mode != next_mode {
                if mode == WorkMode::Assignment { assignment_reader = Default::default(); }
                if let Some(matcher) = &mut matcher { matcher.reset(); }
                current = MatchResult::idle(0.0);
                skill_search.reset();
                was_dragging = false;
                drag_settle = DragSettle::default();
                equipment_pointer = None;
                paragon_view = None;
                expertise_view = None;
                warplan_view = None;
                warplan_departure = None;
                paragon_guide.clear();
                affix_scanner.clear();
                affix_help_until = None;
                overlay.affix_details = false;
                // Replace old marks and the status together in the next submission.
                if let Some(trace) = &mut warplan_trace { trace.hide(); }
                mode = next_mode;
                capture_pace.wake();
                capture_pace.activity(now, mode.capture_scene());
                need_redraw = true;
            }
            if mode == WorkMode::Expertise {
                let _probe = telemetry::span("expertise_probe");
                let next = expertise::read(&frame, &build, overlay.variant_idx, game_class);
                if next != expertise_view {
                    expertise_view = next;
                    need_redraw = true;
                    capture_pace.activity(now, mode.capture_scene());
                }
            }
            if mode == WorkMode::Warplan {
                let _probe = telemetry::span("warplan_probe");
                let next = warplan::read(&frame, &build, variant);
                let transitioning = warplan_departure.as_ref().is_some_and(|(old, until)| {
                    now < *until && (next.branch.is_none() || *old == next.branch)
                });
                if !transitioning {
                    warplan_departure = None;
                    if warplan_view.as_ref().is_none_or(|last| !last.same_display(&next)) {
                        warplan_view = Some(next);
                        need_redraw = true;
                        capture_pace.activity(now, CaptureScene::Warplan);
                    }
                }
            }
            let views = if mode == WorkMode::Assignment {
                let _probe = telemetry::span("assignment_probe");
                assignment_reader.views(&frame, &build, overlay.variant_idx, game_class.map(|class| class.id()))
            } else { (None, None) };
            if (assignment, arsenal) != views {
                (assignment, arsenal) = views;
                need_redraw = true;
                if assignment.is_some() || arsenal.is_some() {
                    capture_pace.activity(now, mode.capture_scene());
                }
            }
            let wheel = if mode == WorkMode::Talisman {
                let _probe = telemetry::span("talisman_probe");
                overlay.talisman_plan.as_ref().and_then(|plan| plan.read(&frame))
            } else { None };
            if talisman != wheel {
                talisman = wheel;
                need_redraw = true;
                if talisman.is_some() { capture_pace.activity(now, mode.capture_scene()); }
            }
            let shard_view = if mode == WorkMode::SoulShards {
                let _probe = telemetry::span("soul_shards_probe");
                shard_plan.and_then(|plan| plan.read(&frame, game_class))
            } else { None };
            if shards != shard_view {
                shards = shard_view;
                need_redraw = true;
                capture_pace.activity(now, mode.capture_scene());
            }
            let roster = if mode == WorkMode::Mercenary {
                let _probe = telemetry::span("mercenary_probe");
                mercenary_plan.as_ref().and_then(|plan| plan.read(&frame))
            } else { None };
            if mercenary != roster {
                mercenary = roster;
                need_redraw = true;
                if mercenary.is_some() { capture_pace.activity(now, mode.capture_scene()); }
            }
            let rows = if mode == WorkMode::Temper { recipes.read(&frame) } else { None };
            if rows != temper {
                temper = rows;
                need_redraw = true;
                if temper.is_some() { capture_pace.activity(now, mode.capture_scene()); }
            }
            if mode == WorkMode::Paragon {
                paragon_guide.set_composited(overlay.composited_board());
                let next = match scene {
                    Scene::Paragon(field) => {
                        let _probe = telemetry::span("paragon_probe");
                        Some(paragon_guide.update(&frame, field, &build, variant, class_confirmed, cursor, pressed))
                    }
                    _ => {
                        paragon_guide.invalidate_background();
                        None
                    }
                };
                paragon_redraw = next != paragon_view;
                paragon_view = next;
                if new_frame && paragon_redraw {
                    capture_pace.activity(now, CaptureScene::Tree);
                }
            }
        }
        let scanning_affixes = mode == WorkMode::Equipment && has_affix_targets;
        let wheel_plan = overlay.talisman_plan.as_ref().filter(|_| talisman.is_some());
        let scanning_cards = scanning_affixes || wheel_plan.is_some();
        let pointer = (cursor.0 as i32, cursor.1 as i32);
        let item_pointer = if scanning_affixes {
            ClassFrame::new(&frame_bgra, target.width, target.height)
                .map_or(pointer, |class| class.equipment_pointer(pointer))
        } else {
            pointer
        };
        let had_affix = affix_scanner.views().iter().any(Option::is_some);
        let trace_hover = affix_trace.as_mut().and_then(|trace| {
            trace.observe_pointer(cursor, (target.width, target.height), scanning_cards, now)
        });
        let scans_before = affix_scanner.scans_started();
        let affix_changed = if let Some(plan) = wheel_plan {
            affix_scanner.update_talisman(
                &frame_bgra, (target.width, target.height), plan, cursor.0 as i32, new_frame, trace_hover,
            )
        } else if scanning_affixes {
            affix_scanner.set_inventory_y(item_pointer.1);
            affix_scanner.update(
                &frame_bgra, (target.width, target.height), &variant.gear_affixes,
                true, item_pointer.0, new_frame, trace_hover,
            )
        } else {
            false
        };
        if scanning_cards && new_frame {
            if scanning_affixes && affix_scanner.equipment_hover_empty()
                && capture_pace.recover_equipment_hover(now)
            {
                if let (Some(trace), Some(hover)) = (&mut affix_trace, trace_hover) {
                    trace.write(serde_json::json!({
                        "event":"hover_recovered",
                        "ms":now.saturating_duration_since(hover).as_secs_f64() * 1000.0
                    }));
                }
            }
            if let Some(ocr_ready) = capture_pace.equipment_hover_started()
                .and_then(|hover| affix_scanner.hovered_card_ocr_ready(hover))
            {
                capture_pace.observe_equipment_hover(now, ocr_ready);
            } else if affix_changed || affix_scanner.capture_activity(now) {
                capture_pace.equipment_scan_activity(now);
            }
        }
        if let Some(trace) = affix_trace.as_mut() {
            trace.capture(
                &frame_bgra, (target.width, target.height),
                cursor, grab_timing.filter(|_| new_frame),
                new_frame.then(|| capturer.trace_source_time()).flatten(),
                affix_scanner.take_frame_timing(),
            );
            if had_affix && affix_scanner.views().iter().all(Option::is_none) {
                trace.write(serde_json::json!({"event":"hidden"}));
            }
            let scans = affix_scanner.scans_started();
            if traced_scans != scans {
                traced_scans = scans;
                trace.dispatch(scans, Instant::now());
            }
            while let Some(completion) = affix_scanner.take_scan_trace() {
                trace.completion(completion);
            }
        }
        let affix_views = affix_scanner.views();
        let cards = if scanning_cards { affix_scanner.card_status() } else { Default::default() };
        if !scanning_affixes || cards != [affix::CardStatus::Absent; 2] {
            affix_help_until = None;
        } else if matches!(event, OverlayEvent::AffixHelp) {
            affix_help_until = Some(Instant::now() + Duration::from_secs(4));
        }
        let affix_issue = affix_scanner.issue().or_else(|| {
            affix_help_until
                .filter(|&until| Instant::now() < until)
                .map(|_| affix::AffixIssue::NoTooltip)
        }).filter(|_| scanning_affixes);
        let feedback = if scanning_affixes {
            feedback::Feedback {
                cards,
                bounds: affix_scanner.card_bounds(),
                hover_x: Some(item_pointer.0),
                body_edges: affix_scanner.body_edges,
                issue: affix_issue,
                ..Default::default()
            }
        } else {
            feedback::Feedback {
                temper, mercenary, talisman, assignment, arsenal, shards, cards,
                issue: wheel_plan.and_then(|_| affix_scanner.issue()),
                ..Default::default()
            }
        };
        let mut solved_frame = None;
        if let Some(matcher) = matcher.as_mut().filter(|_| usable && mode == WorkMode::SkillCandidate) {
            if new_frame {
                skill_search.observe(&frame_bgra, target.width, matcher.view_clip(target.width, target.height));
            }
            if let Some((matched, pixels)) = skill_search.poll(matcher, Instant::now()) {
                current = matched;
                solved_frame = Some(pixels);
            } else if new_frame && matcher.has_reference() {
                let _track = telemetry::span("skill_track");
                let tracked = matcher.track_bgra(
                    &frame_bgra, target.width, target.height, cursor,
                    pressed || was_dragging || drag_settle.check_at.is_some(),
                );
                if let Some(matched) = tracked {
                    if markers_moved(current, matched, target.width, target.height) {
                        capture_pace.activity(now, CaptureScene::Tree);
                    }
                    if !current.locked {
                        skill_search.recovered_tracking();
                    }
                    current = matched;
                } else if current.locked {
                    current = MatchResult::idle(0.0);
                    need_redraw = true;
                }
            }
            if new_frame {
                was_dragging = pressed;
            }
            // Capture can stop producing frames once the canvas is still.
            if drag_settle.ready(Instant::now()) {
                drag_settle.check_at = None;
                if current.locked {
                    skill_search.request_reanchor();
                }
            }
            let following_drag = pressed || drag_settle.check_at.is_some();
            skill_search.submit(
                matcher, &frame_bgra, target.width, target.height, cursor,
                following_drag, !current.locked, Instant::now(),
            );
        } else {
            if !dimensions_match || capture_failed {
                if let Some(matcher) = &mut matcher { matcher.reset(); }
                skill_search.reset();
                current = MatchResult::idle(0.0);
                frame_ready = false;
            }
            drag_settle.check_at = None;
        }
        // The bezel search needs the exact frame the pose was solved on.
        let overlay_frame: Option<&[u8]> = if frame_ready && dimensions_match {
            Some(solved_frame.as_deref().unwrap_or(&frame_bgra))
        } else {
            None
        };

        let hud_due = current.locked && last_hud_tick.elapsed() >= Duration::from_millis(250)
            || overlay.visible && overlay.boss_notice.is_some_and(|badge| badge.pulses())
                && last_hud_tick.elapsed() >= Duration::from_millis(65);
        // Refresh the held layer at submission, including ticks between game captures.
        if let Some(view) = paragon_view.as_mut().filter(|_| usable && overlay.visible) {
            let (latest, down) = if pressed {
                let (x, y, down) = get_mouse_state();
                let (x, y) = target.local_pointer(x, y);
                ((x as f32, y as f32), down)
            } else { (cursor, false) };
            paragon_redraw |= paragon_guide.refresh_display(view, latest, down);
        }
        let draw_start = (affix_trace.is_some() || warplan_trace.is_some()).then(Instant::now);
        let show = feedback::status_visible(scene_tracker.stable(), overlay.visible && usable);
        let guidance = warplan_departure.is_none()
            && (mode != WorkMode::Expertise || expertise_view.is_some())
            && feedback.visible_in(scene_tracker.actionable(), show, wrong_class);
        // A persistent status must never keep a previous scene's marks alive.
        let display = if guidance { current } else { MatchResult::idle(0.0) };
        let feedback = if guidance { feedback } else { feedback::Feedback::default() };
        let affix_views = if guidance { affix_views } else { [None, None] };
        need_redraw |= overlay.sync_affix_details(scanning_affixes && affix_views[0].is_some());
        need_redraw |= overlay.update_target_card(desktop_dir.as_deref(), revision, affix_views[0]);
        let testing = card_bench.is_some() && overlay.affix_details && affix_views[0].is_some();
        let bench_due = card_bench.as_mut().is_some_and(|b| b.due(testing && overlay.card_ready()));
        need_redraw |= bench_due || overlay.composition_retry_due();
        let changed = presented.is_none_or(|(pos, previous, had_guidance)| {
            pos != target || had_guidance != guidance
                || markers_moved(previous, display, target.width, target.height)
        });
        let dirty = show && (need_redraw || changed || hud_due || paragon_redraw || affix_changed
            || presented_feedback.cards != feedback.cards || presented_feedback.issue != feedback.issue
            || (overlay.affix_details && (presented_feedback.body_edges != feedback.body_edges
                || presented_feedback.expansion_right() != feedback.expansion_right()))
            || (overlay.affix_details && overlay.detail_panel.is_some_and(|p| feedback.overlaps(p))));
        if !show {
            overlay.set_window_active(false);
            presentation = Presentation::default();
            presented = None;
            need_redraw = false;
        }
        if dirty && presentation.ready(Instant::now()) {
            let _render = telemetry::span("render");
            let bench_started = testing.then(Instant::now);
            let submitted = overlay.render_if(
                &build, &display, target, overlay_frame,
                paragon_view.as_ref().filter(|_| guidance), warplan_view.as_ref().filter(|_| guidance),
                expertise_view.filter(|_| guidance), affix_views, feedback, game_class,
                || presentation.authorize(target, get_foreground_diablo()),
            );
            if std::mem::take(&mut presentation.cancelled) {
                // A target change is not a graphics failure. Never publish
                // feedback or a successful timing for this rejected frame.
                overlay.set_window_active(false);
                if let Some(trace) = &mut warplan_trace { trace.hide(); }
                presented = None;
                need_redraw = true;
                continue;
            }
            if let (Some(bench), Some(start)) = (&mut card_bench, bench_started) {
                let elapsed = start.elapsed();
                bench.record(elapsed, bench_due, submitted, &overlay, feedback, affix_views[1].is_some());
            }
            presentation.record(submitted, Instant::now());
            if submitted && overlay.hellwyrm.marks.visible() {
                telemetry::count(if overlay.composited_board() { "hellwyrm_gpu" } else { "hellwyrm_dc" });
                let marks = &overlay.hellwyrm.marks;
                telemetry::count(if marks.arrow.is_some() {
                    "hellwyrm_mini_arrow_presented"
                } else if marks.mini {
                    "hellwyrm_mini_points_presented"
                } else {
                    "hellwyrm_world_points_presented"
                });
            }
            if !submitted {
                overlay.set_window_active(false);
                if let Some(trace) = &mut warplan_trace { trace.hide(); }
                presented = None;
            } else if let (Some(trace), Some(view), Some(start)) =
                (&mut warplan_trace, &warplan_view, draw_start)
            {
                trace.submitted(view, overlay.variant_idx, grab_timing.filter(|_| new_frame), start);
            }
        }
        if dirty && presentation.retry_at.is_none() {
            presented = Some((target, display, guidance));
            presented_feedback = feedback;
            need_redraw = false;
            last_hud_tick = Instant::now();
            if let (Some(trace), Some(draw_start)) = (
                affix_trace.as_mut(), draw_start,
            ) {
                trace.present(affix_views, draw_start, last_hud_tick, working_set_mb());
                if let (Some(panel), [Some(_), None]) = (overlay.detail_panel, affix_views) {
                    trace.write(serde_json::json!({
                        "event": "single_detail", "panel": [panel.x, panel.y, panel.w, panel.h],
                        "overlap": feedback.overlaps(panel),
                    }));
                }
                if let (Some(panel), [Some(focus), Some(equipped)]) = (overlay.detail_panel, affix_views) {
                    // Opt-in diagnostic only. Never log the raw tooltip or item name.
                    let mut comparison = Vec::new();
                    focus.append_comparison(equipped, &mut comparison);
                    trace.write(serde_json::json!({
                        "event": "comparison", "panel": [panel.x, panel.y, panel.w, panel.h],
                        "overlap": feedback.overlaps(panel), "changes": comparison,
                    }));
                }
            }
            if let (Some(dumper), Some(pixels)) = (rim_dumper.as_mut(), overlay_frame) {
                dumper.maybe_dump(
                    pixels,
                    target.width,
                    target.height,
                    &current,
                    &overlay.rim_records,
                    Duration::from_millis(1500),
                );
            }
        }
        let state = if presentation.retry_at.is_some() {
            OverlayState::RenderError
        } else if wrong_class && show {
            OverlayState::ClassMismatch
        } else if let Some(view) = &paragon_view {
            if view.needs_class_confirmation {
                OverlayState::WaitingParagonClass
            } else if view.visible_marks(target.width as i32, target.height as i32).next().is_none() {
                OverlayState::WaitingParagon
            } else {
                OverlayState::ParagonLocked
            }
        } else if scanning_affixes {
            feedback.state()
        } else if current.locked {
            OverlayState::Locked
        } else if matches!(status, CaptureStatus::Error) {
            OverlayState::CaptureError
        } else {
            match mode {
                WorkMode::Idle => OverlayState::Idle,
                WorkMode::Temper if temper.is_some() => OverlayState::TemperCandidates,
                WorkMode::Temper => OverlayState::WaitingTemper,
                WorkMode::Equipment => OverlayState::WaitingEquipment,
                WorkMode::SkillCandidate if matcher.is_none() => OverlayState::TreeUnavailable,
                WorkMode::SkillCandidate => OverlayState::WaitingTree,
                WorkMode::Paragon => OverlayState::WaitingParagon,
                WorkMode::Expertise if expertise_view.is_some() => OverlayState::ExpertiseTarget,
                WorkMode::Expertise => OverlayState::WaitingExpertise,
                WorkMode::SoulShards if shards.is_some() => OverlayState::SoulShardTarget,
                WorkMode::SoulShards => OverlayState::WaitingSoulShards,
                WorkMode::Mercenary if mercenary.is_some() => OverlayState::MercenaryTargets,
                WorkMode::Mercenary => OverlayState::WaitingMercenary,
                WorkMode::Talisman if talisman.is_some() => OverlayState::TalismanTargets,
                WorkMode::Talisman => OverlayState::WaitingTalisman,
                WorkMode::Assignment if arsenal.is_some() => OverlayState::ArsenalTarget,
                WorkMode::Assignment if assignment.is_some() => OverlayState::AssignmentTargets,
                WorkMode::Assignment => OverlayState::WaitingAssignment,
                WorkMode::Warplan => warplan_view.as_ref().map_or(OverlayState::WaitingWarplan, warplan::WarplanView::state),
            }
        };
        note_state(&mut last_state, state);
        if let Some(desktop) = &mut desktop {
            desktop.publish(DesktopStatus {
                revision,
                bd: build.bd.clone(),
                variant: overlay.variant_idx,
                visible: overlay.visible,
                state,
                error: selection_error.clone(),
                game_class: game_class.map(|class| class.id()),
                reset_character: scene_tracker.stable().ends_character(),
                affix_issue: affix_issue.map(affix::AffixIssue::message),
            });
        }
        if sampled {
            capture_pace.sampled(now, status, mode.capture_scene());
            // One fresh comparison frame while focus OCR runs. Do not
            // extend the hover burst or enqueue an unconfirmed card.
            if scanning_affixes && affix_scanner.scans_started() != scans_before
                && affix_scanner.comparison_waiting_for_frame()
            {
                // Allow two 60 Hz frames for the comparison to settle.
                capture_pace.expedite(now, Duration::from_millis(34));
            }
            if mode == WorkMode::Idle && usable && overlay.visible {
                if let Some(interval) = overlay.hellwyrm.capture_interval(pressed) {
                    capture_pace.expedite(now, interval);
                }
            }
            if new_frame && scene_tracker.needs_confirmation() {
                capture_pace.expedite_confirmation(now);
            }
        }
        let wait = match status {
            CaptureStatus::Error => 8,
            _ if mode == WorkMode::Idle && overlay.hellwyrm.fast_poll() => 4,
            _ if mode == WorkMode::Idle => 16,
            CaptureStatus::Unchanged => 3,
            CaptureStatus::NewFrame if current.locked || paragon_view.is_some() => 1,
            CaptureStatus::NewFrame => 8,
        };
        if scanning_affixes {
            affix_scanner.wait_for_reply(Duration::from_millis(wait));
        } else {
            thread::sleep(Duration::from_millis(wait));
        }
    }

    Ok(())
}

fn note_state(last: &mut Option<OverlayState>, state: OverlayState) {
    if *last != Some(state) && telemetry::event(Level::Info, "overlay_state_changed", state.id()) {
        *last = Some(state);
    }
}
