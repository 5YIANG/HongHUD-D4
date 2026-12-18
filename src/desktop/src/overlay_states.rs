include!("../../shared/overlay_states.rs");

macro_rules! panel_states {
    ($($state:ident => $wire:literal, $tone:literal, $label:literal;)*) => {
        pub fn script() -> String {
            // Serialize each entry separately to keep the JSON macro's
            // recursion depth independent of the number of scenes.
            let states = serde_json::Value::Object([
                $((stringify!($state).to_owned(), serde_json::json!([$wire, $tone, $label]))),*
            ].into_iter().collect());
            format!("const overlayStates = {states};\n")
        }

        #[cfg(test)]
        const SYMBOLS: &[&str] = &[$(stringify!($state)),*];
    };
}

overlay_states!(panel_states);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_compares_only_states_exported_by_the_shared_declaration() {
        let panel = include_str!("../web/panel.js");
        assert_eq!(panel.matches("/* OVERLAY_STATES */").count(), 1);
        let uses: Vec<_> = panel
            .split("stateId.")
            .skip(1)
            .map(|suffix| {
                suffix
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .next()
                    .unwrap()
            })
            .collect();
        assert!(!uses.is_empty());
        assert!(uses.iter().all(|name| SYMBOLS.contains(name)), "{uses:?}");
        let script = script();
        let json = script
            .strip_prefix("const overlayStates = ")
            .unwrap()
            .strip_suffix(";\n")
            .unwrap();
        let entries: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(json).unwrap();
        assert_eq!(entries.len(), SYMBOLS.len());
        let ids: std::collections::HashSet<_> = entries
            .values()
            .map(|entry| entry[0].as_str().unwrap())
            .collect();
        assert_eq!(ids.len(), entries.len());
    }
}
