//! Command-line checker for gymlang files.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;

use gymlang::{Change, File, NextLoad};

const USAGE: &str = "\
usage: gymlang FILE...        report errors and warnings
       gymlang --json FILE    print the parsed file as JSON
       gymlang --next FILE... print the next load of each exercise";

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
        [flag, paths @ ..] if flag == "--next" && !paths.is_empty() => print_next(paths),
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

/// Prints the next loads, or only the errors if there are any: a misread line
/// could lead to the wrong load.
fn print_next(paths: &[String]) -> io::Result<ExitCode> {
    let files: Vec<_> = paths
        .iter()
        .map(|path| read(path))
        .collect::<Result<_, _>>()?;
    let mut stdout = io::stdout().lock();
    for (path, file) in paths.iter().zip(&files) {
        print_errors(&mut stdout, path, file)?;
    }
    if files.iter().any(|file| !file.errors().is_empty()) {
        return Ok(exit_code(true));
    }
    match gymlang::next_loads(&files) {
        Ok(next_loads) => {
            for next in next_loads {
                writeln!(stdout, "{}", describe(&next))?;
            }
            Ok(exit_code(false))
        }
        Err(error) => {
            writeln!(stdout, "error: these files don't fit together: {error}")?;
            Ok(exit_code(true))
        }
    }
}

/// Writes a line such as `Upper, Bench press: up to 72.5kg`.
fn describe(next: &NextLoad) -> String {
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
