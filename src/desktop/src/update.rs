use super::Action;
use std::os::windows::process::CommandExt;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tao::event_loop::EventLoopProxy;

pub const VERSION: &str = match option_env!("HONGHUD_VERSION") {
    Some(version) => version,
    None => concat!("v", env!("CARGO_PKG_VERSION")),
};
const STORE: &str = ".honghud-updates";
const BASE: &str = match option_env!("HONGHUD_UPDATE_BASE") {
    Some(s) => s,
    None => "https://brotherhong.com/updates",
};
const KEY: &str = match option_env!("HONGHUD_UPDATE_PUBLIC_KEY") {
    Some(s) => s,
    None => "",
};
pub fn configured() -> bool {
    !BASE.is_empty() && !KEY.is_empty()
}
pub fn installation(root: &Path) -> &Path {
    root.parent()
        .filter(|p| p.ends_with(STORE))
        .and_then(Path::parent)
        .unwrap_or(root)
}
pub fn forward(root: &Path) -> bool {
    if installation(root) != root {
        return false;
    }
    let store = root.join(STORE);
    let Ok(name) = fs::read_to_string(store.join("active")) else {
        return false;
    };
    if name.len() != 32 || !name.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    let next = store.join(name);
    Command::new(next.join("HongHUD-D4.exe"))
        .current_dir(next)
        .args(std::env::args_os().skip(1))
        .spawn()
        .is_ok()
}

pub fn start(root: PathBuf, home: PathBuf, install: bool, proxy: EventLoopProxy<Action>) {
    std::thread::spawn(move || {
        let result = (|| -> super::Result<()> {
            let cache = home.join("updates");
            fs::create_dir_all(&cache)?;
            let script = cache.join("update.ps1");
            fs::write(&script, include_bytes!("update.ps1"))?;
            let ps = PathBuf::from(std::env::var_os("SystemRoot").ok_or("缺少 Windows 目录")?)
                .join("System32/WindowsPowerShell/v1.0/powershell.exe");
            let mut child = Command::new(ps)
                .creation_flags(0x08000000)
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                ])
                .arg(script)
                .env("HUD_MODE", if install { "install" } else { "check" })
                .env("HUD_BASE", BASE)
                .env("HUD_KEY", KEY)
                .env("HUD_VERSION", VERSION)
                .env("HUD_ROOT", installation(&root))
                .env("HUD_CURRENT", &root)
                .env("HUD_CACHE", cache)
                .env("HUD_PARENT", std::process::id().to_string())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?;
            for line in BufReader::new(child.stdout.take().unwrap()).lines() {
                let status: serde_json::Value = serde_json::from_str(&line?)?;
                let _ = proxy.send_event(Action::Update(status));
            }
            if !child.wait()?.success() {
                return Err("更新失败，请检查网络或安装目录权限后重试。".into());
            }
            Ok(())
        })();
        if let Err(e) = result {
            let _ = proxy.send_event(Action::Update(
                serde_json::json!({"state":"error","message":e.to_string()}),
            ));
        }
    });
}
