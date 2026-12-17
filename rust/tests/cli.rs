//! Runs the command-line tool.

use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, Output};

const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../examples/journal.workout");

fn gymlang(args: &[&str]) -> io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_gymlang"))
        .args(args)
        .output()
}

#[test]
fn a_valid_file_passes_in_silence() {
    let output = gymlang(&[EXAMPLE]).unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"");
}

#[test]
fn errors_are_printed_with_their_line() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("faulty.workout");
    fs::write(&path, "Squat: 5\nBench: 3x8 rest 2m\n").unwrap();

    let output = gymlang(&[path.to_str().unwrap()]).unwrap();

    let expected = format!(
        "{}:2: error: `m` means metres; write minutes as `min`\n",
        path.display()
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}

#[test]
fn json_holds_the_data_model() {
    let output = gymlang(&["--json", EXAMPLE]).unwrap();

    let file: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(file["metadata"]["title"], "Training log");
}

#[test]
fn next_loads_come_from_the_program_and_the_log() {
    let program = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../examples/upper-lower.workout"
    );

    let output = gymlang(&["--next", program, EXAMPLE]).unwrap();

    let expected = "\
Upper, Bench press: up to 72.5kg
Upper, Pull-up: stay at bw
Upper, Dumbbell curl: up to 14kg each
";
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}

#[test]
fn total_loads_include_the_body_and_both_hands() {
    let program = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../examples/upper-lower.workout"
    );

    let output = gymlang(&["--loads", program, EXAMPLE]).unwrap();

    let expected = "\
2026-12-07 Upper, Bench press: 70kg
2026-12-07 Upper, Pull-up: 78.5kg
2026-12-07 Upper, Dumbbell curl: 24kg
2026-12-10 Lower, Squat: 100kg, 85kg, 80kg
2026-12-10 Lower, Dips: 78.5kg
";
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}

#[test]
fn the_chart_is_a_page_with_the_trends() {
    let output = gymlang(&["--chart", EXAMPLE]).unwrap();

    let page = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(page.starts_with("<!DOCTYPE html>"), "{page}");
    assert!(page.contains(r#""exercise":"Squat""#), "{page}");
}

#[test]
fn chart_errors_stay_out_of_the_page() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("faulty-chart.workout");
    fs::write(&path, "# [x] 2026-12-01\nSquat: 5 80\n").unwrap();

    let output = gymlang(&["--chart", path.to_str().unwrap()]).unwrap();

    let errors = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert!(errors.contains(":2: error:"), "{errors}");
}

#[test]
fn no_next_loads_from_a_faulty_file() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("faulty-log.workout");
    fs::write(
        &path,
        "# [x] 2026-12-01 A\nSquat: 5 80kg\n  progress: linear +5kg\nBench: 5 80\n",
    )
    .unwrap();

    let output = gymlang(&["--next", path.to_str().unwrap()]).unwrap();

    let printed = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(printed.contains(":4: error:"), "{printed}");
    assert!(!printed.contains("Squat"), "{printed}");
}

#[test]
fn wrong_use_fails() {
    assert_eq!(gymlang(&["--next"]).unwrap().status.code(), Some(2));
    assert_eq!(gymlang(&["--loads"]).unwrap().status.code(), Some(2));
    assert_eq!(gymlang(&["--chart"]).unwrap().status.code(), Some(2));
    assert_eq!(gymlang(&[]).unwrap().status.code(), Some(2));
    assert_eq!(gymlang(&["--help"]).unwrap().status.code(), Some(2));
    assert_eq!(
        gymlang(&["missing.workout"]).unwrap().status.code(),
        Some(2)
    );
}
