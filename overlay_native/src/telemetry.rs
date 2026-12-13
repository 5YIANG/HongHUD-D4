#[cfg(test)]
mod tests;

use crate::diagnostics_log::{self, RollingLog};
use crate::diagnostics_settings::{self, Settings};
pub use diagnostics_log::Level;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const PERIOD: Duration = Duration::from_secs(5);
const SETTINGS_POLL: Duration = Duration::from_millis(120);
static EXPORT: OnceLock<Option<Exporter>> = OnceLock::new();

enum Message {
    Sample(u32, &'static str, Option<u64>),
    Event(u32, serde_json::Value),
    Flush(SyncSender<()>),
}

// The high bits hold the generation (odd while recording). Keeping its drop
// counter in the same atomic prevents a queued producer from counting a drop
// against a later recording after an off/on transition.
struct Sampling(AtomicU64);

impl Sampling {
    const DROPS_MASK: u64 = u32::MAX as u64;

    fn generation(&self) -> u32 {
        (self.0.load(Ordering::Relaxed) >> 32) as u32
    }

    fn enabled_generation(&self) -> Option<u32> {
        let generation = self.generation();
        (generation & 1 != 0).then_some(generation)
    }

    fn switch(&self, generation: u32) {
        self.0.store(u64::from(generation) << 32, Ordering::Relaxed);
    }

    fn take_drops(&self) -> u64 {
        self.0.fetch_and(!Self::DROPS_MASK, Ordering::Relaxed) & Self::DROPS_MASK
    }

    fn drop_sample(&self, generation: u32) {
        let mut state = self.0.load(Ordering::Relaxed);
        while state >> 32 == u64::from(generation) && state & Self::DROPS_MASK != Self::DROPS_MASK {
            match self.0.compare_exchange_weak(
                state,
                state + 1,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(current) => state = current,
            }
        }
    }
}

struct Exporter {
    tx: SyncSender<Message>,
    sampling: Arc<Sampling>,
    always_show_details: Arc<AtomicBool>,
    last_event: Mutex<BTreeMap<&'static str, Instant>>,
}

struct Config {
    settings: Option<PathBuf>,
    has_override: bool,
    standalone: bool,
}

impl Config {
    fn read(&self) -> io::Result<Settings> {
        let result = self
            .settings
            .as_deref()
            .map_or_else(|| Ok(Settings::default()), Settings::read);
        if self.standalone
            && result.as_ref().is_err_and(|error| {
                matches!(
                    error.kind(),
                    io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
                )
            })
        {
            return Ok(Settings::default());
        }
        result
    }

    fn enabled(&self, settings: Settings) -> bool {
        self.standalone || settings.enabled(self.has_override)
    }

    fn limit(&self) -> io::Result<Option<usize>> {
        let settings = self.read()?;
        Ok(self.enabled(settings).then(|| settings.max_bytes()))
    }
}

impl Exporter {
    fn spawn(path: PathBuf, config: Config) -> io::Result<Self> {
        let initial = config.read();
        let generation = u32::from(
            initial
                .as_ref()
                .is_ok_and(|&settings| config.enabled(settings)),
        );
        let sampling = Arc::new(Sampling(AtomicU64::new(u64::from(generation) << 32)));
        let worker_sampling = sampling.clone();
        let always_show_details = Arc::new(AtomicBool::new(
            initial.as_ref().is_ok_and(|s| s.always_show_details),
        ));
        let worker_details = always_show_details.clone();
        let (tx, rx) = mpsc::sync_channel(2048);
        std::thread::Builder::new()
            .name("diagnostics-export".into())
            .spawn(move || {
                run(
                    RollingLog::new(path),
                    config,
                    initial.unwrap_or_default(),
                    rx,
                    &worker_sampling,
                    &worker_details,
                )
            })?;
        Ok(Self {
            tx,
            sampling,
            always_show_details,
            last_event: Mutex::default(),
        })
    }

    fn event(&self, level: Level, event: &'static str, message: impl Display) -> bool {
        let Some(generation) = self.sampling.enabled_generation() else {
            return false;
        };
        let interval = Duration::from_secs(match level {
            Level::Info => 1,
            Level::Warn | Level::Error => 30,
        });
        let mut recent = self.last_event.lock().unwrap();
        let now = Instant::now();
        if recent
            .get(event)
            .is_some_and(|last| now.duration_since(*last) < interval)
        {
            return false;
        }
        let record = diagnostics_log::record(level, event, &message.to_string());
        if self.tx.try_send(Message::Event(generation, record)).is_ok() {
            recent.insert(event, now);
            return true;
        }
        false
    }

    fn record(&self, generation: u32, name: &'static str, micros: Option<u64>) {
        if self.sampling.generation() == generation
            && matches!(
                self.tx.try_send(Message::Sample(generation, name, micros)),
                Err(TrySendError::Full(_))
            )
        {
            self.sampling.drop_sample(generation);
        }
    }

    fn flush(&self) {
        let (done, rx) = mpsc::sync_channel(1);
        if self.tx.try_send(Message::Flush(done)).is_ok() {
            let _ = rx.recv_timeout(Duration::from_millis(250));
        }
    }
}

fn run(
    mut log: RollingLog,
    config: Config,
    mut applied: Settings,
    rx: Receiver<Message>,
    sampling: &Sampling,
    always_show_details: &AtomicBool,
) {
    let mut next_settings = Instant::now();
    let mut window = Instant::now();
    let mut stages = BTreeMap::<_, Samples>::new();
    let mut generation = sampling.generation();
    loop {
        if config.settings.is_some() && Instant::now() >= next_settings {
            next_settings = Instant::now() + SETTINGS_POLL;
            if let Ok(settings) = config.read() {
                always_show_details.store(settings.always_show_details, Ordering::Relaxed);
                let enabled = config.enabled(settings);
                if enabled != (generation & 1 != 0) {
                    generation = generation.wrapping_add(1);
                    sampling.switch(generation);
                    stages.clear();
                    window = Instant::now();
                }
                if settings.max_mb != applied.max_mb
                    && log
                        .maintain(|| Ok(Some(config.read()?.max_bytes())))
                        .is_ok()
                {
                    applied = settings;
                }
            }
        }

        let enabled = generation & 1 != 0;
        let mut timeout = if enabled {
            PERIOD.saturating_sub(window.elapsed())
        } else {
            PERIOD
        };
        if config.settings.is_some() {
            timeout = timeout.min(next_settings.saturating_duration_since(Instant::now()));
        }
        let message = rx.recv_timeout(timeout);
        match &message {
            Ok(Message::Sample(session, name, micros)) if enabled && *session == generation => {
                let stage = stages.entry(*name).or_default();
                stage.count += 1;
                stage.times.extend(micros);
            }
            Ok(Message::Event(session, record)) if enabled && *session == generation => {
                let _ = log.write(record, || config.limit());
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            _ => {}
        }
        if enabled && (window.elapsed() >= PERIOD || matches!(message, Ok(Message::Flush(_)))) {
            write_window(
                &mut log,
                &config,
                &mut stages,
                window,
                sampling.take_drops(),
            );
            window = Instant::now();
        }
        if let Ok(Message::Flush(done)) = message {
            let _ = done.send(());
        }
    }
}

fn write_window(
    log: &mut RollingLog,
    config: &Config,
    stages: &mut BTreeMap<&'static str, Samples>,
    window: Instant,
    dropped: u64,
) {
    if dropped == 0 && stages.values().all(|stage| stage.count == 0) {
        return;
    }
    let summary = Window {
        kind: "perf",
        unix_ms: diagnostics_settings::unix_ms(),
        window_ms: window.elapsed().as_millis() as u64,
        dropped,
        stages: stages
            .iter_mut()
            .filter(|(_, stage)| stage.count != 0)
            .map(|(&name, samples)| (name, samples.summarize()))
            .collect(),
    };
    // A transient disk error should not disable future recording.
    let _ = log.write(&summary, || config.limit());
}

pub fn configure_desktop(home: &Path) {
    EXPORT.get_or_init(|| {
        let override_path = diagnostics_settings::environment_path();
        Exporter::spawn(
            diagnostics_settings::log_path(home, override_path.as_deref()),
            Config {
                settings: Some(home.join(diagnostics_settings::SETTINGS_FILE)),
                has_override: override_path.is_some(),
                standalone: false,
            },
        )
        .ok()
    });
}

pub(crate) fn always_show_details() -> bool {
    exporter().is_some_and(|e| e.always_show_details.load(Ordering::Relaxed))
}

fn exporter() -> Option<&'static Exporter> {
    EXPORT
        .get_or_init(|| {
            let path = diagnostics_settings::environment_path()?;
            let settings = std::env::var_os("LOCALAPPDATA").map(|home| {
                PathBuf::from(home)
                    .join("HongHUD-D4")
                    .join(diagnostics_settings::SETTINGS_FILE)
            });
            Exporter::spawn(
                path,
                Config {
                    settings,
                    has_override: true,
                    standalone: true,
                },
            )
            .ok()
        })
        .as_ref()
}

#[derive(Default)]
struct Samples {
    count: u64,
    times: Vec<u64>,
}

impl Samples {
    fn summarize(&mut self) -> Stage {
        self.times.sort_unstable();
        let percentile = |p: usize| {
            self.times
                .get((self.times.len() * p).div_ceil(100).saturating_sub(1))
                .copied()
        };
        let stats = Stage {
            count: std::mem::take(&mut self.count),
            p50_us: percentile(50),
            p95_us: percentile(95),
            max_us: self.times.last().copied(),
        };
        self.times.clear();
        stats
    }
}

#[derive(Serialize)]
struct Stage {
    count: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    p50_us: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    p95_us: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_us: Option<u64>,
}

#[derive(Serialize)]
struct Window {
    kind: &'static str,
    unix_ms: u64,
    window_ms: u64,
    dropped: u64,
    stages: BTreeMap<&'static str, Stage>,
}

pub fn count(name: &'static str) {
    let Some(exporter) = exporter() else {
        return;
    };
    if let Some(generation) = exporter.sampling.enabled_generation() {
        exporter.record(generation, name, None);
    }
}

pub fn event(level: Level, event: &'static str, message: impl Display) -> bool {
    exporter().is_some_and(|exporter| exporter.event(level, event, message))
}

pub struct SampleTime {
    started: Instant,
    generation: u32,
}

pub fn start() -> Option<SampleTime> {
    Some(SampleTime {
        generation: exporter()?.sampling.enabled_generation()?,
        started: Instant::now(),
    })
}

pub fn elapsed(name: &'static str, start: Option<SampleTime>) {
    let Some(start) = start else {
        return;
    };
    if let Some(exporter) = exporter() {
        exporter.record(
            start.generation,
            name,
            Some(start.started.elapsed().as_micros() as u64),
        );
    }
}

pub fn span(name: &'static str) -> Span {
    Span(name, start())
}

pub struct Span(&'static str, Option<SampleTime>);

impl Drop for Span {
    fn drop(&mut self) {
        elapsed(self.0, self.1.take());
    }
}

pub fn flush() {
    if let Some(exporter) = exporter() {
        exporter.flush();
    }
}
