//! What was lifted in total.

use chrono::NaiveDate;
use serde::Serialize;

use super::file::Name;
use super::set::Weight;

/// The total load of every set of an exercise that was done.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TotalLoads {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) date: Option<NaiveDate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) session: Option<Name>,
    pub(crate) exercise: Name,
    pub(crate) loads: Vec<Option<Weight>>,
}

impl TotalLoads {
    /// Returns the date of the session, if it has one.
    #[must_use]
    pub const fn date(&self) -> Option<NaiveDate> {
        self.date
    }

    /// Returns the name of the session, if it has one.
    #[must_use]
    pub const fn session(&self) -> Option<&Name> {
        self.session.as_ref()
    }

    /// Returns the name of the exercise, or its main name if it has aliases.
    #[must_use]
    pub const fn exercise(&self) -> &Name {
        &self.exercise
    }

    /// Returns one total per set of the result, or `None` for a set whose total
    /// is unknown.
    #[must_use]
    pub fn loads(&self) -> &[Option<Weight>] {
        &self.loads
    }
}
