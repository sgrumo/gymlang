//! Progression rules.

use serde::Serialize;

use super::file::Name;
use super::set::{Load, Weight, plain_number};

/// How the load changes next time.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Progress {
    pub(crate) rule: Rule,
    pub(crate) increase: Weight,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) deload: Option<Deload>,
}

impl Progress {
    /// Returns when the load goes up.
    #[must_use]
    pub const fn rule(&self) -> Rule {
        self.rule
    }

    /// Returns the weight added to every set.
    #[must_use]
    pub const fn increase(&self) -> Weight {
        self.increase
    }

    /// Returns what happens after repeated failures, if anything.
    #[must_use]
    pub const fn deload(&self) -> Option<Deload> {
        self.deload
    }
}

/// When the load goes up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Rule {
    /// When every set reached its target.
    Linear,
    /// When every set reached the top of its range.
    Double,
}

/// A step back after repeated failures.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Deload {
    #[serde(serialize_with = "plain_number")]
    pub(crate) percent: f64,
    pub(crate) after: u32,
}

impl Deload {
    /// Returns how much of the current load is taken away, in percent.
    #[must_use]
    pub const fn percent(&self) -> f64 {
        self.percent
    }

    /// Returns how many failures in a row it takes.
    #[must_use]
    pub const fn after(&self) -> u32 {
        self.after
    }
}

/// What to lift the next time an exercise comes up.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NextLoad {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) session: Option<Name>,
    pub(crate) exercise: Name,
    pub(crate) change: Change,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) loads: Vec<Load>,
}

impl NextLoad {
    /// Returns the name of the session, if it has one.
    #[must_use]
    pub const fn session(&self) -> Option<&Name> {
        self.session.as_ref()
    }

    /// Returns the name of the exercise.
    #[must_use]
    pub const fn exercise(&self) -> &Name {
        &self.exercise
    }

    /// Returns how the load changes.
    #[must_use]
    pub const fn change(&self) -> Change {
        self.change
    }

    /// Returns one load per planned set. It is empty when the change is
    /// [`Change::Blocked`].
    #[must_use]
    pub fn loads(&self) -> &[Load] {
        &self.loads
    }
}

/// How a load changes from the last time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Change {
    /// It goes up after a success.
    Increase,
    /// It goes down after repeated failures.
    Deload,
    /// It stays as it is.
    Keep,
    /// The rule doesn't fit the sets that were planned the last time.
    Blocked,
}
