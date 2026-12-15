//! Works out what to lift next, from what was planned and done so far.

use std::collections::HashMap;

use crate::aliases::Aliases;
use crate::error::ParseError;
use crate::model::file::{Exercise, File, Name, Session, Status};
use crate::model::progress::{Change, NextLoad, Progress, Rule};
use crate::model::set::{Amount, Load, Set, Weight};
use crate::progress::check_fit;

/// Works out the next load of every exercise that has a `progress:` rule and
/// was done at least once.
///
/// Give it every file that belongs together, such as a program and a log.
/// Files with errors can lead to wrong loads, so check [`File::errors`] first.
/// The exercises come in the order in which they first appear.
///
/// # Errors
///
/// Returns [`ParseError::BadAlias`] when the aliases of the files contradict each
/// other.
///
/// # Examples
///
/// ```
/// let program = gymlang::parse("# Upper\nBench: 3x5 100kg\n  progress: linear +2.5kg");
/// let log = gymlang::parse("# [x] 2026-12-15 Upper\nBench: 3x5 100kg");
///
/// let next = gymlang::next_loads(&[program, log])?;
///
/// assert_eq!(next[0].loads()[0].to_string(), "102.5kg");
/// # Ok::<(), gymlang::ParseError>(())
/// ```
pub fn next_loads(files: &[File]) -> Result<Vec<NextLoad>, ParseError> {
    let aliases = Aliases::read(files.iter().map(|file| &file.metadata))?;
    let histories = histories(files, &aliases);
    Ok(histories.iter().filter_map(next_load).collect())
}

/// Every appearance of one exercise in sessions of one name, oldest first. Timed
/// groups are left out.
struct History<'a> {
    session: Option<&'a Name>,
    exercise: &'a Name,
    entries: Vec<&'a Exercise>,
}

fn histories<'a>(files: &'a [File], aliases: &'a Aliases) -> Vec<History<'a>> {
    let mut histories: Vec<History<'_>> = Vec::new();
    // Where each history is in the list. The number tells apart an exercise
    // that appears more than once in a session.
    let mut positions = HashMap::new();
    for session in in_time_order(files) {
        let mut appearances = HashMap::new();
        for entry in session.exercises.iter().filter(|e| e.group.is_none()) {
            let name = aliases.resolve(&entry.name);
            let appearance: &mut u32 = appearances.entry(name).or_default();
            let key = (session.name.as_ref(), name, *appearance);
            *appearance += 1;
            let position = *positions.entry(key).or_insert_with(|| {
                histories.push(History {
                    session: session.name.as_ref(),
                    exercise: name,
                    entries: Vec::new(),
                });
                histories.len() - 1
            });
            if let Some(history) = histories.get_mut(position) {
                history.entries.push(entry);
            }
        }
    }
    histories
}

/// Sorts sessions by date and time. One with no date takes those of the session
/// above it in its file.
fn in_time_order(files: &[File]) -> Vec<&Session> {
    let mut sessions = Vec::new();
    for file in files {
        // `None` sorts before every date and every time.
        let mut moment = (None, None);
        for session in file.blocks.iter().flat_map(|block| &block.sessions) {
            if session.date.is_some() {
                moment = (session.date, session.time);
            }
            sessions.push((moment, session));
        }
    }
    // This sort is stable: equal moments stay in file order.
    sessions.sort_by_key(|(moment, _)| *moment);
    sessions.into_iter().map(|(_, session)| session).collect()
}

fn next_load(history: &History<'_>) -> Option<NextLoad> {
    let is_done = |entry: &&Exercise| entry.status == Status::Done;
    let last_done = history.entries.iter().rposition(is_done)?;
    let (entries, _) = history.entries.split_at(last_done + 1);
    let last = entries.last()?;
    let progress = entries.iter().rev().find_map(|entry| entry.progress)?;

    let change = choose_change(entries, last, &progress);
    let loads = last
        .sets
        .iter()
        .map(|set| apply(change, set.load?, &progress))
        .collect();
    let (change, loads) = match loads {
        Some(loads) if check_fit(&progress, &last.sets).is_ok() => (change, loads),
        _ => (Change::Blocked, Vec::new()),
    };
    Some(NextLoad {
        session: history.session.cloned(),
        exercise: history.exercise.clone(),
        change,
        loads,
    })
}

fn choose_change(entries: &[&Exercise], last: &Exercise, progress: &Progress) -> Change {
    match judge(last, progress.rule) {
        Verdict::Success => Change::Increase,
        Verdict::Neither => Change::Keep,
        Verdict::Failure => {
            let failures = entries
                .iter()
                .rev()
                .filter(|entry| entry.status == Status::Done)
                .take_while(|entry| {
                    has_same_loads(entry, last) && judge(entry, progress.rule) == Verdict::Failure
                })
                .zip(1_u32..)
                .map(|(_, count)| count)
                .last();
            let is_enough = progress
                .deload
                .zip(failures)
                .is_some_and(|(d, n)| n >= d.after);
            if is_enough {
                Change::Deload
            } else {
                Change::Keep
            }
        }
    }
}

fn has_same_loads(one: &Exercise, other: &Exercise) -> bool {
    one.sets
        .iter()
        .map(Set::load)
        .eq(other.sets.iter().map(Set::load))
}

/// The order matters: a list of verdicts is worth its lowest one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Verdict {
    Failure,
    /// Between the two, or impossible to tell.
    Neither,
    Success,
}

/// Compares what was done with what was planned. One failed set is enough for a
/// failure, and a success takes all of them.
fn judge(exercise: &Exercise, rule: Rule) -> Verdict {
    if exercise.result.is_empty() {
        return Verdict::Neither;
    }
    let required = exercise.sets.iter().enumerate();
    required
        .filter(|(_, planned)| !planned.optional)
        .map(|(index, planned)| {
            let done = exercise.result.get(index);
            done.map_or(Verdict::Failure, |done| judge_set(planned, done, rule))
        })
        .min()
        .unwrap_or(Verdict::Neither)
}

fn judge_set(planned: &Set, done: &Set, rule: Rule) -> Verdict {
    match reaches_load(planned.load, done.load) {
        Some(true) => {}
        Some(false) => return Verdict::Failure,
        None => return Verdict::Neither,
    }
    let Some((measure, target)) = planned.target() else {
        return Verdict::Neither;
    };
    let Some(reached) = done.measured(measure) else {
        return Verdict::Neither;
    };
    let [left, right] = target.sides();
    let [left_reached, right_reached] = reached.sides();
    judge_side(left, left_reached, rule).min(judge_side(right, right_reached, rule))
}

fn judge_side(target: Amount, reached: Amount, rule: Rule) -> Verdict {
    let goal = match rule {
        Rule::Linear => target.low(),
        Rule::Double => target.high(),
    };
    let reached = round(reached.low());
    if reached < round(target.low()) {
        Verdict::Failure
    } else if reached < round(goal) {
        Verdict::Neither
    } else {
        Verdict::Success
    }
}

/// Whether at least the planned load was used. Returns `None` when the two
/// can't be compared.
fn reaches_load(planned: Option<Load>, done: Option<Load>) -> Option<bool> {
    let (planned, done) = (planned?, done?);
    if matches!(planned, Load::Bodyweight(_)) != matches!(done, Load::Bodyweight(_)) {
        return None;
    }
    Some(round(total_kilograms(done)?) >= round(total_kilograms(planned)?))
}

/// Returns the weight of a load, both hands together and without the body.
fn total_kilograms(load: Load) -> Option<f64> {
    match load {
        Load::Weight { value, unit, each } => {
            let hands = if each { 2.0 } else { 1.0 };
            Some(unit.to_kilograms(value.low()) * hands)
        }
        Load::Bodyweight(added) => Some(added.map_or(0.0, |w| w.unit.to_kilograms(w.value))),
        Load::Percent(_) => None,
    }
}

/// Returns the changed load, or `None` for a load that can't change that way.
fn apply(change: Change, load: Load, progress: &Progress) -> Option<Load> {
    match change {
        Change::Keep => Some(load),
        Change::Increase => increase(load, progress.increase),
        Change::Deload => {
            let percent = progress.deload?.percent;
            let Load::Weight { value, unit, each } = load else {
                return None;
            };
            let value = value.map(|value| round(value * (100.0 - percent) / 100.0));
            Some(Load::Weight { value, unit, each })
        }
        Change::Blocked => None,
    }
}

fn increase(load: Load, by: Weight) -> Option<Load> {
    match load {
        Load::Weight { value, unit, each } => {
            let value = value.map(|value| round(value + by.value));
            Some(Load::Weight { value, unit, each })
        }
        Load::Bodyweight(added) => {
            let value = round(added.map_or(0.0, |added| added.value) + by.value);
            Some(Load::Bodyweight(
                (value != 0.0).then_some(Weight { value, ..by }),
            ))
        }
        Load::Percent(_) => None,
    }
}

/// Rounds to three decimals. Without it, 60.1 + 0.2 isn't quite 60.3, and 1.1 km
/// is a little more than 1100 m.
fn round(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    fn verdict(sets: &str, did: &str, rule: Rule) -> Verdict {
        let file = parse(&format!("A: {sets}\n  did: {did}"));
        judge(&file.blocks()[0].sessions()[0].exercises()[0], rule)
    }

    fn changes(source: &str) -> Vec<Change> {
        next_loads(&[parse(source)])
            .unwrap()
            .iter()
            .map(NextLoad::change)
            .collect()
    }

    #[test]
    fn linear_and_double_want_different_ends() {
        assert_eq!(verdict("1x8-12 20kg", "8", Rule::Linear), Verdict::Success);
        assert_eq!(verdict("1x8-12 20kg", "11", Rule::Double), Verdict::Neither);
        assert_eq!(verdict("1x8-12 20kg", "12", Rule::Double), Verdict::Success);
        assert_eq!(verdict("1x8-12 20kg", "7", Rule::Linear), Verdict::Failure);
        assert_eq!(verdict("1x8-12 20kg", "7", Rule::Double), Verdict::Failure);
    }

    #[test]
    fn a_failed_set_outweighs_an_unclear_one() {
        assert_eq!(
            verdict("2x8 20kg", "30s, 8", Rule::Linear),
            Verdict::Neither
        );
        assert_eq!(
            verdict("2x8 20kg", "30s, 7", Rule::Linear),
            Verdict::Failure
        );
        assert_eq!(verdict("2x8 20kg", "oops", Rule::Linear), Verdict::Neither);
    }

    #[test]
    fn both_sides_and_both_hands_count() {
        let linear = |sets, did| verdict(sets, did, Rule::Linear);

        assert_eq!(linear("10/side 20kg", "10/8"), Verdict::Failure);
        assert_eq!(linear("10/8 20kg", "10/8"), Verdict::Success);
        assert_eq!(linear("8 24kg", "8 12kg each"), Verdict::Success);
        assert_eq!(linear("8 12kg each", "8 11kg"), Verdict::Failure);
    }

    #[test]
    fn optional_sets_are_not_judged() {
        assert_eq!(verdict("1-2x8 20kg", "8", Rule::Linear), Verdict::Success);
        assert_eq!(
            verdict("1-2x8 20kg", "8, 5", Rule::Linear),
            Verdict::Success
        );
        assert_eq!(verdict("2-3x8 20kg", "8", Rule::Linear), Verdict::Failure);
    }

    #[test]
    fn bodyweight_loads_compare_by_what_is_added() {
        assert_eq!(verdict("5 bw", "5 bw+5kg", Rule::Linear), Verdict::Success);
        assert_eq!(verdict("5 bw", "5 bw-5kg", Rule::Linear), Verdict::Failure);
        assert_eq!(
            verdict("5 bw-20kg", "5 bw-30lb", Rule::Linear),
            Verdict::Success
        );
    }

    #[test]
    fn a_row_of_failures_keeps_asking_for_a_deload() {
        let failure = "# 2026-12-01 A\nB: 5 80kg\n  did: 4\n";
        let rule = "  progress: linear +5kg, deload 10% after 2\n";

        let once = format!("{failure}{rule}");
        let twice = format!("{once}{failure}");
        let thrice = format!("{twice}{failure}");

        assert_eq!(changes(&once), [Change::Keep]);
        assert_eq!(changes(&twice), [Change::Deload]);
        assert_eq!(changes(&thrice), [Change::Deload]);
    }

    #[test]
    fn percentages_do_not_grow() {
        let five = Weight {
            value: 5.0,
            unit: crate::model::set::WeightUnit::Kilogram,
        };

        assert_eq!(increase(Load::Percent(Amount::Exact(80.0)), five), None);
    }
}
