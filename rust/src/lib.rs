//! Reference parser for gymlang, a plain-text format for training.
//!
//! The format is defined in `SPEC.md` at the root of the repository. [`parse`]
//! never fails: it returns everything it could read, together with the errors
//! and warnings it found. Serializing the returned [`File`] gives the data
//! model of the specification. [`next_loads`] works out what to lift next,
//! [`total_loads`] what was lifted in total, and [`trends`] how that changes over
//! time. [`Chart`] draws the trends on a web page.
//!
//! # Examples
//!
//! ```
//! use gymlang::{Status, parse};
//!
//! let file = parse("Squat: 3x5 100kg\n  did: 5, 5, 4");
//! let squat = &file.blocks()[0].sessions()[0].exercises()[0];
//!
//! assert_eq!(squat.name().as_str(), "Squat");
//! assert_eq!(squat.status(), Status::Done);
//! assert_eq!(squat.result().len(), 3);
//! ```

mod aliases;
mod chart;
mod error;
mod maxes;
mod model;
mod next_load;
mod parser;
mod progress;
mod scanner;
mod sets;
mod timed;
mod timeline;
mod total_load;
mod trend;

pub use chart::Chart;
pub use error::{ParseError, Problem, Warning};
pub use model::file::{Block, Exercise, File, Mark, Name, Session, Status};
pub use model::progress::{Change, Deload, NextLoad, Progress, Rule};
pub use model::set::{
    Amount, Distance, DistanceUnit, Effort, Load, Seconds, Set, Tempo, Weight, WeightUnit,
};
pub use model::timed::{Format, Score, TimedGroup};
pub use model::total_load::TotalLoads;
pub use model::trend::{Trend, TrendPoint};
pub use next_load::next_loads;
pub use parser::parse;
pub use total_load::total_loads;
pub use trend::trends;
