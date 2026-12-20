use std::{collections::HashMap, sync::LazyLock};
pub(crate) const DATA: &[u8] = include_bytes!("../../data/panel.pack");
type Index = HashMap<String, (usize, usize, String)>;
pub(crate) static INDEX: LazyLock<Index> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/panel-index.json")).expect("panel artwork index")
});

pub(crate) fn get(key: &str) -> Option<&'static [u8]> {
    if let Some(id) = key.strip_prefix("prism-") {
        return prism(id.parse().ok()?);
    }
    let (start, len, _) = INDEX.get(key)?;
    DATA.get(*start..start.checked_add(*len)?)
}

pub(crate) fn prism(sno_item: u32) -> Option<&'static [u8]> {
    Some(match sno_item {
        2533710 => include_bytes!("../../data/prism_icons/2533710.webp"),
        2533715 => include_bytes!("../../data/prism_icons/2533715.webp"),
        2533718 => include_bytes!("../../data/prism_icons/2533718.webp"),
        2533720 => include_bytes!("../../data/prism_icons/2533720.webp"),
        2533724 => include_bytes!("../../data/prism_icons/2533724.webp"),
        2533727 => include_bytes!("../../data/prism_icons/2533727.webp"),
        _ => return None,
    })
}
