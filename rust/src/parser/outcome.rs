//! What happened to an exercise, from its `did:` line and the marks.

use crate::model::file::{Mark, Status};
use crate::model::set::{Load, Set};

/// The `did:` line of an exercise.
pub(super) enum Did {
    Absent,
    /// It is there, but can't be read.
    Faulty,
    Sets(Vec<Set>),
}

/// Decides the status. `mark` is the exercise's own mark, or its session's.
pub(super) const fn status_of(did: &Did, mark: Option<Mark>) -> Status {
    match (did, mark) {
        (Did::Faulty | Did::Sets(_), _) | (Did::Absent, Some(Mark::Done)) => Status::Done,
        (Did::Absent, Some(Mark::Skipped)) => Status::Skipped,
        (Did::Absent, Some(Mark::Open) | None) => Status::Planned,
    }
}

/// Returns the sets that were done, and whether the load of one is unknown
/// because the planned load is a range.
pub(super) fn resolve_result(did: Did, planned: &[Set], status: Status) -> (Vec<Set>, bool) {
    let mut sets = match did {
        Did::Sets(sets) => sets,
        Did::Absent if status == Status::Done => {
            let required = planned.iter().filter(|set| !set.optional);
            return (required.cloned().collect(), false);
        }
        Did::Absent | Did::Faulty => return (Vec::new(), false),
    };
    let mut has_unknown_load = false;
    for (index, set) in sets.iter_mut().enumerate() {
        let Some(plan) = planned.get(index).or_else(|| planned.last()) else {
            break;
        };
        set.per_side |= plan.per_side;
        if let (
            Some(Load::Weight { each, .. }),
            Some(Load::Weight {
                each: planned_each, ..
            }),
        ) = (&mut set.load, plan.load)
        {
            *each |= planned_each;
        }
        if set.load.is_none() {
            set.load = plan.load.filter(|load| Load::is_exact(*load));
            has_unknown_load |= plan.load.is_some() && set.load.is_none();
        }
    }
    (sets, has_unknown_load)
}

/// Whether some sets have a load and others don't, which is usually a misplaced
/// comma.
pub(super) fn has_mixed_loads(sets: &[Set]) -> bool {
    sets.iter().any(|set| set.load.is_some()) && sets.iter().any(|set| set.load.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sets::parse_sets;

    fn sets(text: &str) -> Vec<Set> {
        parse_sets(text).unwrap()
    }

    #[test]
    fn a_result_beats_every_mark() {
        assert_eq!(status_of(&Did::Faulty, Some(Mark::Skipped)), Status::Done);
        assert_eq!(
            status_of(&Did::Absent, Some(Mark::Skipped)),
            Status::Skipped
        );
        assert_eq!(status_of(&Did::Absent, Some(Mark::Open)), Status::Planned);
        assert_eq!(status_of(&Did::Absent, None), Status::Planned);
    }

    #[test]
    fn loads_come_from_the_set_in_the_same_position() {
        let planned = sets("5/side 100kg, 8/side 80kg");

        let (result, has_unknown_load) =
            resolve_result(Did::Sets(sets("5, 8 70kg, 6")), &planned, Status::Done);

        assert_eq!(result, sets("5/side 100kg, 8/side 70kg, 6/side 80kg"));
        assert!(!has_unknown_load);
    }

    #[test]
    fn each_comes_from_the_plan() {
        let planned = sets("8 12kg each");

        let (result, _) = resolve_result(Did::Sets(sets("8 14kg, 8")), &planned, Status::Done);

        assert_eq!(result, sets("8 14kg each, 8 12kg each"));
    }

    #[test]
    fn done_as_written_leaves_out_optional_sets() {
        let (result, _) = resolve_result(Did::Absent, &sets("2-3x8"), Status::Done);

        assert_eq!(result, sets("2x8"));
    }

    #[test]
    fn a_planned_range_leaves_the_load_unknown() {
        let planned = sets("8 60-70kg");

        let (result, has_unknown_load) =
            resolve_result(Did::Sets(sets("8")), &planned, Status::Done);

        assert_eq!(result, sets("8"));
        assert!(has_unknown_load);
    }

    #[test]
    fn a_faulty_result_is_not_the_plan() {
        let (result, _) = resolve_result(Did::Faulty, &sets("8"), Status::Done);

        assert_eq!(result, Vec::new());
    }

    #[test]
    fn mixed_loads() {
        assert!(has_mixed_loads(&sets("8, 8, 6 80kg")));
        assert!(!has_mixed_loads(&sets("8, 8, 6, 80kg")));
        assert!(!has_mixed_loads(&sets("8, 8, 6")));
    }
}
