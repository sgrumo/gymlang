//! One-rep maxes, from `maxes` in the front matter.

use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::aliases::Aliases;
use crate::model::file::Name;
use crate::model::set::Weight;
use crate::scanner::{Scanner, normalize};

/// Finds the one-rep max of an exercise.
#[derive(Debug, Default)]
pub(crate) struct Maxes {
    /// By main name. `None` when the entries for an exercise differ.
    weights: HashMap<Name, Option<Weight>>,
}

impl Maxes {
    /// Reads the entries that are an exact weight, and ignores the others.
    pub(crate) fn read(metadata: &Map<String, Value>, aliases: &Aliases) -> Self {
        let maxes = metadata.get("maxes").and_then(Value::as_object);
        let mut weights = HashMap::new();
        for (name, max) in maxes.into_iter().flatten() {
            let Some(weight) = read_weight(max) else {
                continue;
            };
            let name = aliases.resolve(&Name::new(name.trim())).clone();
            let known = weights.entry(name).or_insert(Some(weight));
            if *known != Some(weight) {
                *known = None;
            }
        }
        Self { weights }
    }

    /// Returns the one-rep max of an exercise, given its main name.
    pub(crate) fn get(&self, main_name: &Name) -> Option<Weight> {
        self.weights.get(main_name).copied().flatten()
    }
}

fn read_weight(max: &Value) -> Option<Weight> {
    let text = normalize(max.as_str()?);
    let mut scanner = Scanner::new(&text);
    let weight = scanner.exact_weight().ok()?;
    weight.filter(|_| scanner.is_empty())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn max_of(name: &str, maxes: &Value) -> Option<f64> {
        let metadata = Map::from_iter([
            ("aliases".to_owned(), json!({"Bench press": ["Bench"]})),
            ("maxes".to_owned(), maxes.clone()),
        ]);
        let aliases = Aliases::read([&metadata]).unwrap();
        let maxes = Maxes::read(&metadata, &aliases);
        maxes
            .get(aliases.resolve(&Name::new(name)))
            .map(|weight| weight.value())
    }

    #[test]
    fn only_exact_weights_count() {
        let maxes = json!({"A": "100 kg", "B": 100, "C": "heavy", "D": "90-100kg", "E": "100"});

        assert_eq!(max_of("a", &maxes), Some(100.0));
        for name in ["B", "C", "D", "E", "F"] {
            assert_eq!(max_of(name, &maxes), None, "{name}");
        }
    }

    #[test]
    fn entries_for_one_exercise_have_to_agree() {
        let same = json!({"Bench": "100kg", "Bench press": "100kg"});
        let different = json!({"Bench": "100kg", "Bench press": "105kg", "bench": "100kg"});

        assert_eq!(max_of("Bench", &same), Some(100.0));
        assert_eq!(max_of("Bench", &different), None);
    }
}
