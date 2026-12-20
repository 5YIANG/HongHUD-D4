//! Local guide shelf. A small first line lets the panel list entries without
//! reading every skill tree. Only a validated snapshot may reach the overlay.
use super::{atomic_bytes, build_cache};
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
};

fn path(home: &Path, id: &str) -> io::Result<PathBuf> {
    if !build_cache::valid_id(id) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // Planner IDs are case sensitive, unlike most Windows file systems.
    let key: String = id.bytes().map(|b| format!("{b:02x}")).collect();
    Ok(home.join("guides").join(format!("{key}.guide")))
}

pub fn core_path(home: &Path, id: &str) -> io::Result<PathBuf> {
    Ok(path(home, id)?.with_extension("core"))
}

pub fn open(home: &Path, id: &str) -> Option<(Value, usize)> {
    let bytes = fs::read(path(home, id).ok()?).ok()?;
    let split = bytes.iter().position(|b| *b == b'\n')?;
    let (build, index) = build_cache::decode(home, &bytes[split + 1..])?;
    (build["bd"] == id).then_some((build, index))
}

pub fn save(home: &Path, build: &Value, index: usize, snapshot: &[u8]) -> io::Result<()> {
    let id = build["bd"].as_str().unwrap_or_default();
    let file = path(home, id)?;
    if let Some((old, _)) = open(home, id) {
        if !build_cache::complete(build) && build_cache::complete(&old) {
            return Ok(());
        }
        if !same_content(&old, build) {
            archive(&file)?;
        }
    }
    fs::create_dir_all(home.join("guides"))?;
    let mut bytes = serde_json::to_vec(&json!({
        "id":id, "title":build["title"], "class":build["class"],
        "season":build["source"]["season"], "variant":index,
        "url":build["source"]["url"], "platform":build["source"]["platform"],
        "name":build["variants"][index]["name"], "complete":build_cache::complete(build)
    }))?;
    bytes.push(b'\n');
    bytes.extend_from_slice(snapshot);
    // Freeze the legacy order before a selection rewrites the snapshot timestamp.
    if !home.join("guides/order.json").exists() {
        list(home)?;
    }
    let new = !file.exists();
    atomic_bytes(&file, &bytes)?;
    if new {
        let mut rows = order(home)?;
        if !rows.iter().any(|(key, _)| key == id) {
            let first = rows.partition_point(|(_, star)| *star);
            rows.insert(first, (id.to_owned(), false));
            store_order(home, &rows)?;
        }
    }
    Ok(())
}

// One atomic file keeps grouping and position together, including during undo.
type Order = Vec<(String, bool)>;

fn order(home: &Path) -> io::Result<Order> {
    match fs::read(home.join("guides/order.json")) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

fn store_order(home: &Path, rows: &Order) -> io::Result<()> {
    atomic_bytes(&home.join("guides/order.json"), &serde_json::to_vec(rows)?)
}

pub fn list(home: &Path) -> io::Result<Vec<Value>> {
    let dir = home.join("guides");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut rows = order(home)?;
    let known: std::collections::HashSet<_> = rows.iter().map(|(id, _)| id.as_str()).collect();
    let mut cards = std::collections::HashMap::new();
    let mut added = Vec::new();
    for entry in fs::read_dir(dir)? {
        let file = entry?.path();
        if file.extension().is_none_or(|ext| ext != "guide") {
            continue;
        }
        let Ok(handle) = fs::File::open(&file) else {
            continue;
        };
        let modified = handle.metadata()?.modified()?;
        let Some(Ok(line)) = BufReader::new(handle).lines().next() else {
            continue;
        };
        let Ok(mut card) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(id) = card["id"].as_str() else {
            continue;
        };
        if path(home, id).ok().as_ref() != Some(&file) {
            continue;
        }
        let id = id.to_owned();
        if !known.contains(id.as_str()) {
            added.push((modified, id.clone(), file.with_extension("star").is_file()));
        }
        card["note"] = json!(fs::read_to_string(file.with_extension("note")).unwrap_or_default());
        card["used"] = json!(time_ms(modified));
        cards.insert(id, card);
    }
    if !added.is_empty() {
        added.sort_by_key(|(time, _, _)| std::cmp::Reverse(*time));
        rows.splice(0..0, added.into_iter().map(|(_, id, star)| (id, star)));
        rows.sort_by_key(|(_, star)| !star);
        store_order(home, &rows)?;
    }
    Ok(rows.into_iter().filter_map(|(id, star)| {
        let mut card = cards.remove(&id)?;
        card["starred"] = json!(star);
        Some(card)
    }).collect())
}

pub fn star(home: &Path, id: &str, on: bool) -> io::Result<()> {
    reposition(home, id, on, None)
}

// A visible neighbor anchors filtered drops without reordering hidden guides.
pub fn reposition(home: &Path, id: &str, on: bool, anchor: Option<(&str, bool)>) -> io::Result<()> {
    if !path(home, id)?.is_file() {
        return Err(io::ErrorKind::NotFound.into());
    }
    let mut rows = order(home)?;
    let from = rows.iter().position(|(key, _)| key == id).ok_or(io::ErrorKind::NotFound)?;
    if anchor.is_none() && rows[from].1 == on {
        return Ok(());
    }
    rows.remove(from);
    let to = if let Some((neighbor, after)) = anchor {
        if !path(home, neighbor)?.is_file() {
            return Err(io::ErrorKind::NotFound.into());
        }
        rows.iter().position(|(key, star)| key == neighbor && *star == on)
            .ok_or(io::ErrorKind::InvalidInput)? + usize::from(after)
    } else {
        rows.partition_point(|(_, star)| *star)
    };
    rows.insert(to, (id.to_owned(), on));
    store_order(home, &rows)
}

pub fn forget(home: &Path, id: &str) -> io::Result<()> {
    let file = path(home, id)?;
    fs::rename(&file, file.with_extension("removed"))
}

// Keep previous validated guide files, including the selected variant. The
// separate star and note files belong to the guide, not a particular revision.
const LIMIT: usize = 10;

fn versions(file: &Path) -> io::Result<Vec<u64>> {
    let prefix = format!("{}.v", file.file_stem().unwrap().to_string_lossy());
    let mut stamps = Vec::new();
    if file.parent().unwrap().exists() {
        for e in fs::read_dir(file.parent().unwrap())? {
            if let Some(n) = e?
                .file_name()
                .to_string_lossy()
                .strip_prefix(&prefix)
                .and_then(|s| s.parse::<u64>().ok())
            {
                stamps.push(n);
            }
        }
    }
    stamps.sort_unstable_by(|a, b| b.cmp(a));
    Ok(stamps)
}
fn time_ms(time: std::time::SystemTime) -> u64 {
    time.duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn same_content(a: &Value, b: &Value) -> bool {
    [
        "bd",
        "title",
        "class",
        "variants",
        "gearEffects",
        "gearMods",
        "gearSockets",
        "warplanCatalog",
        "classCatalog",
        "mercenaryCatalog",
        "charmCatalog",
        "paragonBoards",
    ]
    .iter()
    .all(|k| a[*k] == b[*k])
        && ["revision", "season", "channel", "issues"]
            .iter()
            .all(|k| a["source"][*k] == b["source"][*k])
}
fn archive(file: &Path) -> io::Result<()> {
    let mut stamps = versions(file)?;
    let stamp = time_ms(std::time::SystemTime::now()).max(stamps.first().copied().unwrap_or(0) + 1);
    atomic_bytes(&file.with_extension(format!("v{stamp}")), &fs::read(file)?)?;
    stamps.insert(0, stamp);
    for n in stamps.into_iter().skip(LIMIT) {
        fs::remove_file(file.with_extension(format!("v{n}")))?;
    }
    Ok(())
}
pub fn history(home: &Path, id: &str) -> io::Result<Vec<Value>> {
    let file = path(home, id)?;
    let mut result = Vec::new();
    for stamp in versions(&file)? {
        if let Some((b, i)) = version(home, id, stamp) {
            result.push(json!({"stamp":stamp,"name":b["variants"][i]["name"],"revision":b["source"]["revision"],"season":b["source"]["season"],"variant":i}));
        }
    }
    Ok(result)
}
pub fn version(home: &Path, id: &str, stamp: u64) -> Option<(Value, usize)> {
    let bytes = fs::read(path(home, id).ok()?.with_extension(format!("v{stamp}"))).ok()?;
    let split = bytes.iter().position(|b| *b == b'\n')?;
    build_cache::decode(home, &bytes[split + 1..]).filter(|(b, _)| b["bd"] == id)
}
pub fn note(home: &Path, id: &str, text: &str) -> io::Result<()> {
    let file = path(home, id)?;
    if !file.exists() || text.chars().count() > 160 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    atomic_bytes(&file.with_extension("note"), text.as_bytes())
}
pub fn undo(home: &Path, id: &str) -> io::Result<()> {
    let file = path(home, id)?;
    if file.exists() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(file.with_extension("removed"), file)
}

pub fn purge_removed(home: &Path, id: &str) -> io::Result<()> {
    let file = path(home, id)?;
    fs::remove_file(file.with_extension("removed"))?;
    if !file.exists() {
        let mut rows = order(home)?;
        rows.retain(|(key, _)| key != id);
        store_order(home, &rows)?;
        for ext in ["note", "star"] {
            let _ = fs::remove_file(file.with_extension(ext));
        }
        for stamp in versions(&file)? {
            fs::remove_file(file.with_extension(format!("v{stamp}")))?;
        }
    }
    Ok(())
}
