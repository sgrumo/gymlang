//! A web page with a chart for each exercise.

use std::collections::HashSet;
use std::io::{self, Write};

use serde::Serialize;

use crate::error::ParseError;
use crate::model::file::{File, Name};
use crate::model::total_load::TotalLoads;
use crate::model::trend::Trend;
use crate::total_load::total_loads;
use crate::trend::trends;

/// The whole page. It loads nothing from the internet, so it works offline and
/// the training data stays on the computer.
const PAGE: &str = include_str!("chart.html");

/// A web page with a chart for each exercise.
#[derive(Debug, Serialize)]
pub struct Chart {
    trends: Vec<Trend>,
    /// Exercises that were done but have no trend.
    left_out: Vec<Name>,
    /// Whether something was done in a session without a date.
    undated: bool,
}

impl Chart {
    /// Works out what the page shows, from all the files together.
    ///
    /// # Errors
    ///
    /// Returns [`ParseError::BadAlias`] when the aliases of the files contradict
    /// each other.
    pub fn new(files: &[File]) -> Result<Self, ParseError> {
        let trends = trends(files)?;
        let totals = total_loads(files)?;
        let mut seen: HashSet<_> = trends.iter().map(Trend::exercise).collect();
        let left_out = totals
            .iter()
            .map(TotalLoads::exercise)
            .filter(|name| seen.insert(name))
            .cloned()
            .collect();
        let undated = totals.iter().any(|total| total.date().is_none());
        Ok(Self {
            trends,
            left_out,
            undated,
        })
    }

    /// Writes the whole page as HTML.
    ///
    /// # Errors
    ///
    /// Returns the error of `output` when it can't be written to.
    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        // A `</script>` in a name would end the data early. In JSON, `<` only
        // occurs inside strings, where it can be escaped.
        let data = serde_json::to_string(self)?.replace('<', "\\u003c");
        output.write_all(PAGE.replace("{{data}}", &data).as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart(source: &str) -> Chart {
        Chart::new(&[crate::parser::parse(source)]).unwrap()
    }

    #[test]
    fn exercises_without_a_trend_are_named_once() {
        let chart = chart("# [x] 2026-12-01\nSquat: 5 100kg\nPlank: 30s\nplank: 40s");

        let names: Vec<_> = chart.left_out.iter().map(Name::as_str).collect();
        assert_eq!(names, ["Plank"]);
        assert_eq!(chart.trends.len(), 1);
        assert!(!chart.undated);
    }

    #[test]
    fn undated_sessions_are_noticed() {
        assert!(chart("# [x] Upper\nSquat: 5 100kg").undated);
    }

    #[test]
    fn names_cannot_break_out_of_the_data() {
        let chart = chart("# [x] 2026-12-01\n</script><b>Squat: 5 100kg");
        let mut page = Vec::new();

        chart.write(&mut page).unwrap();

        let page = String::from_utf8(page).unwrap();
        assert!(page.contains("003c/script>"), "{page}");
        assert!(!page.contains("</script><b>"), "{page}");
        assert!(!page.contains("{{data}}"), "{page}");
    }
}
