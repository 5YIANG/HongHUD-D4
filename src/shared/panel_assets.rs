use std::{collections::HashMap, sync::LazyLock};
pub(crate) const DATA: &[u8] = include_bytes!("../../data/panel.pack");
type Index = HashMap<String, (usize, usize, String)>;
pub(crate) static INDEX: LazyLock<Index> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/panel-index.json")).expect("panel artwork index")
});

pub(crate) fn get(key: &str) -> Option<&'static [u8]> {
    let (start, len, _) = INDEX.get(key)?;
    DATA.get(*start..start.checked_add(*len)?)
}
