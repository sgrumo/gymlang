//! Works out how the loads of each exercise change over time.

use std::collections::HashMap;

use chrono::NaiveDate;

use crate::error::ParseError;
use crate::model::file::{File, Name};
use crate::model::set::{Amount, Weight, WeightUnit, round};
use crate::model::trend::{Trend, TrendPoint};
use crate::total_load::sets_with_totals;

/// A set that went well, with a known total load.
#[derive(Debug, Clone, Copy)]
struct Lift {
    date: NaiveDate,
    load: Weight,
    reps: Option<Amount>,
}

/// Works out the heaviest set and the estimated one-rep max of each exercise, for
/// every day it was done.
///
/// Give it every file that belongs together. Files with errors can lead to wrong
/// loads, so check [`File::errors`] first. Exercises that never have a date and a
/// known load are left out.
///
/// # Errors
///
/// Returns [`ParseError::BadAlias`] when the aliases of the files contradict each
/// other.
///
/// # Examples
///
/// ```
/// let log = gymlang::parse("# [x] 2026-12-15\nSquat: 3x6 95kg");
///
/// let trends = gymlang::trends(&[log])?;
///
/// let point = trends[0].points()[0];
/// assert_eq!(point.heaviest().to_string(), "95kg");
/// assert_eq!(point.one_rep_max().unwrap().to_string(), "114kg");
/// # Ok::<(), gymlang::ParseError>(())
/// ```
pub fn trends(files: &[File]) -> Result<Vec<Trend>, ParseError> {
    let mut exercises: Vec<(Name, Vec<Lift>)> = Vec::new();
    let mut positions = HashMap::new();
    for (sets, totals) in sets_with_totals(files)? {
        let Some(date) = totals.date else {
            continue;
        };
        let lifts: Vec<_> = sets
            .iter()
            .zip(totals.loads)
            .filter(|(set, _)| set.reps.is_none_or(|reps| reps.high() > 0.0))
            .filter_map(|(set, load)| {
                let (load, reps) = (load?, set.reps);
                Some(Lift { date, load, reps })
            })
            .collect();
        if lifts.is_empty() {
            continue;
        }
        let position = *positions
            .entry(totals.exercise.clone())
            .or_insert(exercises.len());
        match exercises.get_mut(position) {
            Some((_, earlier)) => earlier.extend(lifts),
            None => exercises.push((totals.exercise, lifts)),
        }
    }
    let trends = exercises.into_iter().filter_map(|(exercise, lifts)| {
        let unit = lifts.last()?.load.unit;
        // The sessions came in time order, so the lifts of a day are together.
        let days = lifts.chunk_by(|a, b| a.date == b.date);
        let points = days.filter_map(|day| best_of(day, unit)).collect();
        Some(Trend { exercise, points })
    });
    Ok(trends.collect())
}

/// Returns `None` only for a day with no lifts.
fn best_of(day: &[Lift], unit: WeightUnit) -> Option<TrendPoint> {
    let weight = |value| Weight {
        value: round(value),
        unit,
    };
    let loads = day.iter().map(|lift| lift.load.value_in(unit));
    let estimates = day
        .iter()
        .filter_map(|lift| one_rep_max(lift.load.value_in(unit), lift.reps?));
    Some(TrendPoint {
        date: day.first()?.date,
        heaviest: weight(loads.reduce(f64::max)?),
        one_rep_max: estimates.reduce(f64::max).map(weight),
    })
}

/// Estimates the one-rep max with the Epley formula. Returns `None` when the reps
/// aren't exact, or are too many for a fair estimate.
fn one_rep_max(load: f64, reps: Amount) -> Option<f64> {
    const MOST_REPS: f64 = 12.0;
    let count = reps.high();
    if !reps.is_exact() || !(1.0..=MOST_REPS).contains(&count) {
        return None;
    }
    let extra = if count > 1.0 { count / 30.0 } else { 0.0 };
    Some(load * (1.0 + extra))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    #[test]
    fn estimates_need_exact_reps_up_to_twelve() {
        let estimate = |reps| one_rep_max(90.0, reps);

        assert_eq!(estimate(Amount::Exact(1.0)), Some(90.0));
        assert_eq!(estimate(Amount::Exact(10.0)), Some(120.0));
        assert!(estimate(Amount::Exact(12.0)).is_some());
        assert_eq!(estimate(Amount::Exact(13.0)), None);
        assert_eq!(estimate(Amount::AtLeast { min: 5.0 }), None);
        let sides = Amount::Sides {
            left: 10.0,
            right: 8.0,
        };
        assert_eq!(estimate(sides), Some(120.0));
    }

    #[test]
    fn a_day_keeps_its_best_sets() {
        let log = parse("# [x] 2026-12-01\nSquat: 1 100kg, 10 90kg, 0 130kg, 20 60kg");

        let trends = trends(&[log]).unwrap();

        let [trend] = trends.as_slice() else {
            unreachable!("one exercise was done");
        };
        let [point] = trend.points() else {
            unreachable!("it was done on one day");
        };
        assert_eq!(point.heaviest().value(), 100.0);
        assert_eq!(point.one_rep_max().map(|max| max.value()), Some(120.0));
    }
}
