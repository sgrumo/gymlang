//! How the loads of an exercise change over time.

use chrono::NaiveDate;
use serde::Serialize;

use super::file::Name;
use super::set::Weight;

/// The loads of one exercise, day by day.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trend {
    pub(crate) exercise: Name,
    pub(crate) points: Vec<TrendPoint>,
}

impl Trend {
    /// Returns the name of the exercise, or its main name if it has aliases.
    #[must_use]
    pub const fn exercise(&self) -> &Name {
        &self.exercise
    }

    /// Returns one point per day, in the order of the dates. There is at least
    /// one, and all weights are in the same unit.
    #[must_use]
    pub fn points(&self) -> &[TrendPoint] {
        &self.points
    }
}

/// The best sets of one day.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct TrendPoint {
    pub(crate) date: NaiveDate,
    pub(crate) heaviest: Weight,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) one_rep_max: Option<Weight>,
}

impl TrendPoint {
    /// Returns the day.
    #[must_use]
    pub const fn date(&self) -> NaiveDate {
        self.date
    }

    /// Returns the highest total load.
    #[must_use]
    pub const fn heaviest(&self) -> Weight {
        self.heaviest
    }

    /// Returns the highest estimate of the one-rep max, if a set allows one.
    #[must_use]
    pub const fn one_rep_max(&self) -> Option<Weight> {
        self.one_rep_max
    }
}
