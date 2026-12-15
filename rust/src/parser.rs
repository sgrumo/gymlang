//! Lines, and how they nest into blocks, sessions and exercises.

mod heading;
mod outcome;

use std::collections::HashSet;
use std::mem;

use serde_json::{Map, Value};

use crate::error::{ParseError, Problem, Warning};
use crate::model::file::{Block, Exercise, File, Mark, Name, Session, Status};
use crate::model::set::{Load, Set};
use crate::progress::parse_progress;
use crate::scanner::{Scanner, normalize};
use crate::sets::parse_sets;
use heading::{read_mark, read_session};
use outcome::{Did, has_mixed_loads, resolve_result, status_of};

const FENCE: &str = "---";

/// Reads a gymlang file.
///
/// Parsing never fails. Lines that can't be read are reported in
/// [`File::errors`], and everything else is returned.
///
/// # Examples
///
/// ```
/// let file = gymlang::parse("Squat: 3x8 82,5kg");
///
/// assert_eq!(file.errors()[0].line(), 1);
/// assert_eq!(file.errors()[0].kind().code(), "decimal-comma");
/// ```
#[must_use]
pub fn parse(source: &str) -> File {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut parser = Parser::default();
    let body_start = parser.read_front_matter(source);
    for (index, line) in source.lines().enumerate().skip(body_start) {
        parser.line = index + 1;
        parser.read_line(strip_comment(line).trim());
    }
    parser.finish()
}

/// Cuts a comment, which starts at the beginning of the line or after a space.
/// Links survive because their `//` follows a colon.
fn strip_comment(line: &str) -> &str {
    line.match_indices("//")
        .map(|(at, _)| line.split_at(at).0)
        .find(|before| before.chars().next_back().is_none_or(char::is_whitespace))
        .unwrap_or(line)
}

/// The file so far, and the block, session and exercise that lines go into.
#[derive(Default)]
struct Parser {
    file: File,
    /// Exercises with a usable entry in `maxes`.
    maxes: HashSet<Name>,
    line: usize,
    block: Option<Block>,
    session: Option<OpenSession>,
    exercise: Option<OpenExercise>,
    /// Set after a faulty exercise line: what is attached to it is skipped too.
    skipping: bool,
}

#[derive(Default)]
struct OpenSession {
    session: Session,
    /// Absent when exercises come before any session line.
    line: Option<usize>,
    warned_undated: bool,
}

struct OpenExercise {
    exercise: Exercise,
    line: usize,
    did: Did,
    has_warmup: bool,
    has_progress: bool,
}

impl Parser {
    /// Reads the front matter and returns how many lines it takes.
    fn read_front_matter(&mut self, source: &str) -> usize {
        self.line = 1;
        let mut lines = source.lines();
        if lines.next().is_none_or(|line| line.trim() != FENCE) {
            return 0;
        }
        let total = lines.clone().count();
        let yaml: Vec<_> = lines.take_while(|line| line.trim() != FENCE).collect();
        if yaml.len() == total {
            self.error(ParseError::BadFrontMatter(
                "there is no closing `---`".to_owned(),
            ));
            return 1;
        }
        if yaml.iter().any(|line| !line.trim().is_empty()) {
            match serde_saphyr::from_str::<Map<String, Value>>(&yaml.join("\n")) {
                Ok(metadata) => self.file.metadata = metadata,
                Err(error) => self.error(ParseError::BadFrontMatter(error.to_string())),
            }
        }
        self.maxes = read_maxes(&self.file.metadata);
        yaml.len() + 2
    }

    fn read_line(&mut self, line: &str) {
        if line.is_empty() {
            return;
        }
        if let Some(name) = line.strip_prefix('=') {
            self.open_block(name.trim());
        } else if let Some(heading) = line.strip_prefix('#') {
            self.open_session(heading.trim());
        } else if let Some(note) = line.strip_prefix('>') {
            self.add_note(note.trim());
        } else if let Some((keyword, text)) = read_keyword(line) {
            self.add_detail(keyword, text);
        } else {
            self.open_exercise(line);
        }
    }

    fn open_block(&mut self, name: &str) {
        self.close_block();
        let name = (!name.is_empty()).then(|| name.to_owned());
        self.block = Some(Block {
            name,
            ..Block::default()
        });
    }

    fn open_session(&mut self, heading: &str) {
        self.close_session();
        let (session, errors) = read_session(heading);
        for error in errors {
            self.error(error);
        }
        self.session = Some(OpenSession {
            session,
            line: Some(self.line),
            warned_undated: false,
        });
    }

    fn open_exercise(&mut self, line: &str) {
        let joined = line.strip_prefix('+');
        if joined.is_some() && self.skipping {
            return;
        }
        let has_exercise_above = self.exercise.is_some();
        self.close_exercise();
        let exercise = match joined {
            Some(_) if !has_exercise_above => Err(ParseError::NoExercise),
            _ => read_exercise(joined.unwrap_or(line).trim(), joined.is_some()),
        };
        match exercise {
            Ok(exercise) => {
                self.exercise = Some(OpenExercise {
                    exercise,
                    line: self.line,
                    did: Did::Absent,
                    has_warmup: false,
                    has_progress: false,
                });
            }
            Err(error) => {
                self.error(error);
                self.skipping = true;
            }
        }
    }

    /// Adds a note to the nearest exercise, session or block above.
    fn add_note(&mut self, note: &str) {
        if self.skipping || note.is_empty() {
            return;
        }
        let notes = if let Some(open) = &mut self.exercise {
            &mut open.exercise.notes
        } else if let Some(open) = &mut self.session {
            &mut open.session.notes
        } else if let Some(block) = &mut self.block {
            &mut block.notes
        } else {
            &mut self.file.notes
        };
        notes.push(note.to_owned());
    }

    fn add_detail(&mut self, keyword: Keyword, text: &str) {
        if self.skipping {
            return;
        }
        // `take` moves the exercise out of `self`, so that `self.error` can be
        // called while the exercise is being changed.
        let Some(mut open) = self.exercise.take() else {
            self.error(ParseError::NoExercise);
            return;
        };
        let added = match keyword {
            Keyword::Did => self.add_result(&mut open, text),
            Keyword::Warmup => open.add_warmup(text),
            Keyword::Progress => open.add_progress(text),
        };
        if let Err(error) = added {
            self.error(error);
        }
        self.exercise = Some(open);
    }

    fn add_result(&mut self, open: &mut OpenExercise, text: &str) -> Result<(), ParseError> {
        if !matches!(open.did, Did::Absent) {
            return Err(ParseError::DuplicateLine);
        }
        // Stays this way if reading fails: the exercise was done, but not as
        // written.
        open.did = Did::Faulty;
        if open.exercise.mark == Some(Mark::Skipped) {
            self.error(ParseError::ConflictingMark);
        }
        let sets = parse_sets(text)?;
        if !sets.iter().all(Set::is_exact) {
            return Err(ParseError::InexactResult);
        }
        open.did = Did::Sets(sets);
        Ok(())
    }

    /// Works out the status and the result, now that all details are known.
    fn close_exercise(&mut self) {
        self.skipping = false;
        let Some(OpenExercise {
            mut exercise,
            line,
            did,
            ..
        }) = self.exercise.take()
        else {
            return;
        };
        let session = self.session.get_or_insert_default();
        exercise.status = status_of(&did, exercise.mark.or(session.session.mark));
        let (result, has_unknown_load) = resolve_result(did, &exercise.sets, exercise.status);
        exercise.result = result;

        if uses_percent(&exercise) && !self.maxes.contains(&exercise.name) {
            self.file
                .warnings
                .push(Problem::new(line, Warning::UnknownMax));
        }
        let lists = [&exercise.sets, &exercise.warmup, &exercise.result];
        if has_unknown_load || lists.into_iter().any(|sets| has_mixed_loads(sets)) {
            self.file
                .warnings
                .push(Problem::new(line, Warning::UnknownLoad));
        }
        let is_undated = session.session.date.is_none() && exercise.status == Status::Done;
        if is_undated && !mem::replace(&mut session.warned_undated, true) {
            let line = session.line.unwrap_or(line);
            self.file
                .warnings
                .push(Problem::new(line, Warning::UndatedResult));
        }
        session.session.exercises.push(exercise);
    }

    fn close_session(&mut self) {
        self.close_exercise();
        if let Some(open) = self.session.take() {
            self.block
                .get_or_insert_default()
                .sessions
                .push(open.session);
        }
    }

    fn close_block(&mut self) {
        self.close_session();
        self.file.blocks.extend(self.block.take());
    }

    fn finish(mut self) -> File {
        self.close_block();
        // Warnings come up when an exercise closes, which can be out of order.
        self.file.warnings.sort_by_key(Problem::line);
        self.file
    }

    fn error(&mut self, error: ParseError) {
        self.file.errors.push(Problem::new(self.line, error));
    }
}

impl OpenExercise {
    fn add_warmup(&mut self, text: &str) -> Result<(), ParseError> {
        if mem::replace(&mut self.has_warmup, true) {
            return Err(ParseError::DuplicateLine);
        }
        self.exercise.warmup = parse_sets(text)?;
        Ok(())
    }

    fn add_progress(&mut self, text: &str) -> Result<(), ParseError> {
        if mem::replace(&mut self.has_progress, true) {
            return Err(ParseError::DuplicateLine);
        }
        self.exercise.progress = Some(parse_progress(text, &self.exercise.sets)?);
        Ok(())
    }
}

/// Returns the exercises whose entry in `maxes` is an exact weight.
fn read_maxes(metadata: &Map<String, Value>) -> HashSet<Name> {
    let is_weight = |max: &Value| {
        let text = max.as_str().map(normalize).unwrap_or_default();
        let mut scanner = Scanner::new(&text);
        matches!(scanner.exact_weight(), Ok(Some(_))) && scanner.is_empty()
    };
    let maxes = metadata.get("maxes").and_then(Value::as_object);
    maxes
        .into_iter()
        .flatten()
        .filter(|(_, max)| is_weight(max))
        .map(|(name, _)| Name::new(name))
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keyword {
    Did,
    Warmup,
    Progress,
}

impl Keyword {
    fn new(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "did" => Some(Self::Did),
            "warmup" => Some(Self::Warmup),
            "progress" => Some(Self::Progress),
            _ => None,
        }
    }
}

/// Splits a detail line such as `did: 8, 8, 6`.
fn read_keyword(line: &str) -> Option<(Keyword, &str)> {
    let (name, text) = line.split_once(':')?;
    Some((Keyword::new(name.trim())?, text))
}

/// Reads an exercise line, after any `+`.
fn read_exercise(text: &str, is_superset: bool) -> Result<Exercise, ParseError> {
    let (mark, text) = read_mark(text)?;
    let (name, sets) = text.split_once(':').ok_or(ParseError::MissingColon)?;
    let name = name.trim();
    if name.is_empty() || Keyword::new(name).is_some() {
        return Err(ParseError::BadName);
    }
    let sets = if sets.trim().is_empty() {
        Vec::new()
    } else {
        parse_sets(sets)?
    };
    Ok(Exercise {
        name: Name::new(name),
        superset: is_superset,
        mark,
        status: Status::Planned,
        sets,
        warmup: Vec::new(),
        result: Vec::new(),
        progress: None,
        notes: Vec::new(),
    })
}

fn uses_percent(exercise: &Exercise) -> bool {
    [&exercise.sets, &exercise.warmup, &exercise.result]
        .into_iter()
        .flatten()
        .any(|set| matches!(set.load, Some(Load::Percent(_))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(source: &str) -> Vec<(usize, &'static str)> {
        parse(source)
            .errors()
            .iter()
            .map(|error| (error.line(), error.kind().code()))
            .collect()
    }

    #[test]
    fn comments_need_a_space_before_them() {
        assert_eq!(strip_comment("A: 5 // note"), "A: 5 ");
        assert_eq!(strip_comment("// all of it"), "");
        assert_eq!(strip_comment("> https://a.b // x"), "> https://a.b ");
        assert_eq!(strip_comment("> https://a.b"), "> https://a.b");
    }

    #[test]
    fn notes_go_to_the_nearest_thing_above() {
        let file = parse("> file\n= B\n> block\n# S\n> session\nA: 5\n> exercise");

        let block = &file.blocks()[0];
        let session = &block.sessions()[0];
        assert_eq!(file.notes(), ["file"]);
        assert_eq!(block.notes(), ["block"]);
        assert_eq!(session.notes(), ["session"]);
        assert_eq!(session.exercises()[0].notes(), ["exercise"]);
    }

    #[test]
    fn windows_files_read_the_same() {
        let unix = "---\ntitle: T\n---\n# [x] 2026-12-15 A\nSquat: 5 100kg\n  did: 4\n";

        let windows = format!("\u{feff}{}", unix.replace('\n', "\r\n"));

        assert_eq!(parse(&windows), parse(unix));
        assert_eq!(codes(unix), vec![]);
    }

    #[test]
    fn broken_front_matter_is_reported_and_skipped() {
        assert_eq!(
            codes("---\na: [1\n---\nSquat: 5"),
            [(1, "bad-front-matter")]
        );
        assert_eq!(
            codes("---\njust text\n---\nSquat: 5"),
            [(1, "bad-front-matter")]
        );
        assert_eq!(codes("---\nSquat: 5"), [(1, "bad-front-matter")]);
        assert_eq!(codes("---\n---\nSquat: 5"), vec![]);
    }

    #[test]
    fn only_weights_count_as_maxes() {
        let file =
            parse("---\nmaxes: {A: 100kg, B: 100, C: heavy}\n---\na: 5 80%\nB: 5 80%\nC: 5 80%");

        let lines: Vec<_> = file.warnings().iter().map(Problem::line).collect();
        assert_eq!(lines, [5, 6]);
    }

    #[test]
    fn a_detail_after_a_lone_superset_is_not_reported_twice() {
        assert_eq!(codes("+ A: 5\n  did: 5"), [(1, "no-exercise")]);
    }

    #[test]
    fn reserved_and_empty_names() {
        assert_eq!(
            codes("A: 5\n+ did: 5\n: 5"),
            [(2, "bad-name"), (3, "bad-name")]
        );
    }
}
