use crate::diagnostics_log::{self, Level, RollingLog};
use crate::diagnostics_settings::{self, Settings, DETAILS_KEY, ENABLED_KEY, MAX_MB_KEY};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct Diagnostics {
    settings_path: PathBuf,
    log_path: PathBuf,
    has_override: bool,
    hellwyrm_available: bool,
    settings: Settings,
    log: RollingLog,
    last_error: BTreeMap<&'static str, Instant>,
}

impl Diagnostics {
    pub fn new(home: &Path, root: &Path, override_path: Option<&Path>) -> Self {
        let settings_path = home.join(diagnostics_settings::SETTINGS_FILE);
        // Relative overrides resolve against the same directory as the overlay's working directory.
        let log_path = root.join(diagnostics_settings::log_path(home, override_path));
        let settings = Settings::read(&settings_path).unwrap_or(Settings {
            preference: Some(false),
            ..Settings::default()
        });
        Self {
            settings_path,
            log: RollingLog::new(log_path.clone()),
            log_path,
            has_override: override_path.is_some(),
            hellwyrm_available: home.join("hellwyrm/zones.json").is_file()
                && home.join("hellwyrm/terrain.bin").is_file(),
            settings,
            last_error: BTreeMap::new(),
        }
    }

    fn enabled(&self) -> bool {
        self.settings.enabled(self.has_override)
    }

    pub fn record(&mut self, level: Level, event: &'static str, message: impl Display) {
        if !self.enabled() {
            return;
        }
        let now = Instant::now();
        if !matches!(level, Level::Info) {
            if self
                .last_error
                .get(event)
                .is_some_and(|last| now.duration_since(*last) < Duration::from_secs(30))
            {
                return;
            }
            self.last_error.insert(event, now);
        }
        let record = diagnostics_log::record(level, event, &message.to_string());
        let _ = self
            .log
            .write(&record, || Ok(Some(self.settings.max_bytes())));
    }

    pub fn panel_state(&self, error: Option<String>) -> Value {
        json!({"alwaysShowDetails":self.settings.always_show_details, "enabled":self.enabled(), "maxMb":self.settings.max_mb,
            "hellwyrmAvailable":self.hellwyrm_available,
            "hellwyrmMinimap":self.settings.hellwyrm.minimap, "hellwyrmWorld":self.settings.hellwyrm.world,
            "path":self.log_path.to_string_lossy(), "error":error})
    }

    pub fn update(&mut self, command: &Value) -> Option<String> {
        let next = match self.save(command) {
            Ok(next) => next,
            Err(error) => return Some(format!("无法保存设置（{error}）")),
        };
        let old_max = self.settings.max_mb;
        let was_enabled = self.enabled();
        self.settings = next;
        let enabled = self.enabled();
        let changed = old_max != next.max_mb || was_enabled != enabled;
        let max_bytes = next.max_bytes();
        let result = if changed && (was_enabled || enabled) {
            let mut record = diagnostics_log::record(
                Level::Info,
                "diagnostics_settings_changed",
                "Diagnostic logging settings changed",
            );
            record["enabled"] = json!(enabled);
            record["max_mb"] = json!(next.max_mb);
            self.log.write(&record, || Ok(Some(max_bytes)))
        } else if command.get(MAX_MB_KEY).is_some() && self.log_path.exists() {
            self.log.maintain(|| Ok(Some(max_bytes)))
        } else {
            Ok(())
        };
        result
            .err()
            .map(|error| format!("设置已保存，日志暂时无法更新（{error}）"))
    }

    fn save(&self, command: &Value) -> io::Result<Settings> {
        let enabled = command
            .get(ENABLED_KEY)
            .map(|value| {
                value
                    .as_bool()
                    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "无效的日志开关"))
            })
            .transpose()?;
        let max_mb = command
            .get(MAX_MB_KEY)
            .map(|value| {
                diagnostics_settings::valid_max_mb(value).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "无效的日志大小上限")
                })
            })
            .transpose()?;
        let mut document = match fs::read(&self.settings_path) {
            Ok(bytes) => serde_json::from_slice::<Value>(&bytes)
                .ok()
                .filter(Value::is_object)
                .unwrap_or_else(|| json!({})),
            Err(error) if error.kind() == io::ErrorKind::NotFound => json!({}),
            Err(error) => return Err(error),
        };
        for key in [diagnostics_settings::MINI_KEY, diagnostics_settings::WORLD_KEY] {
            if let Some(value) = command.get(key) {
                let checked = value.as_bool().ok_or_else(||
                    io::Error::new(io::ErrorKind::InvalidInput, "无效的蠕虫地图开关")
                )?;
                document[key] = json!(checked);
            }
        }
        if let Some(details) = command.get(DETAILS_KEY) {
            document[DETAILS_KEY] = json!(details.as_bool().ok_or_else(||
                io::Error::new(io::ErrorKind::InvalidInput, "无效的装备对照开关")
            )?);
        }
        if let Some(enabled) = enabled {
            document[ENABLED_KEY] = json!(enabled);
        }
        if let Some(max_mb) = max_mb {
            document[MAX_MB_KEY] = json!(max_mb);
        }
        crate::atomic(&self.settings_path, &document)?;
        Ok(Settings::from_document(&document))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_persist_independently_and_reject_invalid_limits() {
        let home = std::env::temp_dir().join(format!(
            "honghud-desktop-diagnostics-{}-{}",
            std::process::id(),
            diagnostics_settings::unix_ms()
        ));
        fs::create_dir(&home).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(home.clone());
        let settings = home.join(diagnostics_settings::SETTINGS_FILE);
        let override_path = home.join("custom.jsonl");
        let mut state = Diagnostics::new(&home, &home, Some(&override_path));
        assert_eq!(state.panel_state(None)["enabled"], true);
        assert_eq!(state.panel_state(None)["maxMb"], 2);
        assert_eq!(state.update(&json!({(MAX_MB_KEY): 5})), None);
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&settings).unwrap()).unwrap(),
            json!({(MAX_MB_KEY): 5})
        );
        assert_eq!(state.update(&json!({(ENABLED_KEY): false})), None);
        for bad in [
            json!(0),
            json!(3),
            json!(11),
            json!(-1),
            json!(1.5),
            json!("2"),
            json!(u64::MAX),
        ] {
            assert!(state.update(&json!({(MAX_MB_KEY): bad})).is_some());
        }
        assert_eq!(state.panel_state(None)["alwaysShowDetails"], false);
        assert_eq!(state.update(&json!({(DETAILS_KEY): true})), None);
        assert!(state.update(&json!({(DETAILS_KEY): "false"})).is_some());
        assert_eq!(state.panel_state(None)["hellwyrmMinimap"], true);
        assert_eq!(state.panel_state(None)["hellwyrmWorld"], true);
        assert_eq!(state.update(&json!({"hellwyrm_world":false})), None);
        assert_eq!(state.update(&json!({"hellwyrm_minimap":false})), None);
        assert_eq!(state.update(&json!({"hellwyrm_world":true})), None);
        assert!(state.update(&json!({"hellwyrm_minimap":true,"hellwyrm_world":1})).is_some());
        let reopened = Diagnostics::new(&home, &home, Some(&override_path));
        assert_eq!(reopened.panel_state(None)["hellwyrmMinimap"], false);
        assert_eq!(reopened.panel_state(None)["hellwyrmWorld"], true);
        assert_eq!(reopened.panel_state(None)["alwaysShowDetails"], true);
        assert_eq!(reopened.panel_state(None)["enabled"], false);
        assert_eq!(reopened.panel_state(None)["maxMb"], 5);
        let output = fs::read_to_string(override_path).unwrap();
        let events: Vec<Value> = output
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0]["max_mb"], 5);
        assert_eq!(events[1]["enabled"], false);
        assert_eq!(events[1]["kind"], "log");
        fs::write(
            &settings,
            r#"{"diagnostics_max_mb":999,"perf_telemetry":true}"#,
        )
        .unwrap();
        let reloaded = Diagnostics::new(&home, &home, None);
        assert_eq!(reloaded.panel_state(None)["maxMb"], 2);
        assert_eq!(reloaded.panel_state(None)["enabled"], true);
    }
}
