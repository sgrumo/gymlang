//! Groups of exercises done against the clock.

use serde::Serialize;

use super::file::{Mark, Status};
use super::set::Seconds;

/// A group of exercises done against the clock. The exercises are in the
/// session, and point here with [`Exercise::group`](crate::Exercise::group).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TimedGroup {
    #[serde(flatten)]
    pub(crate) format: Format,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mark: Option<Mark>,
    pub(crate) status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) result: Option<Score>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

impl TimedGroup {
    /// Returns how the clock is used.
    #[must_use]
    pub const fn format(&self) -> Format {
        self.format
    }

    /// Returns the group's own mark, as written.
    #[must_use]
    pub const fn mark(&self) -> Option<Mark> {
        self.mark
    }

    /// Returns whether it is planned, done or skipped.
    #[must_use]
    pub const fn status(&self) -> Status {
        self.status
    }

    /// Returns what was reached. It can be absent on a group that is done, when
    /// it was only marked, or when its `did:` line could not be read.
    #[must_use]
    pub const fn result(&self) -> Option<Score> {
        self.result
    }

    /// Returns the notes about the whole group.
    #[must_use]
    pub fn notes(&self) -> &[String] {
        &self.notes
    }
}

/// How a timed group uses the clock.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "format", rename_all = "kebab-case")]
pub enum Format {
    /// As many rounds as possible.
    Amrap {
        /// How long it goes on.
        time: Seconds,
    },
    /// Every minute on the minute.
    Emom {
        /// How long it goes on.
        time: Seconds,
    },
    /// As fast as possible.
    ForTime {
        /// The number of rounds, if it is given.
        #[serde(skip_serializing_if = "Option::is_none")]
        rounds: Option<u32>,
        /// When to stop at the latest.
        #[serde(skip_serializing_if = "Option::is_none")]
        cap: Option<Seconds>,
    },
}

/// The result of a timed group.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Score {
    /// How long it took. Only for [`Format::ForTime`].
    Time {
        /// The time.
        time: Seconds,
    },
    /// How far it went.
    Rounds {
        /// Full rounds.
        rounds: u32,
        /// Repetitions of the round after those, if they are given.
        #[serde(skip_serializing_if = "Option::is_none")]
        reps: Option<u32>,
    },
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::model::set::Amount;

    #[test]
    fn the_format_is_part_of_the_group() {
        let group = TimedGroup {
            format: Format::ForTime {
                rounds: Some(3),
                cap: Some(Seconds(Amount::Exact(600.0))),
            },
            mark: None,
            status: Status::Done,
            result: Some(Score::Rounds {
                rounds: 2,
                reps: None,
            }),
            notes: Vec::new(),
        };

        let written = serde_json::to_value(group).unwrap();

        let expected = json!({
            "format": "for-time",
            "rounds": 3,
            "cap": 600,
            "status": "done",
            "result": {"rounds": 2},
        });
        assert_eq!(written, expected);
    }
}
