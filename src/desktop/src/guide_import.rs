use super::{build_cache, json, shelf, ui, Path, Result, Value, WebView};

pub fn preview(
    panel: &WebView,
    ticket: u64,
    b: &Value,
    index: Option<usize>,
    local: bool,
    refresh: bool,
) {
    ui(
        panel,
        &format!(
            "previewGuide({ticket},{b},{},{local},{refresh})",
            json!(index)
        ),
    );
}

// Never publish to the overlay, change the last active plan or replace a complete
// snapshot with a partial read when the user only wants to bookmark a guide.
pub fn favorite(home: &Path, b: &Value, index: usize, local: bool) -> Result<&'static str> {
    let id = b["bd"].as_str().ok_or("攻略编号无效")?;
    if b["variants"].get(index).is_none() {
        return Err("方案编号无效".into());
    }
    let protected = !local
        && !build_cache::complete(b)
        && shelf::open(home, id).is_some_and(|(old, _)| build_cache::complete(&old));
    if !local && !protected {
        let snapshot = serde_json::to_vec(&json!({"build":b,"variant":index}))?;
        shelf::save(home, b, index, &snapshot).map_err(|_| "保存失败，请检查存储空间和写入权限")?;
    }
    shelf::star(home, id, true).map_err(|_| "收藏失败，请检查攻略库写入权限")?;
    Ok(if protected {
        "读取不完整，已收藏本机完整版本"
    } else {
        "已加入收藏，当前配装保持不变"
    })
}

// Only called on an explicit click. WebView2's about:blank page cannot use
// navigator.clipboard. Copy the bounded UTF-16 text before releasing the handle.
pub fn clipboard_text() -> Option<String> {
    use windows::Win32::{
        Foundation::HGLOBAL,
        System::{
            DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard},
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
        },
    };
    unsafe {
        OpenClipboard(None).ok()?;
        let text = GetClipboardData(13 /* CF_UNICODETEXT */)
            .ok()
            .and_then(|handle| {
                let mem = HGLOBAL(handle.0);
                let len = (GlobalSize(mem) / 2).min(16385);
                let data = GlobalLock(mem).cast::<u16>();
                if data.is_null() {
                    return None;
                }
                let chars = std::slice::from_raw_parts(data, len);
                let value = chars
                    .iter()
                    .position(|&c| c == 0)
                    .map(|end| String::from_utf16_lossy(&chars[..end]));
                let _ = GlobalUnlock(mem);
                value
            });
        let _ = CloseClipboard();
        text
    }
}

pub fn match_plan(previous: &Value, index: usize, next: &Value) -> Option<usize> {
    let old = &previous["variants"][index];
    let plans = next["variants"].as_array()?;
    if matches!(previous["source"]["platform"].as_str(), Some("InfinityBuilds" | "Mobalytics"))
        && previous["source"]["platform"] == next["source"]["platform"]
    {
        if let Some(id) = old["source"]["variantId"].as_str().filter(|id| !id.is_empty()) {
            let mut matches = plans.iter().enumerate().filter(|(_, v)| v["source"]["variantId"] == id);
            let (i, _) = matches.next()?;
            return matches.next().is_none().then_some(i);
        }
    }
    let name = old["name"].as_str()?;
    if name.is_empty()
        || previous["variants"]
            .as_array()?
            .iter()
            .filter(|v| v["name"] == name)
            .count()
            != 1
    {
        return None;
    }
    let mut matching = plans.iter().enumerate().filter(|(_, v)| v["name"] == name);
    let (i, _) = matching.next()?;
    matching.next().is_none().then_some(i)
}

pub fn save_update(home: &Path, b: &Value, index: usize) -> Result<()> {
    let id = b["bd"].as_str().ok_or("无效攻略")?;
    let (old, _) = shelf::open(home, id).ok_or("原攻略已不可用")?;
    if !build_cache::complete(b) && build_cache::complete(&old) {
        return Err("本次读取不完整，已保留本机完整版本。".into());
    }
    let bytes = serde_json::to_vec(&json!({"build":b,"variant":index}))?;
    shelf::save(home, b, index, &bytes)?;
    Ok(())
}
