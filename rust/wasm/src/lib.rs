//! gymlang for the browser.
//!
//! Every function takes the text of files and returns JSON or HTML as text,
//! which JavaScript reads faster than objects built one field at a time. An `Err`
//! is thrown in JavaScript, as a string that explains the problem to a person.

use std::fmt::Display;

use gymlang::{Chart, File, Problem};
use serde::Serialize;
use wasm_bindgen::prelude::wasm_bindgen;

/// Returns the parsed file, in the data model of the specification.
///
/// # Errors
///
/// Returns a message when the file can't be written as JSON.
#[wasm_bindgen]
pub fn parse(source: &str) -> Result<String, String> {
    to_json(&gymlang::parse(source))
}

/// Returns `{errors, warnings}`, two lists of `{line, message}`.
///
/// # Errors
///
/// Returns a message when the lists can't be written as JSON.
#[wasm_bindgen]
pub fn check(source: &str) -> Result<String, String> {
    let file = gymlang::parse(source);
    to_json(&Report {
        errors: file.errors().iter().map(Entry::new).collect(),
        warnings: file.warnings().iter().map(Entry::new).collect(),
    })
}

/// Returns the list of next loads of the specification. Files with errors can
/// lead to wrong loads, so check them first.
///
/// # Errors
///
/// Returns a message when the two files contradict each other.
#[wasm_bindgen]
pub fn next_loads(program: &str, log: &str) -> Result<String, String> {
    to_json(&gymlang::next_loads(&read(program, log)).map_err(message)?)
}

/// Returns a web page with a chart for each exercise.
///
/// # Errors
///
/// Returns a message when the two files contradict each other.
#[wasm_bindgen]
pub fn chart_page(program: &str, log: &str) -> Result<String, String> {
    let mut page = Vec::new();
    let chart = Chart::new(&read(program, log)).map_err(message)?;
    chart.write(&mut page).map_err(message)?;
    String::from_utf8(page).map_err(message)
}

/// The errors and warnings of a file, with the text that explains them.
#[derive(Serialize)]
struct Report {
    errors: Vec<Entry>,
    warnings: Vec<Entry>,
}

#[derive(Serialize)]
struct Entry {
    line: usize,
    message: String,
}

impl Entry {
    fn new<Kind: Display>(problem: &Problem<Kind>) -> Self {
        Self {
            line: problem.line(),
            message: problem.kind().to_string(),
        }
    }
}

fn read(program: &str, log: &str) -> [File; 2] {
    [gymlang::parse(program), gymlang::parse(log)]
}

fn to_json(value: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(message)
}

fn message(error: impl Display) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const PROGRAM: &str = "# Upper\nBench press: 3x5 70kg\n  progress: linear +2.5kg";
    const LOG: &str = "# [x] 2026-12-07 Upper\nBench press: 3x5 70kg";

    fn value(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn parsing_gives_the_data_model() {
        let file = value(&parse(LOG).unwrap());

        let session = &file["blocks"][0]["sessions"][0];
        assert_eq!(session["name"], "Upper");
        assert_eq!(session["exercises"][0]["status"], "done");
    }

    #[test]
    fn problems_are_explained() {
        let report = value(&check("Squat: 5\nBench: 3x8 rest 2m").unwrap());

        let error = json!({"line": 2, "message": "`m` means metres; write minutes as `min`"});
        assert_eq!(report, json!({"errors": [error], "warnings": []}));
    }

    #[test]
    fn the_program_and_the_log_are_read_together() {
        let next = value(&next_loads(PROGRAM, LOG).unwrap());

        assert_eq!(next[0]["change"], "increase");
        assert_eq!(next[0]["loads"][0], json!({"value": 72.5, "unit": "kg"}));
    }

    #[test]
    fn the_page_holds_the_trends() {
        let page = chart_page(PROGRAM, LOG).unwrap();

        assert!(page.contains(r#""exercise":"Bench press""#), "{page}");
    }

    #[test]
    fn files_that_contradict_each_other_are_an_error() {
        let one = "---\naliases: {Bench press: Bench}\n---";
        let other = "---\naliases: {Leg press: Bench}\n---";

        let error = next_loads(one, other).unwrap_err();

        assert!(error.contains("already belongs to"), "{error}");
    }
}
