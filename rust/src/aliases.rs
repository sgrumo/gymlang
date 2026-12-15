//! Other names for an exercise, from `aliases` in the front matter.

use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::error::ParseError;
use crate::model::file::Name;

/// Finds the main name of an exercise.
#[derive(Debug, Default)]
pub(crate) struct Aliases {
    /// Every name in the list, the main names included, with its main name.
    main_names: HashMap<Name, Name>,
}

impl Aliases {
    /// Combines the aliases of one or more files.
    ///
    /// # Errors
    ///
    /// Returns [`ParseError::BadAlias`] when they can't be read, or when an alias
    /// stands for two exercises or has aliases itself.
    pub(crate) fn read<'a>(
        front_matters: impl IntoIterator<Item = &'a Map<String, Value>>,
    ) -> Result<Self, ParseError> {
        let mut lists = Vec::new();
        for metadata in front_matters {
            match metadata.get("aliases") {
                None | Some(Value::Null) => {}
                Some(Value::Object(aliases)) => lists.extend(aliases),
                Some(_) => return Err(bad_alias("write `aliases` as `Bench press: [Bench]`")),
            }
        }

        let mut main_names = HashMap::new();
        // All main names go first, so that an alias equal to one is noticed
        // whatever the order.
        for (main, _) in &lists {
            let main = Name::new(main.trim());
            main_names.entry(main.clone()).or_insert(main);
        }
        for (main, aliases) in lists {
            let main = Name::new(main.trim());
            for alias in read_list(aliases)? {
                let known = main_names.entry(alias).or_insert_with(|| main.clone());
                if *known != main {
                    return Err(bad_alias(format!(
                        "an alias of `{}` already belongs to `{}`",
                        main.as_str(),
                        known.as_str()
                    )));
                }
            }
        }
        Ok(Self { main_names })
    }

    /// Returns the main name, which is the name itself if it has no aliases.
    pub(crate) fn resolve<'a>(&'a self, name: &'a Name) -> &'a Name {
        self.main_names.get(name).unwrap_or(name)
    }
}

/// Reads one name or a list of names.
fn read_list(aliases: &Value) -> Result<Vec<Name>, ParseError> {
    let one = std::slice::from_ref(aliases);
    let names = aliases.as_array().map_or(one, Vec::as_slice);
    names
        .iter()
        .map(|name| {
            let name = name.as_str().map(str::trim).filter(|name| !name.is_empty());
            name.map(Name::new)
                .ok_or_else(|| bad_alias("an alias is a name, or a list of names"))
        })
        .collect()
}

fn bad_alias(message: impl Into<String>) -> ParseError {
    ParseError::BadAlias(message.into())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn read(lists: &[Value]) -> Result<Aliases, ParseError> {
        let files: Vec<_> = lists
            .iter()
            .map(|aliases| Map::from_iter([("aliases".to_owned(), aliases.clone())]))
            .collect();
        Aliases::read(&files)
    }

    #[test]
    fn names_resolve_to_the_spelling_of_the_list() {
        let aliases = read(&[
            json!({"Bench press": ["Bench", "Panca piana"]}),
            json!({"Squat": "Back squat"}),
        ])
        .unwrap();

        let resolve = |name| aliases.resolve(&Name::new(name)).as_str().to_owned();
        assert_eq!(resolve("panca  PIANA"), "Bench press");
        assert_eq!(resolve("BENCH PRESS"), "Bench press");
        assert_eq!(resolve("back squat"), "Squat");
        assert_eq!(resolve("Row"), "Row");
    }

    #[test]
    fn the_same_alias_twice_is_fine() {
        assert!(read(&[json!({"A": ["B", "b", "A"]}), json!({"a": "B"})]).is_ok());
        assert!(read(&[Value::Null]).is_ok());
    }

    #[test]
    fn contradictions_are_errors() {
        for lists in [
            vec![json!({"A": ["C"], "B": ["C"]})],
            vec![json!({"A": ["C"]}), json!({"B": ["C"]})],
            vec![json!({"A": ["B"], "B": ["C"]})],
            vec![json!({"B": ["C"]}), json!({"A": ["B"]})],
            vec![json!({"A": [1]})],
            vec![json!({"A": null})],
            vec![json!(["A"])],
        ] {
            let error = read(&lists).unwrap_err();
            assert_eq!(error.code(), "bad-alias", "{lists:?}");
        }
    }
}
