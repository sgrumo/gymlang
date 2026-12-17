//! Runs the shared tests of the specification, and checks that the examples
//! and the snippets in SPEC.md are valid.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gymlang::{File, ParseError};
use serde::Serialize;
use serde_json::{Map, Value, json};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn shared_suite() -> io::Result<String> {
    fs::read_to_string(root().join("tests/canonical.yaml"))
}

#[test]
fn shared_tests() {
    let suite: Map<String, Value> = serde_saphyr::from_str(&shared_suite().unwrap()).unwrap();
    let tests = suite["tests"].as_object().unwrap();
    let mut failures = Vec::new();

    for (name, test) in tests {
        let file = gymlang::parse(test["source"].as_str().unwrap());
        let got = serde_json::to_value(&file).unwrap();
        // A test without `blocks` is only about its errors and warnings.
        let keys: &[_] = if test.get("blocks").is_some() {
            &["metadata", "notes", "blocks", "errors", "warnings"]
        } else {
            &["errors", "warnings"]
        };
        for key in keys {
            let empty = if *key == "metadata" {
                json!({})
            } else {
                json!([])
            };
            let want = test.get(key).unwrap_or(&empty);
            let got = got.get(key).unwrap_or(&empty);
            if want != got {
                failures.push(format!("{name}, {key}:\n  want {want}\n  got  {got}"));
            }
        }
    }

    assert_ne!(tests.len(), 0);
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// Runs a suite of tests with `files`, which expect a list under `key` or an
/// `error`.
fn run_list_suite<T: Serialize>(
    suite: &str,
    key: &str,
    work_out: impl Fn(&[File]) -> Result<Vec<T>, ParseError>,
) -> Vec<String> {
    let path = root().join("tests").join(suite);
    let suite: Map<String, Value> =
        serde_saphyr::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let tests = suite["tests"].as_object().unwrap();
    let mut failures = Vec::new();

    for (name, test) in tests {
        let sources = test["files"].as_array().unwrap();
        let files: Vec<_> = sources
            .iter()
            .map(|source| gymlang::parse(source.as_str().unwrap()))
            .collect();
        for file in &files {
            assert_eq!(file.errors(), [], "{name}");
        }
        let want = test.get("error").unwrap_or_else(|| &test[key]);
        let got = match work_out(&files) {
            Ok(list) => serde_json::to_value(list).unwrap(),
            Err(error) => json!(error.code()),
        };
        if *want != got {
            failures.push(format!("{name}:\n  want {want}\n  got  {got}"));
        }
    }

    assert_ne!(tests.len(), 0);
    failures
}

#[test]
fn shared_progression_tests() {
    let failures = run_list_suite("progression.yaml", "next", gymlang::next_loads);

    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn shared_total_load_tests() {
    let failures = run_list_suite("total-load.yaml", "total", gymlang::total_loads);

    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn shared_trend_tests() {
    let failures = run_list_suite("trends.yaml", "trends", gymlang::trends);

    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn examples_have_no_problems() {
    let examples: Vec<_> = fs::read_dir(root().join("examples")).unwrap().collect();

    for example in &examples {
        let path = example.as_ref().unwrap().path();
        let file = gymlang::parse(&fs::read_to_string(&path).unwrap());

        assert_eq!(file.errors(), [], "{}", path.display());
        assert_eq!(file.warnings(), [], "{}", path.display());
    }
    assert_ne!(examples.len(), 0);
}

#[test]
fn snippets_in_the_spec_have_no_errors() {
    let spec = fs::read_to_string(root().join("SPEC.md")).unwrap();
    // Every second piece is inside a fence. One with a language tag, or the
    // outline of the data model, isn't gymlang.
    let snippets: Vec<_> = spec
        .split("```")
        .skip(1)
        .step_by(2)
        .filter_map(|snippet| snippet.strip_prefix('\n'))
        .filter(|snippet| !snippet.starts_with("file "))
        .collect();

    for snippet in &snippets {
        assert_eq!(gymlang::parse(snippet).errors(), [], "{snippet}");
    }
    assert_ne!(snippets.len(), 0);
}

/// Splices pieces of valid files together at random: whatever comes in, the
/// parser returns.
#[test]
fn never_panics() {
    let chars: Vec<_> = shared_suite()
        .unwrap()
        .chars()
        .chain("–×€\u{a0}\u{feff}".chars())
        .collect();
    // A fixed seed makes every run the same.
    let mut seed: usize = 1;
    let mut random = |below: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % below
    };

    for _ in 0..50_000 {
        let mut text = String::new();
        for _ in 0..=random(6) {
            let start = random(chars.len());
            text.extend(chars.iter().skip(start).take(random(24)));
        }
        let file = gymlang::parse(&text);

        assert!(serde_json::to_string(&file).is_ok(), "{text}");
    }
}
