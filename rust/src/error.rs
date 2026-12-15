//! What a parser reports about a file.

use std::fmt;

use serde::{Serialize, Serializer};

/// A line that could not be read. The variants are the error codes of the
/// specification, and the `Display` text explains the problem to a person.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// The front matter is not closed, or is not a YAML mapping.
    #[error("can't read the front matter: {0}")]
    BadFrontMatter(String),
    /// An exercise line has no colon.
    #[error("an exercise is written `Name: sets`; start a note with `>`")]
    MissingColon,
    /// An exercise has no name, or a reserved one.
    #[error("the exercise has no name, or a reserved one (did, warmup, progress, bodyweight)")]
    BadName,
    /// Square brackets hold something that is not a mark.
    #[error("a mark is [x] for done, [-] for skipped or [ ] for not done yet")]
    BadMark,
    /// The aliases can't be read, or contradict each other.
    #[error("{0}")]
    BadAlias(String),
    /// A block doesn't say properly how many times it is repeated.
    #[error("after the block's name, write `, repeat 4`, with a number from 2 to 100")]
    BadRepeat,
    /// A timed group or its result can't be read.
    #[error("{0}")]
    BadTimed(&'static str),
    /// Part of a set list can't be read, is repeated, or is out of range.
    #[error("{0}")]
    BadItem(String),
    /// A comma sits between digits outside a plain list of reps.
    #[error(
        "write decimals with a point (82.5kg), or put a space after the comma to start a new set"
    )]
    DecimalComma,
    /// A time is written in metres.
    #[error("`m` means metres; write minutes as `min`")]
    MinutesAsM,
    /// A result holds a range or an open end.
    #[error("a result is exact: no ranges, no `+`, no `max`")]
    InexactResult,
    /// A detail or a superset has no exercise above it.
    #[error(
        "there is no exercise above this line; for general warm-up work, use a name such as \
         `Easy bike`"
    )]
    NoExercise,
    /// An exercise in a timed group has a detail line.
    #[error(
        "in a timed group, `did:` goes right under the `*` line; its exercises have no details"
    )]
    TimedDetail,
    /// A second line of a kind that can be there only once.
    #[error("there is already a line like this one")]
    DuplicateLine,
    /// Something marked as skipped has a result.
    #[error("this is marked as skipped, but has a result")]
    ConflictingMark,
    /// A repeated block holds something that happened.
    #[error("a repeated block is only a plan; record dates, marks and results in a separate log")]
    LogInRepeat,
    /// The date or time of a session is wrong.
    #[error("write the date as YYYY-MM-DD and the time as HH:MM, and check that they exist")]
    BadDate,
    /// A progression rule can't be read, or doesn't fit the sets.
    #[error("{0}")]
    BadProgress(&'static str),
}

impl ParseError {
    /// Returns the code used for this error in the specification.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::BadFrontMatter(_) => "bad-front-matter",
            Self::MissingColon => "missing-colon",
            Self::BadName => "bad-name",
            Self::BadMark => "bad-mark",
            Self::BadAlias(_) => "bad-alias",
            Self::BadRepeat => "bad-repeat",
            Self::BadTimed(_) => "bad-timed",
            Self::BadItem(_) => "bad-item",
            Self::DecimalComma => "decimal-comma",
            Self::MinutesAsM => "minutes-as-m",
            Self::InexactResult => "inexact-result",
            Self::NoExercise => "no-exercise",
            Self::TimedDetail => "timed-detail",
            Self::DuplicateLine => "duplicate-line",
            Self::ConflictingMark => "conflicting-mark",
            Self::LogInRepeat => "log-in-repeat",
            Self::BadDate => "bad-date",
            Self::BadProgress(_) => "bad-progress",
        }
    }
}

impl Serialize for ParseError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

/// Something that was read, but probably isn't what the writer meant or leaves
/// a value unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Warning {
    /// A percentage is used without a one-rep max for the exercise.
    UnknownMax,
    /// Some sets have no exact load.
    UnknownLoad,
    /// Something was recorded in a session with no date.
    UndatedResult,
}

impl Warning {
    /// Returns the code used for this warning in the specification.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::UnknownMax => "unknown-max",
            Self::UnknownLoad => "unknown-load",
            Self::UndatedResult => "undated-result",
        }
    }
}

impl fmt::Display for Warning {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::UnknownMax => {
                "`%` needs a one-rep max for this exercise, under `maxes` in the front matter"
            }
            Self::UnknownLoad => {
                "some sets have no exact load; to give all sets the same one, put it after the \
                 last comma (8, 8, 6, 80kg)"
            }
            Self::UndatedResult => "this was recorded, but the session has no date",
        })
    }
}

impl Serialize for Warning {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

/// An error or a warning, and where it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem<Kind> {
    line: usize,
    #[serde(rename = "code")]
    kind: Kind,
}

impl<Kind> Problem<Kind> {
    pub(crate) const fn new(line: usize, kind: Kind) -> Self {
        Self { line, kind }
    }

    /// Returns the line number, counted from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Returns what the problem is.
    #[must_use]
    pub const fn kind(&self) -> &Kind {
        &self.kind
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn problems_serialize_as_line_and_code() {
        let error = Problem::new(3, ParseError::BadItem("can't read `oops`".to_owned()));
        let warning = Problem::new(4, Warning::UnknownMax);

        let written = serde_json::to_value((error, warning)).unwrap();

        let expected = json!([
            {"line": 3, "code": "bad-item"},
            {"line": 4, "code": "unknown-max"},
        ]);
        assert_eq!(written, expected);
    }
}
