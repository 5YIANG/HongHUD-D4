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
mod runtime;
use runtime::WorkMode;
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
use scene::Scene;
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

// Retrying every event-loop tick on device loss can starve the game. Hide
// immediately and only clear the error after a successful presentation.
#[derive(Default)]
struct Presentation {
    retry_at: Option<Instant>,
    failures: u8,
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
        if submitted {
            self.retry_at = None;
            self.failures = 0;
        } else {
            // Both backends failed. Keep the first retry quick, but avoid
            // re-painting a broken full-screen layer ten times per second.
            let delay = Duration::from_millis(100 << self.failures.min(3));
            self.retry_at = Some(now + delay);
            self.failures = self.failures.saturating_add(1);
        }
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
    fn persistent_draw_failures_back_off_and_success_restores_fast_retry() {
        let mut layer = Presentation::default();
        let mut now = Instant::now();
        for ms in [100, 200, 400, 800, 800, 800] {
            layer.record(false, now);
            now += Duration::from_millis(ms);
            assert!(!layer.ready(now - Duration::from_millis(1)));
            assert!(layer.ready(now));
        }
        layer.record(true, now);
        assert!(layer.ready(now));
        layer.record(false, now);
        assert!(layer.ready(now + Duration::from_millis(100)));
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
             selected.visible.unwrap_or(true), selected.affix_style)
        } else {
            let path = args.windows(2).find(|pair| pair[0] == "--build")
                .ok_or("请从桌面端选择攻略，或通过 --build 指定配装文件")?;
            (BuildData::load(Path::new(&path[1]))?, String::from("standalone"),
             0, 0, true, affix::AffixStyle::default())
        };
    let mut build = Arc::new(build.with_item_power().with_class_hints().with_skill_plans());
    let matcher = load_skill_matcher(&assets, &hub_dir, &build);
    let skill_search = skill_search::SkillSearch::new()?;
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
    overlay.visibility.request(visible);
    overlay.affix_style = style;

    let mut frame_bgra = Vec::new();
    let mut presented: Option<(WindowTarget, MatchResult, bool)> = None;
    let mut presentation = Presentation::default();
    let mut presented_feedback = feedback::Feedback::default();
    let mut active_target: Option<WindowTarget> = None;
    let mut need_redraw = false;
    let mut last_hud_tick = Instant::now();
    let mut capture_pace = CapturePace::default();
    let mut capture_failed = false;
    let mut selection_error = None;
    // Report rejected revisions to the desktop without marking them applied.
    let mut applied_revision = revision;
    let warplan_trace = warplan_trace::Trace::open();
    let mut plans = runtime::Plans::new(&build, initial_variant);
    let mut class_tracker = ClassTracker::default();
    let mut observations = runtime::schedule::Observations::default();
    let mut last_state = None;
    let mut affix_trace = affix_trace::AffixTrace::open();
    let mut card_bench = card_bench::Bench::open();
    let mut paragon_guide = paragon::ParagonGuide::new(data_dir);
    paragon_guide.enable_background(build.clone(), overlay.variant_idx)?;
    let mut affix_scanner = affix::AffixScanner::new(data_dir, affix_trace.is_some());
    affix_scanner.apply_selection(&build, overlay.variant_idx, build.core_affixes.clone(), true);
    let mut traced_scans = 0;
    let mut boss_poll = None;

    let mut page = runtime::Page::default();
    let mut jobs = runtime::Jobs {
        matcher, skills: skill_search, paragon: paragon_guide, cards: affix_scanner, warplan_trace,
    };

    loop {
        let was_visible = overlay.visibility.enabled();
        let mut reset_context = false;
        if let Some(mut update) = desktop.as_mut().and_then(DesktopSession::poll) {
            revision = update.revision;
            need_redraw = true;
            match update.prepare_update(&build, &selection_key, applied_revision, overlay.variant_idx) {
                Err(error) => {
                    selection_error = Some(error.to_owned());
                    reset_context = true;
                }
                Ok(changed) => {
                    let Selection { build: selected, build_key, variant, visible, affix_style, .. } = update;
                    let previous_revision = std::mem::replace(&mut applied_revision, revision);
                    reset_context = selection_error.take().is_some() || changed || overlay.variant_idx != variant;
                    let core = selected.core_affixes.clone();
                    if changed {
                        jobs.matcher = load_skill_matcher(&assets, &hub_dir, &selected);
                        build = Arc::new(selected.with_item_power().with_class_hints().with_skill_plans());
                        selection_key = build_key;
                        overlay.set_variants(build.variants.iter().map(|v| v.name.clone()).collect());
                    }
                    overlay.variant_idx = variant;
                    overlay.visibility.apply_selection(visible);
                    overlay.affix_style = affix_style;
                    if jobs.cards.apply_selection(&build, variant, core, reset_context) {
                        overlay.affix_details = false;
                        page.affix_help_until = None;
                        capture_pace.wake();
                    } else {
                        overlay.republish_target_cards(previous_revision, revision);
                    }
                }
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
            page.affix_help_until = None;
        }
        let prior_variant = overlay.variant_idx;
        let cards = jobs.cards.views();
        let primary = cards[0].or(cards[1]);
        let has_details = page.mode == WorkMode::Equipment && cards[0].is_some();
        let event = match overlay.poll_events(has_details, primary.is_some_and(|v| v.choices.len() > 1)) {
            OverlayEvent::AffixHelp if page.mode != WorkMode::Equipment => OverlayEvent::None,
            event => event,
        };
        match event {
            OverlayEvent::Quit => break,
            OverlayEvent::Changed | OverlayEvent::AffixHelp => need_redraw = true,
            OverlayEvent::CycleComparison => need_redraw |= jobs.cards.cycle_comparison(),
            OverlayEvent::None => {}
        }
        if matches!(event, OverlayEvent::Changed | OverlayEvent::AffixHelp) {
            jobs.skills.reset();
            jobs.paragon.invalidate_background();
            capture_pace.wake();
        }
        if prior_variant != overlay.variant_idx {
            reset_context = true;
            jobs.cards.select_sockets(&build, overlay.variant_idx);
        }
        jobs.paragon.set_context(&build, overlay.variant_idx);
        let variant = &build.variants[overlay.variant_idx];
        let has_affix_targets = !variant.gear_affixes.is_empty();
        if reset_context {
            plans = runtime::Plans::new(&build, overlay.variant_idx);
        }
        overlay.visibility.update(selection_error.is_none(), plans.has_targets);
        let visible = overlay.visibility.enabled();
        // Input events can coalesce (e.g. Alt comparison and F9). A visibility
        // change must still re-evaluate the mode before polling any card reply.
        need_redraw |= visible != was_visible;

        let foreground = get_foreground_diablo();
        let reattach = std::mem::take(&mut presentation.reattach);
        if reattach {
            capturer.detach();
        }
        let surface_changed = update_foreground(&mut active_target, foreground) || reattach;
        if surface_changed {
            presentation = Presentation::default();
            class_tracker.interrupt_sampling();
        }
        if reset_context || surface_changed {
            if let Some(trace) = &mut affix_trace { trace.end_hover(); }
            page.reset(runtime::Boundary::Session, &mut jobs, &mut overlay, &mut capture_pace);
            presented = None;
            presented_feedback = feedback::Feedback::default();
            observations.reset_context(surface_changed);
            need_redraw = true;
        }
        let Some(target) = foreground else {
            if surface_changed { capturer.detach(); }
            note_state(&mut last_state, OverlayState::WaitingGame);
            if let Some(desktop) = &mut desktop {
                desktop.publish(DesktopStatus {
                    revision,
                    bd: build.bd.clone(),
                    variant: overlay.variant_idx,
                    visible,
                    visibility_requested: overlay.visibility.requested(),
                    state: OverlayState::WaitingGame,
                    error: selection_error.clone(),
                    game_class: class_tracker.confirmed().map(|class| class.id()),
                    reset_character: false,
                    affix_issue: jobs.cards.issue().filter(|_| has_affix_targets)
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
        let button_changed = pressed != page.drag_settle.pressed;
        if page.mode == WorkMode::Warplan && button_changed && pressed {
            if let Some(trace) = &mut jobs.warplan_trace { trace.press(); }
            if let Some(view) = page.warplan_view.as_ref().filter(|v| v.leaving(x, y, target.width, target.height)) {
                page.warplan_departure = Some((view.branch.clone(), Instant::now() + Duration::from_millis(200)));
                page.warplan_view = None;
                need_redraw = true;
                if let Some(trace) = &mut jobs.warplan_trace { trace.hide(); }
            }
        }
        let moved_during_drag = (pressed || page.drag_settle.pressed)
            && (button_changed || page.drag_settle.cursor != Some((x, y)));
        let now = Instant::now();
        if page.mode == WorkMode::Warplan && page.drag_settle.cursor != Some((x, y)) {
            capture_pace.expedite_confirmation(now);
        }
        if page.mode == WorkMode::Idle && (moved_during_drag || overlay.map_wheel) && overlay.hellwyrm.drag() {
            if overlay.map_wheel { telemetry::count("hellwyrm_zoom_wake"); }
            if button_changed || overlay.map_wheel { capture_pace.wake(); }
            else { capture_pace.expedite_confirmation(now); }
        }
        page.drag_settle.update((x, y), pressed, now);
        if matches!(page.mode, WorkMode::Equipment | WorkMode::Talisman) {
            if button_changed || page.equipment_pointer.is_none_or(|(px, py)| x.abs_diff(px).max(y.abs_diff(py)) > 5) {
                page.equipment_pointer = Some((x, y));
                if (page.mode == WorkMode::Equipment && has_affix_targets) || page.panels.talisman.is_some() {
                    capture_pace.equipment_hover(now);
                } else {
                    capture_pace.activity(now, CaptureScene::Equipment);
                }
            }
        } else if moved_during_drag {
            capture_pace.activity(now, page.mode.capture_scene());
            if page.mode == WorkMode::SkillCandidate {
                jobs.skills.reset();
            }
        }
        let sampled = capture_pace.ready(now);
        let (status, grab_timing) = if sampled {
            let grab_start = (affix_trace.is_some() || jobs.warplan_trace.is_some()).then(Instant::now);
            let _grab = telemetry::span(if page.mode == WorkMode::Idle {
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
        let (new_frame, usable) = observations.capture(status, dimensions_match);
        let scene_tracker = &mut observations.scenes;
        let frame = paragon::Frame {
            pixels: &frame_bgra,
            width: target.width,
            height: target.height,
        };
        let previous_class = class_tracker.confirmed();
        if !usable || !visible {
            need_redraw |= overlay.hellwyrm.clear();
        }
        if usable && !new_frame && visible && overlay.hellwyrm.enabled() {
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
            if visible && overlay.hellwyrm.enabled() {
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
            jobs.skills.reset();
            need_redraw = true;
        }
        if wrong_class && page.current.locked {
            if let Some(matcher) = &mut jobs.matcher { matcher.reset(); }
            page.current = MatchResult::idle(0.0);
        }
        let mut paragon_redraw = false;
        jobs.paragon.poll_background();
        if new_frame || need_redraw || !usable
            || (page.mode == WorkMode::Paragon && (button_changed || jobs.paragon.needs_update()))
            || page.drag_settle.ready(Instant::now())
        {
            let active = usable && visible && !wrong_class && selection_error.is_none();
            let scene = if active { scene_tracker.actionable() } else { Scene::Idle };
            if jobs.matcher.as_mut().is_some_and(|m| update_skill_candidate(m, &mut page.current, scene, class_confirmed)) {
                jobs.skills.reset();
                need_redraw = true;
            }
            let next_mode = page.mode.next(scene_tracker, active, || jobs.paragon.fading(cursor));
            if page.mode != next_mode {
                page.reset(runtime::Boundary::Mode(next_mode, now), &mut jobs, &mut overlay, &mut capture_pace);
                need_redraw = true;
            }
            if let Scene::SkillTree(view) = scene {
                let drawer = skill_progress::drawer::bounds(&icon_rim::RimFrame {
                    pixels: frame.pixels, width: frame.width, height: frame.height,
                }, view);
                if page.skill_drawer != drawer {
                    // Do not draw a solved frame captured before the drawer moved.
                    jobs.skills.reset();
                    page.skill_drawer = drawer;
                    need_redraw = true;
                }
            }
            let had_wheel = page.panels.talisman.is_some();
            let panel = page.read_panel(&frame, &build, overlay.variant_idx, &plans, game_class, now);
            if had_wheel && page.panels.talisman.is_none() {
                jobs.cards.clear();
            }
            need_redraw |= panel.redraw;
            if panel.activity { capture_pace.activity(now, page.mode.capture_scene()); }
            if page.mode == WorkMode::Paragon {
                jobs.paragon.set_composited(overlay.composited_board());
                let next = match scene {
                    Scene::Paragon(field) => {
                        let _probe = telemetry::span("paragon_probe");
                        Some(jobs.paragon.update(&frame, field, &build, variant, class_confirmed, cursor, pressed))
                    }
                    _ => {
                        jobs.paragon.invalidate_background();
                        None
                    }
                };
                paragon_redraw = next != page.paragon_view;
                page.paragon_view = next;
                if new_frame && paragon_redraw {
                    capture_pace.activity(now, CaptureScene::Tree);
                }
            }
        }
        let card_task = runtime::schedule::CardTask::select(page.mode, &variant.gear_affixes,
            plans.talisman.as_ref().filter(|_| page.panels.talisman.is_some()));
        let scanning_affixes = matches!(card_task, runtime::schedule::CardTask::Equipment(_));
        let scanning_cards = !matches!(card_task, runtime::schedule::CardTask::Skip);
        let had_affix = affix_trace.is_some() && jobs.cards.views().iter().any(Option::is_some);
        let trace_hover = affix_trace.as_mut().and_then(|trace| {
            trace.observe_pointer(cursor, (target.width, target.height), scanning_cards, now)
        });
        let card_update = card_task.run(&mut jobs.cards, &frame, (x, y), new_frame, trace_hover, &mut capture_pace, now);
        if card_update.recovered {
            if let (Some(trace), Some(hover)) = (&mut affix_trace, trace_hover) {
                trace.write(serde_json::json!({
                    "event":"hover_recovered",
                    "ms":now.saturating_duration_since(hover).as_secs_f64() * 1000.0
                }));
            }
        }
        if let Some(trace) = affix_trace.as_mut() {
            trace.capture(
                &frame_bgra, (target.width, target.height),
                cursor, grab_timing.filter(|_| new_frame),
                new_frame.then(|| capturer.trace_source_time()).flatten(),
                jobs.cards.take_frame_timing(),
            );
            if had_affix && jobs.cards.views().iter().all(Option::is_none) {
                trace.write(serde_json::json!({"event":"hidden"}));
            }
            let scans = jobs.cards.scans_started();
            if traced_scans != scans {
                traced_scans = scans;
                trace.dispatch(scans, Instant::now());
            }
            while let Some(completion) = jobs.cards.take_scan_trace() {
                trace.completion(completion);
            }
        }
        let (readings, feedback, affix_issue) = page.feedback(&jobs.cards, scanning_cards,
            card_update.hover_x, matches!(event, OverlayEvent::AffixHelp), Instant::now());
        let mut solved_frame = None;
        if let Some(matcher) = jobs.matcher.as_mut().filter(|_| usable && page.mode == WorkMode::SkillCandidate) {
            if new_frame {
                jobs.skills.observe(&frame_bgra, target.width, matcher.view_clip(target.width, target.height));
            }
            if let Some((matched, pixels)) = jobs.skills.poll(matcher, Instant::now()) {
                page.current = matched;
                solved_frame = Some(pixels);
            } else if new_frame && matcher.has_reference() {
                let _track = telemetry::span("skill_track");
                let tracked = matcher.track_bgra(
                    &frame_bgra, target.width, target.height, cursor,
                    pressed || page.was_dragging || page.drag_settle.check_at.is_some(),
                );
                if let Some(matched) = tracked {
                    if markers_moved(page.current, matched, target.width, target.height) {
                        capture_pace.activity(now, CaptureScene::Tree);
                    }
                    if !page.current.locked {
                        jobs.skills.recovered_tracking();
                    }
                    page.current = matched;
                } else if page.current.locked {
                    page.current = MatchResult::idle(0.0);
                    need_redraw = true;
                }
            }
            if new_frame {
                page.was_dragging = pressed;
            }
            // Capture can stop producing frames once the canvas is still.
            if page.drag_settle.ready(Instant::now()) {
                page.drag_settle.check_at = None;
                if page.current.locked {
                    jobs.skills.request_reanchor();
                }
            }
            let following_drag = pressed || page.drag_settle.check_at.is_some();
            jobs.skills.submit(
                matcher, &frame_bgra, target.width, target.height, cursor,
                following_drag, !page.current.locked, Instant::now(),
            );
        } else {
            if !dimensions_match || capture_failed {
                if let Some(matcher) = &mut jobs.matcher { matcher.reset(); }
                jobs.skills.reset();
                page.current = MatchResult::idle(0.0);
            }
            page.drag_settle.check_at = None;
        }
        // The bezel search needs the exact frame the pose was solved on.
        let overlay_frame: Option<&[u8]> = if usable {
            Some(solved_frame.as_deref().unwrap_or(&frame_bgra))
        } else {
            None
        };

        let hud_due = page.current.locked && last_hud_tick.elapsed() >= Duration::from_millis(250)
            || visible && overlay.boss_notice.is_some_and(|badge| badge.pulses())
                && last_hud_tick.elapsed() >= Duration::from_millis(65);
        // Refresh the held layer at submission, including ticks between game captures.
        if let Some(view) = page.paragon_view.as_mut().filter(|_| usable && visible) {
            let (latest, down) = if pressed {
                let (x, y, down) = get_mouse_state();
                let (x, y) = target.local_pointer(x, y);
                ((x as f32, y as f32), down)
            } else { (cursor, false) };
            paragon_redraw |= jobs.paragon.refresh_display(view, latest, down);
        }
        let draw_start = (affix_trace.is_some() || jobs.warplan_trace.is_some()).then(Instant::now);
        let publication = runtime::Publication::compose(&page, &plans, scene_tracker,
            visible && usable, wrong_class, feedback, readings.views);
        let (show, guidance) = (publication.show, publication.guidance);
        let runtime::Display { pose: display, affixes: affix_views, feedback, .. } = publication.content;
        need_redraw |= overlay.sync_affix_details(scanning_affixes && affix_views[0].is_some());
        need_redraw |= overlay.update_target_card(desktop_dir.as_deref(), revision, affix_views[0]);
        let testing = card_bench.is_some() && overlay.affix_details && affix_views[0].is_some();
        let bench_due = card_bench.as_mut().is_some_and(|b| b.due(testing && overlay.card_ready()));
        need_redraw |= bench_due || overlay.composition_retry_due();
        let changed = presented.is_none_or(|(pos, previous, had_guidance)| {
            pos != target || had_guidance != guidance
                || markers_moved(previous, display, target.width, target.height)
        });
        let dirty = show && (need_redraw || changed || hud_due || paragon_redraw || card_update.changed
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
                &build, target, overlay_frame, &publication.content, game_class,
                || presentation.authorize(target, get_foreground_diablo()),
            );
            if std::mem::take(&mut presentation.cancelled) {
                // A target change is not a graphics failure. Never publish
                // feedback or a successful timing for this rejected frame.
                overlay.set_window_active(false);
                if let Some(trace) = &mut jobs.warplan_trace { trace.hide(); }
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
                if let Some(trace) = &mut jobs.warplan_trace { trace.hide(); }
                presented = None;
            } else if let (Some(trace), Some(view), Some(start)) =
                (&mut jobs.warplan_trace, &page.warplan_view, draw_start)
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
                    &page.current,
                    &overlay.rim_records,
                    Duration::from_millis(1500),
                );
            }
        }
        let state = publication.status(&page, presentation.retry_at.is_some(), wrong_class,
            scanning_affixes, status, jobs.matcher.is_some(), (target.width, target.height));
        note_state(&mut last_state, state);
        if let Some(desktop) = &mut desktop {
            desktop.publish(DesktopStatus {
                revision,
                bd: build.bd.clone(),
                variant: overlay.variant_idx,
                visible,
                visibility_requested: overlay.visibility.requested(),
                state,
                error: selection_error.clone(),
                game_class: game_class.map(|class| class.id()),
                reset_character: scene_tracker.stable().ends_character(),
                affix_issue: affix_issue.map(affix::AffixIssue::message),
            });
        }
        if sampled {
            let hints = runtime::schedule::CaptureHints {
                comparison_due: card_update.comparison_due,
                map_interval: if page.mode == WorkMode::Idle && usable && visible {
                    overlay.hellwyrm.capture_interval(pressed)
                } else { None },
                confirm_scene: new_frame && scene_tracker.needs_confirmation(),
            };
            hints.apply(&mut capture_pace, now, status, page.mode);
        }
        let wait = runtime::schedule::wait(page.mode, status,
            page.mode == WorkMode::Idle && overlay.hellwyrm.fast_poll(),
            page.current.locked || page.paragon_view.is_some());
        if scanning_affixes {
            jobs.cards.wait_for_reply(wait);
        } else {
            thread::sleep(wait);
        }
    }

    Ok(())
}

fn note_state(last: &mut Option<OverlayState>, state: OverlayState) {
    if *last != Some(state) && telemetry::event(Level::Info, "overlay_state_changed", state.id()) {
        *last = Some(state);
    }
}
