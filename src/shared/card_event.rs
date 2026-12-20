use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
pub fn event_name(session: &Path) -> String {
    let mut hash = DefaultHasher::new();
    session.hash(&mut hash);
    format!("Local\\HongHUD-TargetCards-{:016x}", hash.finish())
}
