use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const SETTINGS_FILE: &str = "settings.json";
pub const DETAILS_KEY: &str = "always_show_affix_details";
pub const MINI_KEY: &str = "hellwyrm_minimap";
pub const WORLD_KEY: &str = "hellwyrm_world";
pub const ENABLED_KEY: &str = "perf_telemetry";
pub const MAX_MB_KEY: &str = "diagnostics_max_mb";
pub const DEFAULT_MAX_MB: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HellwyrmSettings {
    pub minimap: bool,
    pub world: bool,
}

impl Default for HellwyrmSettings {
    fn default() -> Self {
        Self { minimap: true, world: true }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub always_show_details: bool,
    pub hellwyrm: HellwyrmSettings,
    pub preference: Option<bool>,
    pub max_mb: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            always_show_details: true,
            hellwyrm: HellwyrmSettings::default(),
            preference: None,
            max_mb: DEFAULT_MAX_MB,
        }
    }
}

impl Settings {
    pub fn from_document(document: &Value) -> Self {
        Self {
            always_show_details: document[DETAILS_KEY].as_bool().unwrap_or(true),
            hellwyrm: HellwyrmSettings {
                minimap: document[MINI_KEY].as_bool().unwrap_or(true),
                world: document[WORLD_KEY].as_bool().unwrap_or(true),
            },
            preference: document[ENABLED_KEY].as_bool(),
            max_mb: valid_max_mb(&document[MAX_MB_KEY]).unwrap_or(DEFAULT_MAX_MB),
        }
    }

    pub fn read(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(bytes) => Ok(Self::from_document(&serde_json::from_slice(&bytes)?)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    pub fn enabled(self, has_override: bool) -> bool {
        self.preference.unwrap_or(has_override)
    }

    pub fn max_bytes(self) -> usize {
        self.max_mb * 1024 * 1024
    }
}

pub fn valid_max_mb(value: &Value) -> Option<usize> {
    match value.as_u64()? {
        mb @ (1 | 2 | 5 | 10) => Some(mb as usize),
        _ => None,
    }
}

#[cfg(test)]
#[test]
fn equipment_details_default_on_and_respect_an_explicit_opt_out() {
    use serde_json::json;
    assert!(Settings::default().always_show_details);
    assert!(Settings::from_document(&json!({"perf_telemetry": false})).always_show_details);
    for value in [false, true] {
        let saved = json!({(DETAILS_KEY): value});
        assert_eq!(Settings::from_document(&saved).always_show_details, value);
    }
}

pub fn environment_path() -> Option<PathBuf> {
    std::env::var_os("D4_PERF_LOG")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

pub fn log_path(home: &Path, override_path: Option<&Path>) -> PathBuf {
    override_path
        .map(Path::to_owned)
        .unwrap_or_else(|| home.join("diagnostics.jsonl"))
}

pub fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
