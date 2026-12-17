//! Works out what was lifted in total, with both hands and the body included.

use crate::aliases::Aliases;
use crate::error::ParseError;
use crate::maxes::Maxes;
use crate::model::file::File;
use crate::model::set::{Amount, Load, Set, Weight, round};
use crate::model::total_load::TotalLoads;
use crate::timeline::in_time_order;

/// Works out the total load of every set that was done.
///
/// Give it every file that belongs together, so that a bodyweight written in one
/// counts in the others. Files with errors can lead to wrong loads, so check
/// [`File::errors`] first. The exercises come in the order of their sessions.
///
/// # Errors
///
/// Returns [`ParseError::BadAlias`] when the aliases of the files contradict each
/// other.
///
/// # Examples
///
/// ```
/// let log = gymlang::parse("# [x] 2026-12-15\nbodyweight: 78.5kg\nPull-up: 5 bw+10kg");
///
/// let totals = gymlang::total_loads(&[log])?;
///
/// assert_eq!(totals[0].loads()[0].unwrap().to_string(), "88.5kg");
/// # Ok::<(), gymlang::ParseError>(())
/// ```
pub fn total_loads(files: &[File]) -> Result<Vec<TotalLoads>, ParseError> {
    let done = sets_with_totals(files)?;
    Ok(done.into_iter().map(|(_, totals)| totals).collect())
}

/// Returns the sets of every result, each list with its totals in the same order.
pub(crate) fn sets_with_totals(files: &[File]) -> Result<Vec<(&[Set], TotalLoads)>, ParseError> {
    let aliases = Aliases::read(files.iter().map(|file| &file.metadata))?;
    let maxes: Vec<_> = files
        .iter()
        .map(|file| Maxes::read(&file.metadata, &aliases))
        .collect();
    let mut totals = Vec::new();
    let mut bodyweight = None;
    for (position, session) in in_time_order(files) {
        bodyweight = session.bodyweight.or(bodyweight);
        let done = session.exercises.iter().filter(|e| !e.result.is_empty());
        totals.extend(done.map(|exercise| {
            let name = aliases.resolve(&exercise.name);
            let max = maxes.get(position).and_then(|maxes| maxes.get(name));
            let total = |load| total_load(load, bodyweight, max);
            let totals = TotalLoads {
                date: session.date,
                session: session.name.clone(),
                exercise: name.clone(),
                loads: exercise.result.iter().map(|set| total(set.load?)).collect(),
            };
            (exercise.result.as_slice(), totals)
        }));
    }
    Ok(totals)
}

/// Returns `None` when something is missing, or when the assistance is more than
/// the bodyweight.
fn total_load(load: Load, bodyweight: Option<Weight>, max: Option<Weight>) -> Option<Weight> {
    let total = match load {
        Load::Weight {
            value: Amount::Exact(value),
            unit,
            each,
        } => {
            let hands = if each { 2.0 } else { 1.0 };
            let value = value * hands;
            Weight { value, unit }
        }
        Load::Percent(Amount::Exact(percent)) => {
            let max = max?;
            let value = max.value * percent / 100.0;
            Weight { value, ..max }
        }
        Load::Bodyweight(added) => {
            let body = bodyweight?;
            let added = added.map_or(0.0, |added| added.value_in(body.unit));
            let value = body.value + added;
            Weight { value, ..body }
        }
        Load::Weight { .. } | Load::Percent(_) => return None,
    };
    let value = round(total.value);
    (value >= 0.0).then_some(Weight { value, ..total })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::Scanner;

    fn total(load: &str) -> Option<String> {
        let weight = |text| Scanner::new(text).exact_weight().unwrap();
        let load = Scanner::new(load).load().unwrap().unwrap();
        total_load(load, weight("78.5kg"), weight("140kg")).map(|total| total.to_string())
    }

    #[test]
    fn every_kind_of_load() {
        for (load, expected) in [
            ("80kg", "80kg"),
            ("12.5lb each", "25lb"),
            ("80%", "112kg"),
            ("bw", "78.5kg"),
            ("bw+10kg", "88.5kg"),
            ("bw-78.5kg", "0kg"),
        ] {
            assert_eq!(total(load).as_deref(), Some(expected), "{load}");
        }
    }

    #[test]
    fn ranges_and_too_much_assistance_are_unknown() {
        for load in ["60-70kg", "10-12kg each", "70-80%", "bw-79kg"] {
            assert_eq!(total(load), None, "{load}");
        }
    }

    #[test]
    fn missing_information_is_unknown() {
        let percent = Load::Percent(Amount::Exact(80.0));

        assert_eq!(total_load(percent, None, None), None);
        assert_eq!(total_load(Load::Bodyweight(None), None, None), None);
    }
}
