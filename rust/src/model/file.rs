//! Files, blocks, sessions and exercises.

use std::hash::{Hash, Hasher};

use chrono::{NaiveDate, NaiveTime};
use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

use super::is_false;
use super::progress::Progress;
use super::set::{Set, Weight};
use super::timed::TimedGroup;
use crate::error::{ParseError, Problem, Warning};

/// A parsed file.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct File {
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub(crate) metadata: Map<String, Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) blocks: Vec<Block>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) errors: Vec<Problem<ParseError>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) warnings: Vec<Problem<Warning>>,
}

impl File {
    /// Returns the front matter, with unknown keys included.
    #[must_use]
    pub const fn metadata(&self) -> &Map<String, Value> {
        &self.metadata
    }

    /// Returns the notes above the first block and session.
    #[must_use]
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Returns the blocks in file order. Sessions outside any block are in one
    /// with no name.
    #[must_use]
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Returns the errors in line order.
    #[must_use]
    pub fn errors(&self) -> &[Problem<ParseError>] {
        &self.errors
    }

    /// Returns the warnings in line order.
    #[must_use]
    pub fn warnings(&self) -> &[Problem<Warning>] {
        &self.warnings
    }
}

/// A week, a phase, or any other group of sessions.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Block {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) repeat: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) sessions: Vec<Session>,
}

impl Block {
    /// Returns the name, if the block has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Returns how many times the block is done, if it is repeated. Its sessions
    /// are listed once.
    #[must_use]
    pub const fn repeat(&self) -> Option<u32> {
        self.repeat
    }

    /// Returns the notes about the whole block.
    #[must_use]
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Returns the sessions in file order.
    #[must_use]
    pub fn sessions(&self) -> &[Session] {
        &self.sessions
    }
}

/// One training session.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Session {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<Name>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) date: Option<NaiveDate>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "hours_and_minutes"
    )]
    pub(crate) time: Option<NaiveTime>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mark: Option<Mark>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bodyweight: Option<Weight>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) groups: Vec<TimedGroup>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) exercises: Vec<Exercise>,
}

#[expect(clippy::ref_option, reason = "serde requires this signature")]
fn hours_and_minutes<S: Serializer>(
    time: &Option<NaiveTime>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    time.map(|time| time.format("%H:%M").to_string())
        .serialize(serializer)
}

impl Session {
    /// Returns the name, if the session has one.
    #[must_use]
    pub const fn name(&self) -> Option<&Name> {
        self.name.as_ref()
    }

    /// Returns the date. A date alone doesn't mean the session happened.
    #[must_use]
    pub const fn date(&self) -> Option<NaiveDate> {
        self.date
    }

    /// Returns the time of day, to the minute.
    #[must_use]
    pub const fn time(&self) -> Option<NaiveTime> {
        self.time
    }

    /// Returns the mark as written. The status of each exercise already takes
    /// it into account.
    #[must_use]
    pub const fn mark(&self) -> Option<Mark> {
        self.mark
    }

    /// Returns the bodyweight written in this session. It holds for later
    /// sessions too, until the next one.
    #[must_use]
    pub const fn bodyweight(&self) -> Option<Weight> {
        self.bodyweight
    }

    /// Returns the timed groups in file order.
    #[must_use]
    pub fn groups(&self) -> &[TimedGroup] {
        &self.groups
    }

    /// Returns the notes about the whole session.
    #[must_use]
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Returns the exercises in file order, with those in timed groups.
    #[must_use]
    pub fn exercises(&self) -> &[Exercise] {
        &self.exercises
    }
}

/// One exercise of a session, with what was planned and what was done.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Exercise {
    pub(crate) name: Name,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) group: Option<usize>,
    #[serde(skip_serializing_if = "is_false")]
    pub(crate) superset: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mark: Option<Mark>,
    pub(crate) status: Status,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) sets: Vec<Set>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) warmup: Vec<Set>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) result: Vec<Set>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) progress: Option<Progress>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

impl Exercise {
    /// Returns the name.
    #[must_use]
    pub const fn name(&self) -> &Name {
        &self.name
    }

    /// Returns the position of its timed group in [`Session::groups`], if it is
    /// in one.
    #[must_use]
    pub const fn group(&self) -> Option<usize> {
        self.group
    }

    /// Returns whether it is joined to the exercise above it.
    #[must_use]
    pub const fn is_superset(&self) -> bool {
        self.superset
    }

    /// Returns the exercise's own mark, as written.
    #[must_use]
    pub const fn mark(&self) -> Option<Mark> {
        self.mark
    }

    /// Returns whether it is planned, done or skipped.
    #[must_use]
    pub const fn status(&self) -> Status {
        self.status
    }

    /// Returns the planned sets, one entry per set.
    #[must_use]
    pub fn sets(&self) -> &[Set] {
        &self.sets
    }

    /// Returns the warm-up sets, one entry per set.
    #[must_use]
    pub fn warmup(&self) -> &[Set] {
        &self.warmup
    }

    /// Returns what was done, one entry per set. It can be empty on an exercise
    /// that is done: when its `did:` line could not be read, or when the result
    /// is with its timed group.
    #[must_use]
    pub fn result(&self) -> &[Set] {
        &self.result
    }

    /// Returns the progression rule, if there is one.
    #[must_use]
    pub const fn progress(&self) -> Option<&Progress> {
        self.progress.as_ref()
    }

    /// Returns the notes about the exercise.
    #[must_use]
    pub fn notes(&self) -> &[String] {
        &self.notes
    }
}

/// The name of an exercise or a session. Two names are equal when they match
/// after ignoring case and repeated spaces.
#[derive(Debug, Clone)]
pub struct Name {
    written: String,
    key: String,
}

impl Name {
    pub(crate) fn new(written: &str) -> Self {
        let words: Vec<_> = written.split_whitespace().collect();
        Self {
            written: written.to_owned(),
            key: words.join(" ").to_lowercase(),
        }
    }

    /// Returns the name as written in the file.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.written
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl Eq for Name {}

// A `HashSet` finds a value by hash first, so equal names must hash equally.
impl Hash for Name {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key.hash(state);
    }
}

impl Serialize for Name {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.written)
    }
}

/// A mark in square brackets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    /// `[x]`, done as written.
    Done,
    /// `[-]`, skipped.
    Skipped,
    /// `[ ]`, not done yet.
    Open,
}

/// Where an exercise stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Not done yet.
    Planned,
    /// Done, with a result.
    Done,
    /// Skipped on purpose.
    Skipped,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_without_case_and_repeated_spaces() {
        let written = Name::new("Bench  Press");

        assert_eq!(written, Name::new("bench press"));
        assert_ne!(written, Name::new("bench"));
        assert_eq!(written.as_str(), "Bench  Press");
    }

    #[test]
    fn session_time_serializes_without_seconds() {
        let session = Session {
            time: NaiveTime::from_hms_opt(7, 5, 0),
            ..Session::default()
        };

        let written = serde_json::to_value(session).unwrap();

        assert_eq!(written, serde_json::json!({"time": "07:05"}));
    }
}
