//! No verified, populated elixirs variant yet. Keep the raw array (including
//! duplicates) available to future decoders. None of these states establishes
//! possession, an active buff, a target or a countdown.
use super::BuildData;
use serde_json::Value;

#[derive(Debug, PartialEq)]
pub(crate) enum Consumables<'a> {
    Missing,
    Empty,
    Unverified(&'a [Value]),
    Malformed,
}

impl BuildData {
    pub(crate) fn consumables(&self, variant: usize) -> Option<Consumables<'_>> {
        let v = self.variants.get(variant)?.source.as_ref()?;
        if self.source.as_ref()?.version != 1 || v.number != variant + 1 {
            return None;
        }
        Some(match v.fields.get("elixirs") {
            None | Some(Value::Null) => Consumables::Missing,
            Some(Value::Array(rows)) if rows.is_empty() => Consumables::Empty,
            Some(Value::Array(rows)) => Consumables::Unverified(rows),
            _ => Consumables::Malformed,
        })
    }

    pub(crate) fn has_unresolved_consumables(&self) -> bool {
        (0..self.variants.len()).any(|i| {
            matches!(
                self.consumables(i),
                Some(Consumables::Unverified(_) | Consumables::Malformed)
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn elixirs_never_derived_from_catalog_inventory_or_previous_choice() {
        let item = json!({"key":"Item_Elixir_MaxLife","icon":70441696});
        let examples = [
            json!({"elixirs":[item,item]}),
            json!({"elixirs":[]}),
            json!({}),
            json!({"elixirs":null}),
            json!({"elixirs":item}),
        ];
        let variants: Vec<_> = examples
            .into_iter()
            .enumerate()
            .map(|(i, mut source)| {
                source["number"] = json!(i + 1);
                json!({"name":"test","source":source,"nodes":[],"totalPoints":0})
            })
            .collect();
        let b: BuildData = serde_json::from_value(json!({
            "bd":"sample","title":"test","variants":variants,"elixirs":[item],
            "source":{"version":1,"revision":"example","catalogs":{"elixir":"sample"},"issues":[]}
        }))
        .unwrap();
        assert!(b.has_unresolved_consumables());
        assert_eq!(
            b.consumables(0),
            Some(Consumables::Unverified(&[item.clone(), item]))
        );
        assert_eq!(b.consumables(1), Some(Consumables::Empty));
        assert_eq!(b.consumables(2), Some(Consumables::Missing));
        assert_eq!(b.consumables(3), Some(Consumables::Missing));
        assert_eq!(b.consumables(4), Some(Consumables::Malformed));
        assert_eq!(b.consumables(5), None);
    }
}
