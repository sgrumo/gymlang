//! Command-line checker for gymlang files.

mod chart;

use std::env;
use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;

use gymlang::{Change, File, NextLoad, ParseError, TotalLoads};

use chart::Chart;

const USAGE: &str = "\
usage: gymlang FILE...        report errors and warnings
       gymlang --json FILE    print the parsed file as JSON
       gymlang --next FILE... print the next load of each exercise
       gymlang --loads FILE...
                              print the total load of each set that was done
       gymlang --chart FILE... > PAGE.html
                              write a web page with a chart for each exercise";

/// Exit code for a file with errors.
const INVALID: u8 = 1;
/// Exit code for wrong arguments and unreadable files.
const FAILURE: u8 = 2;

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    run(&args).unwrap_or_else(|error| {
        // Nothing is left to do if stderr is gone too.
        let _ignored = writeln!(io::stderr(), "gymlang: {error}");
        ExitCode::from(FAILURE)
    })
}

fn run(args: &[String]) -> io::Result<ExitCode> {
    match args {
        [flag, path] if flag == "--json" => print_json(path),
        [flag, paths @ ..] if flag == "--next" && !paths.is_empty() => {
            print_list(paths, gymlang::next_loads, describe_next)
        }
        [flag, paths @ ..] if flag == "--loads" && !paths.is_empty() => {
            print_list(paths, gymlang::total_loads, describe_total)
        }
        [flag, paths @ ..] if flag == "--chart" && !paths.is_empty() => print_chart(paths),
        [first, ..] if !first.starts_with("--") => check(args),
        _ => {
            writeln!(io::stderr(), "{USAGE}")?;
            Ok(ExitCode::from(FAILURE))
        }
    }
}

fn print_json(path: &str) -> io::Result<ExitCode> {
    let file = read(path)?;
    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, &file)?;
    writeln!(stdout)?;
    Ok(exit_code(!file.errors().is_empty()))
}

/// Prints what `work_out` finds in the files, a line each, or only the errors.
fn print_list<T>(
    paths: &[String],
    work_out: impl Fn(&[File]) -> Result<Vec<T>, ParseError>,
    describe: impl Fn(&T) -> String,
) -> io::Result<ExitCode> {
    let mut stdout = io::stdout().lock();
    let Some(list) = read_together(paths, &mut stdout, work_out)? else {
        return Ok(exit_code(true));
    };
    for item in &list {
        writeln!(stdout, "{}", describe(item))?;
    }
    Ok(exit_code(false))
}

/// Prints the page with the charts. Errors go to stderr, because stdout is meant
/// to be saved as the page.
fn print_chart(paths: &[String]) -> io::Result<ExitCode> {
    let Some(chart) = read_together(paths, &mut io::stderr().lock(), Chart::new)? else {
        return Ok(exit_code(true));
    };
    chart.write(&mut io::stdout().lock())?;
    Ok(exit_code(false))
}

/// Returns what `work_out` makes of all the files. If there are errors it writes
/// those and returns `None`: a misread line could lead to a wrong load.
fn read_together<T>(
    paths: &[String],
    errors: &mut impl Write,
    work_out: impl Fn(&[File]) -> Result<T, ParseError>,
) -> io::Result<Option<T>> {
    let files: Vec<_> = paths
        .iter()
        .map(|path| read(path))
        .collect::<Result<_, _>>()?;
    for (path, file) in paths.iter().zip(&files) {
        print_errors(errors, path, file)?;
    }
    if files.iter().any(|file| !file.errors().is_empty()) {
        return Ok(None);
    }
    match work_out(&files) {
        Ok(result) => Ok(Some(result)),
        Err(error) => {
            writeln!(errors, "error: these files don't fit together: {error}")?;
            Ok(None)
        }
    }
}

/// Writes a line such as `2026-12-15 Upper, Pull-up: 88.5kg`.
fn describe_total(total: &TotalLoads) -> String {
    let mut loads: Vec<_> = total
        .loads()
        .iter()
        .map(|load| load.map_or_else(|| "unknown".to_owned(), |load| load.to_string()))
        .collect();
    loads.dedup();
    let date = total.date().map(|date| date.to_string());
    let name = total.session().map(|name| name.as_str().to_owned());
    let session: Vec<_> = date.into_iter().chain(name).collect();
    let comma = if session.is_empty() { "" } else { ", " };
    let (session, loads) = (session.join(" "), loads.join(", "));
    format!("{session}{comma}{}: {loads}", total.exercise().as_str())
}

/// Writes a line such as `Upper, Bench press: up to 72.5kg`.
fn describe_next(next: &NextLoad) -> String {
    let mut loads: Vec<_> = next.loads().iter().map(ToString::to_string).collect();
    loads.dedup();
    let loads = loads.join(", ");
    let change = match next.change() {
        Change::Increase => format!("up to {loads}"),
        Change::Deload => format!("down to {loads}"),
        Change::Keep => format!("stay at {loads}"),
        Change::Blocked => "the progress rule doesn't fit the last planned sets".to_owned(),
    };
    let exercise = next.exercise().as_str();
    next.session().map_or_else(
        || format!("{exercise}: {change}"),
        |session| format!("{}, {exercise}: {change}", session.as_str()),
    )
}

fn check(paths: &[String]) -> io::Result<ExitCode> {
    let mut stdout = io::stdout().lock();
    let mut has_errors = false;
    for path in paths {
        let file = read(path)?;
        has_errors |= !file.errors().is_empty();
        print_errors(&mut stdout, path, &file)?;
        for warning in file.warnings() {
            writeln!(
                stdout,
                "{path}:{}: warning: {}",
                warning.line(),
                warning.kind()
            )?;
        }
    }
    Ok(exit_code(has_errors))
}

fn print_errors(output: &mut impl Write, path: &str, file: &File) -> io::Result<()> {
    file.errors()
        .iter()
        .try_for_each(|error| writeln!(output, "{path}:{}: error: {}", error.line(), error.kind()))
}

fn read(path: &str) -> io::Result<File> {
    let source = fs::read_to_string(path)
        .map_err(|error| io::Error::new(error.kind(), format!("{path}: {error}")))?;
    Ok(gymlang::parse(&source))
}

fn exit_code(has_errors: bool) -> ExitCode {
    if has_errors {
        ExitCode::from(INVALID)
    } else {
        ExitCode::SUCCESS
    }
}
