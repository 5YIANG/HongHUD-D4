use super::*;
use serde_json::{json, Value};
use std::fs;
use std::sync::atomic::AtomicUsize;

const MIB: usize = 1024 * 1024;
const LINE_BYTES: usize = 32 * 1024;
const ONE_MIB: fn() -> io::Result<Option<usize>> = || Ok(Some(MIB));

fn desktop_exporter(path: PathBuf, settings: &Path, has_override: bool) -> Exporter {
    Exporter::spawn(
        path,
        Config {
            settings: Some(settings.to_owned()),
            has_override,
            standalone: false,
        },
    )
    .unwrap()
}

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let dir = std::env::temp_dir().join(format!(
                "honghud-perf-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("creating test directory: {error}"),
            }
        }
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn overlay_options_follow_desktop_settings_without_logging() {
    let dir = TestDir::new();
    let settings = dir.0.join("settings.json");
    let path = dir.0.join("perf.log");
    let save = |value: bool| {
        let doc = json!({"always_show_affix_details": value, "perf_telemetry": false,
            "hellwyrm_minimap": !value, "hellwyrm_world": value});
        fs::write(&settings, doc.to_string()).unwrap();
    };
    save(true);
    let exporter = desktop_exporter(path.clone(), &settings, false);
    assert!(exporter.settings.lock().unwrap().always_show_details);
    for expected in [false, true] {
        save(expected);
        let start = Instant::now();
        while exporter.settings.lock().unwrap().always_show_details != expected {
            assert!(start.elapsed() < Duration::from_secs(3));
            std::thread::sleep(Duration::from_millis(10));
        }
        let options = exporter.settings.lock().unwrap().hellwyrm;
        assert_eq!((options.minimap, options.world), (!expected, expected));
        assert!(exporter.sampling.enabled_generation().is_none());
        assert!(!path.exists());
    }
}

fn records(path: &Path) -> Vec<Value> {
    let text = fs::read_to_string(path).unwrap();
    assert!(text.ends_with('\n'));
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn sized_record(id: usize) -> Value {
    let mut record = json!({"id": format!("{id:03}"), "padding": ""});
    let overhead = serde_json::to_vec(&record).unwrap().len() + 1;
    record["padding"] = json!("x".repeat(LINE_BYTES - overhead));
    record
}

fn ids(path: &Path) -> Vec<usize> {
    records(path)
        .iter()
        .map(|record| record["id"].as_str().unwrap().parse().unwrap())
        .collect()
}

#[test]
fn rotates_before_exceeding_one_mib_and_keeps_complete_recent_lines() {
    let dir = TestDir::new();
    let path = dir.0.join("perf.jsonl");
    let mut log = RollingLog::new(path.clone());
    for id in 0..49 {
        log.write(&sized_record(id), ONE_MIB).unwrap();
        let len = fs::metadata(&path).unwrap().len();
        assert!(len <= MIB as u64);
        if id == 31 {
            assert_eq!(len, MIB as u64);
            assert_eq!(ids(&path), (0..32).collect::<Vec<_>>());
        } else if id == 32 {
            assert_eq!(ids(&path), (8..33).collect::<Vec<_>>());
        }
    }
    assert_eq!(ids(&path), (24..49).collect::<Vec<_>>());
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn repairs_invalid_lines_and_an_unterminated_tail_on_open() {
    let dir = TestDir::new();
    let path = dir.0.join("perf.jsonl");
    fs::write(&path, b"{\"id\":1}\r\n{\"id\":\n{\"id\":2}\n{\"id\":3}").unwrap();
    RollingLog::new(path.clone())
        .write(&json!({"id":4}), ONE_MIB)
        .unwrap();
    assert_eq!(
        fs::read(&path).unwrap(),
        b"{\"id\":1}\r\n{\"id\":2}\n{\"id\":4}\n"
    );
}

#[test]
fn trims_oversized_legacy_logs_and_skips_the_truncated_boundary_and_tail() {
    let dir = TestDir::new();
    let path = dir.0.join("perf.jsonl");
    let mut original = Vec::new();
    for id in 0..40 {
        serde_json::to_writer(&mut original, &sized_record(id)).unwrap();
        original.push(b'\n');
    }
    original.extend_from_slice(b"{\"partial\":");
    original.extend(std::iter::repeat_n(b'x', LINE_BYTES));
    fs::write(&path, original).unwrap();
    RollingLog::new(path.clone())
        .write(&sized_record(40), ONE_MIB)
        .unwrap();
    assert_eq!(ids(&path), (16..41).collect::<Vec<_>>());
    assert!(fs::metadata(&path).unwrap().len() < MIB as u64);
}

#[test]
fn failed_replacement_leaves_the_previous_file_and_can_be_retried() {
    let dir = TestDir::new();
    let path = dir.0.join("perf.jsonl");
    let pending = dir.0.join("perf.jsonl.pending");
    let mut log = RollingLog::new(path.clone());
    for id in 0..32 {
        log.write(&sized_record(id), ONE_MIB).unwrap();
    }
    fs::create_dir(&pending).unwrap();
    assert!(log.write(&sized_record(32), ONE_MIB).is_err());
    assert_eq!(ids(&path), (0..32).collect::<Vec<_>>());
    fs::remove_dir(&pending).unwrap();
    log.write(&sized_record(32), ONE_MIB).unwrap();
    assert_eq!(ids(&path), (8..33).collect::<Vec<_>>());
}

#[test]
fn shared_log_serializes_concurrent_appends_and_rotation() {
    let dir = TestDir::new();
    let path = dir.0.join("perf.jsonl");
    let mut log = RollingLog::new(path.clone());
    for id in 0..32 {
        log.write(&sized_record(id), ONE_MIB).unwrap();
    }

    let start = std::sync::Barrier::new(4);
    std::thread::scope(|threads| {
        for id in 32..36 {
            let path = path.clone();
            let start = &start;
            threads.spawn(move || {
                start.wait();
                RollingLog::new(path)
                    .write(&sized_record(id), ONE_MIB)
                    .unwrap();
            });
        }
    });
    let mut found = ids(&path);
    assert_eq!(found[..24], (8..32).collect::<Vec<_>>());
    found[24..].sort_unstable();
    assert_eq!(found[24..], [32, 33, 34, 35]);
    assert!(fs::metadata(&path).unwrap().len() <= MIB as u64);
}

#[test]
fn oversized_single_record_preserves_previous_output() {
    let dir = TestDir::new();
    let path = dir.0.join("perf.jsonl");
    let mut log = RollingLog::new(path.clone());
    log.write(&json!({"id":1}), ONE_MIB).unwrap();
    let error = log.write(&"x".repeat(MIB), ONE_MIB).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert_eq!(records(&path), [json!({"id":1})]);
}

fn set_settings(path: &Path, enabled: bool, max_mb: usize) {
    let pending = path.with_extension("pending");
    let data = json!({(diagnostics_settings::ENABLED_KEY): enabled, (diagnostics_settings::MAX_MB_KEY): max_mb});
    fs::write(&pending, serde_json::to_vec(&data).unwrap()).unwrap();
    fs::rename(pending, path).unwrap();
}

fn wait_for_generation(exporter: &Exporter, expected: u32) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while exporter.sampling.generation() != expected && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(exporter.sampling.generation(), expected);
}

#[test]
fn desktop_preference_overrides_the_environment_and_hot_switches_recording() {
    let dir = TestDir::new();
    let settings = dir.0.join(diagnostics_settings::SETTINGS_FILE);
    let path = dir.0.join("override.jsonl");
    set_settings(&settings, false, 2);
    let exporter = desktop_exporter(path.clone(), &settings, true);
    exporter.flush();
    assert_eq!(exporter.sampling.enabled_generation(), None);
    assert!(!path.exists());

    set_settings(&settings, true, 2);
    wait_for_generation(&exporter, 1);
    assert!(exporter.event(
        Level::Info,
        "overlay_start",
        "Engine started\nwith diagnostics",
    ));
    assert!(!exporter.event(Level::Info, "overlay_start", "Repeated event"));
    for micros in [10, 20, 30] {
        exporter.record(1, "timed", Some(micros));
    }
    exporter.record(1, "counted", None);
    exporter.flush();

    set_settings(&settings, false, 2);
    wait_for_generation(&exporter, 2);
    exporter.record(1, "after_disable", None);
    exporter.flush();
    assert_eq!(records(&path).len(), 2);

    set_settings(&settings, true, 2);
    wait_for_generation(&exporter, 3);
    exporter.record(1, "stale_span", Some(100));
    exporter.record(3, "after_enable", None);
    exporter.flush();

    let output = records(&path);
    assert_eq!(output.len(), 3);
    assert_eq!(output[0]["kind"], "log");
    assert_eq!(output[0]["level"], "info");
    assert_eq!(output[0]["event"], "overlay_start");
    assert_eq!(output[0]["message"], "Engine started\nwith diagnostics");
    assert_eq!(output[1]["kind"], "perf");
    assert!(output[1]["unix_ms"].as_u64().unwrap() > 0);
    assert!(output[1]["window_ms"].is_u64());
    assert_eq!(output[1]["dropped"], 0);
    assert_eq!(
        output[1]["stages"],
        json!({"counted":{"count":1}, "timed":{"count":3,"p50_us":20,"p95_us":30,"max_us":30}})
    );
    assert_eq!(output[2]["stages"], json!({"after_enable":{"count":1}}));
}

#[test]
fn configured_limit_shrinks_while_disabled_without_waiting_for_samples() {
    let dir = TestDir::new();
    let path = dir.0.join("diagnostics.jsonl");
    let settings = dir.0.join(diagnostics_settings::SETTINGS_FILE);
    set_settings(&settings, false, 5);
    let mut log = RollingLog::new(path.clone());
    for id in 0..140 {
        log.write(&sized_record(id), || Ok(Some(5 * MIB))).unwrap();
    }
    assert_eq!(fs::metadata(&path).unwrap().len(), 140 * LINE_BYTES as u64);
    let exporter = desktop_exporter(path.clone(), &settings, false);
    exporter.flush();
    set_settings(&settings, false, 2);
    let deadline = Instant::now() + Duration::from_secs(3);
    while fs::metadata(&path).unwrap().len() > 2 * MIB as u64 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(fs::metadata(&path).unwrap().len(), (3 * MIB / 2) as u64);
    assert_eq!(ids(&path), (92..140).collect::<Vec<_>>());
}

#[test]
fn legacy_override_summaries_gain_a_kind_on_open() {
    let dir = TestDir::new();
    let path = dir.0.join("override.jsonl");
    fs::write(
        &path,
        b"{\"unix_ms\":1,\"window_ms\":5000,\"dropped\":0,\"stages\":{}}\n",
    )
    .unwrap();
    let record = diagnostics_log::record(Level::Info, "desktop_start", "Started");
    RollingLog::new(path.clone())
        .write(&record, ONE_MIB)
        .unwrap();
    assert_eq!(
        records(&path),
        [
            json!({"kind":"perf", "unix_ms":1,"window_ms":5000,"dropped":0,"stages":{}}),
            record
        ]
    );
}

#[test]
fn unconfigured_desktop_falls_back_to_the_environment() {
    let dir = TestDir::new();
    let settings = dir.0.join(diagnostics_settings::SETTINGS_FILE);
    let default_path = diagnostics_settings::log_path(&dir.0, None);
    assert_eq!(default_path, dir.0.join("diagnostics.jsonl"));
    let default = desktop_exporter(default_path.clone(), &settings, false);
    default.flush();
    assert_eq!(default.sampling.enabled_generation(), None);
    assert!(!default_path.exists());

    let override_path = dir.0.join("override.jsonl");
    let path = diagnostics_settings::log_path(&dir.0, Some(&override_path));
    let inherited = desktop_exporter(path, &settings, true);
    wait_for_generation(&inherited, 1);
    inherited.record(1, "legacy", None);
    inherited.flush();
    assert_eq!(
        records(&override_path)[0]["stages"],
        json!({"legacy":{"count":1}})
    );
}

#[test]
fn standalone_override_uses_the_saved_limit_and_has_its_own_enablement() {
    let dir = TestDir::new();
    let settings = dir.0.join(diagnostics_settings::SETTINGS_FILE);
    let config = Config {
        settings: Some(settings.clone()),
        has_override: true,
        standalone: true,
    };
    set_settings(&settings, false, 1);
    assert_eq!(config.limit().unwrap(), Some(MIB));
    fs::write(settings, b"{").unwrap();
    assert_eq!(config.limit().unwrap(), Some(2 * MIB));
}
