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

pub fn open(home: &Path, id: &str) -> Option<(Value, usize)> {
    let bytes = fs::read(path(home, id).ok()?).ok()?;
    let split = bytes.iter().position(|b| *b == b'\n')?;
    let (build, index) = build_cache::decode(home, &bytes[split + 1..], false)?;
    (build["bd"] == id).then_some((build, index))
}

pub fn save(home: &Path, build: &Value, index: usize, snapshot: &[u8]) -> io::Result<()> {
    let id = build["bd"].as_str().unwrap_or_default();
    let file = path(home, id)?;
    if !build_cache::complete(build)
        && open(home, id).is_some_and(|(b, _)| build_cache::complete(&b))
    {
        return Ok(());
    }
    fs::create_dir_all(home.join("guides"))?;
    let mut bytes = serde_json::to_vec(&json!({
        "id":id, "title":build["title"], "class":build["class"],
        "season":build["source"]["season"], "variant":index,
        "name":build["variants"][index]["name"], "complete":build_cache::complete(build)
    }))?;
    bytes.push(b'\n');
    bytes.extend_from_slice(snapshot);
    atomic_bytes(&file, &bytes)
}

pub fn list(home: &Path) -> io::Result<Vec<Value>> {
    let dir = home.join("guides");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut cards = Vec::new();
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
        card["starred"] = json!(file.with_extension("star").is_file());
        cards.push((modified, card));
    }
    cards.sort_by_key(|(time, _)| std::cmp::Reverse(*time));
    Ok(cards.into_iter().map(|(_, card)| card).collect())
}

pub fn star(home: &Path, id: &str, on: bool) -> io::Result<()> {
    let file = path(home, id)?;
    if !file.is_file() {
        return Err(io::ErrorKind::NotFound.into());
    }
    let marker = file.with_extension("star");
    if on {
        fs::write(marker, [])
    } else if marker.exists() {
        fs::remove_file(marker)
    } else {
        Ok(())
    }
}

pub fn forget(home: &Path, id: &str) -> io::Result<()> {
    star(home, id, false)?;
    fs::remove_file(path(home, id)?)
}
