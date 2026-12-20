use std::sync::OnceLock;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardMode {
    Layered,
    Flip,
    Composed,
}

fn parse(value: Option<&str>) -> CardMode {
    match value {
        Some("A" | "a") => CardMode::Layered,
        Some("B" | "b") => CardMode::Flip,
        _ => CardMode::Composed,
    }
}

pub fn current() -> CardMode {
    static MODE: OnceLock<CardMode> = OnceLock::new();
    *MODE.get_or_init(|| parse(std::env::var("HONGHUD_CARD_MODE").ok().as_deref()))
}

#[test]
fn defaults_to_composition_and_accepts_compatibility_overrides() {
    assert_eq!(parse(None), CardMode::Composed);
    assert_eq!(parse(Some("C")), CardMode::Composed);
    assert_eq!(parse(Some("B")), CardMode::Flip);
    assert_eq!(parse(Some("a")), CardMode::Layered);
}
