//! Embedded, read-only artwork. No remote fallback or file-system paths from the page.
use std::{borrow::Cow, collections::HashMap, sync::LazyLock};
use wry::http::Response;

const DATA: &[u8] = include_bytes!("../../data/panel.pack");
type Index = HashMap<String, (usize, usize, String)>;
static INDEX: LazyLock<Index> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/panel-index.json")).expect("panel artwork index")
});

pub fn image(path: &str) -> Response<Cow<'static, [u8]>> {
    let key = path.strip_prefix('/').unwrap_or_default();
    let bytes = INDEX.get(key).and_then(|(start, len, _)| DATA.get(*start..start.checked_add(*len)?));
    let Some(bytes) = bytes else {
        return Response::builder().status(404).body(Cow::Borrowed(&[][..])).unwrap();
    };
    let mime = if bytes.starts_with(b"RIFF") { "image/webp" } else { "image/png" };
    Response::builder().header("Content-Type", mime)
        .header("Cache-Control", "private, max-age=3600")
        .body(Cow::Borrowed(bytes)).unwrap()
}

// Separate from NavigateToString (2 MB limit). Never send the atlas to the overlay.
pub const CATALOGS: &str = concat!(
    "loadCatalogs(",
    include_str!("../../data/panel-meta.json"), ",",
    include_str!("../../data/skilltree_zhCN.json"), ",",
    include_str!("../../data/skills_zhCN.json"), ")"
);

#[test]
fn offline_art_is_complete_and_local() {
    let mut offset = 0;
    let mut entries: Vec<_> = INDEX.iter().collect();
    entries.sort_by_key(|(_, (start, _, _))| start);
    for (key, (start, len, _)) in entries {
        assert_eq!(offset, *start);
        let response = image(&format!("/{key}"));
        assert_eq!(response.status(), 200);
        let bytes = response.body();
        assert!(bytes.starts_with(b"\x89PNG") || &bytes[8..12] == b"WEBP", "{key}");
        offset += len;
    }
    assert_eq!(offset, DATA.len());
    assert_eq!(image("/../panel.pack").status(), 404);
}