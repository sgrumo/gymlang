//! Lines, and how they nest into blocks, sessions and exercises.

mod heading;
mod outcome;

use std::collections::HashSet;
use std::mem;

use serde_json::{Map, Value};

use crate::aliases::Aliases;
use crate::error::{ParseError, Problem, Warning};
use crate::model::file::{Block, Exercise, File, Mark, Name, Session, Status};
use crate::model::set::{Load, Set, Weight};
use crate::model::timed::TimedGroup;
use crate::progress::parse_progress;
use crate::scanner::{Scanner, bad_item, normalize};
use crate::sets::{check_commas, parse_sets};
use crate::timed::{parse_format, parse_score};
use heading::{read_block, read_mark, read_session};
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

/// The file so far, and the block, session, timed group and exercise that lines
/// go into.
#[derive(Default)]
struct Parser {
    file: File,
    aliases: Aliases,
    /// Main names of the exercises with a usable entry in `maxes`.
    maxes: HashSet<Name>,
    line: usize,
    block: Option<Block>,
    session: Option<OpenSession>,
    group: Option<OpenGroup>,
    exercise: Option<OpenExercise>,
    skipping: Skipping,
}

/// What a faulty line takes along.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Skipping {
    #[default]
    Nothing,
    /// The details, notes and supersets of a faulty exercise.
    Exercise,
    /// Everything in a faulty timed group.
    Group,
}

#[derive(Default)]
struct OpenSession {
    session: Session,
    /// Absent when exercises come before any session line.
    line: Option<usize>,
    /// The first line about something that happened.
    first_record: Option<usize>,
}

impl OpenSession {
    fn record(&mut self, line: usize) {
        let first = self.first_record.map_or(line, |first| first.min(line));
        self.first_record = Some(first);
    }
}

struct OpenGroup {
    group: TimedGroup,
    line: usize,
    has_result: bool,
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
        match Aliases::read([&self.file.metadata]) {
            Ok(aliases) => self.aliases = aliases,
            Err(error) => self.error(error),
        }
        self.maxes = read_maxes(&self.file.metadata, &self.aliases);
        yaml.len() + 2
    }

    fn read_line(&mut self, line: &str) {
        if line.is_empty() {
            return;
        }
        if let Some(heading) = line.strip_prefix('=') {
            self.open_block(heading.trim());
        } else if let Some(heading) = line.strip_prefix('#') {
            self.open_session(heading.trim());
        } else if let Some(format) = line.strip_prefix('*') {
            self.open_group(format.trim());
        } else if let Some(note) = line.strip_prefix('>') {
            self.add_note(note.trim());
        } else if let Some((keyword, text)) = read_keyword(line) {
            let added = match keyword {
                Keyword::Bodyweight => self.add_bodyweight(text),
                Keyword::Detail(detail) => self.add_detail(detail, text),
            };
            if let Err(error) = added {
                self.error(error);
            }
        } else {
            self.open_exercise(line);
        }
    }

    fn open_block(&mut self, heading: &str) {
        self.close_block();
        let (block, error) = read_block(heading);
        if let Some(error) = error {
            self.error(error);
        }
        self.block = Some(block);
    }

    /// Whether lines go into a repeated block, which is only a plan.
    fn is_repeated(&self) -> bool {
        self.block
            .as_ref()
            .is_some_and(|block| block.repeat.is_some())
    }

    /// Takes a mark away in a repeated block, and reports it.
    fn check_mark(&mut self, mark: Option<Mark>) -> Option<Mark> {
        let is_misplaced = mark.is_some() && self.is_repeated();
        if is_misplaced {
            self.error(ParseError::LogInRepeat);
        }
        mark.filter(|_| !is_misplaced)
    }

    fn open_session(&mut self, heading: &str) {
        self.close_session();
        let (mut session, errors) = read_session(heading);
        for error in errors {
            self.error(error);
        }
        if self.is_repeated() && (session.mark.is_some() || session.date.is_some()) {
            self.error(ParseError::LogInRepeat);
            session.mark = None;
            session.date = None;
            session.time = None;
        }
        self.session = Some(OpenSession {
            session,
            line: Some(self.line),
            first_record: None,
        });
    }

    /// Opens a timed group, or only closes the one above for a lone `*`.
    fn open_group(&mut self, text: &str) {
        self.close_group();
        if text.is_empty() {
            return;
        }
        let group = read_mark(text).and_then(|(mark, text)| Ok((mark, parse_format(text)?)));
        match group {
            Ok((mark, format)) => {
                let mark = self.check_mark(mark);
                let session = self.session.get_or_insert_default();
                let status = status_of(&Did::Absent, mark.or(session.session.mark));
                self.group = Some(OpenGroup {
                    group: TimedGroup {
                        format,
                        mark,
                        status,
                        result: None,
                        notes: Vec::new(),
                    },
                    line: self.line,
                    has_result: false,
                });
            }
            Err(error) => {
                self.error(error);
                self.skipping = Skipping::Group;
            }
        }
    }

    fn open_exercise(&mut self, line: &str) {
        let joined = line.strip_prefix('+');
        match self.skipping {
            Skipping::Group => return,
            Skipping::Exercise if joined.is_some() => return,
            Skipping::Exercise | Skipping::Nothing => {}
        }
        let has_exercise_above = self.exercise.is_some();
        self.close_exercise();
        let exercise = match joined {
            Some(_) if !has_exercise_above => Err(ParseError::NoExercise),
            _ => read_exercise(joined.unwrap_or(line).trim(), joined.is_some()),
        };
        match exercise {
            Ok(mut exercise) => {
                exercise.mark = self.check_mark(exercise.mark);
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
                self.skipping = Skipping::Exercise;
            }
        }
    }

    /// Adds a note to the nearest exercise, timed group, session or block above.
    fn add_note(&mut self, note: &str) {
        if self.skipping != Skipping::Nothing || note.is_empty() {
            return;
        }
        let notes = if let Some(open) = &mut self.exercise {
            &mut open.exercise.notes
        } else if let Some(open) = &mut self.group {
            &mut open.group.notes
        } else if let Some(open) = &mut self.session {
            &mut open.session.notes
        } else if let Some(block) = &mut self.block {
            &mut block.notes
        } else {
            &mut self.file.notes
        };
        notes.push(note.to_owned());
    }

    /// Adds a detail to the open exercise, or a result to the open timed group.
    fn add_detail(&mut self, detail: Detail, text: &str) -> Result<(), ParseError> {
        if self.skipping != Skipping::Nothing {
            return Ok(());
        }
        if detail == Detail::Did && self.is_repeated() {
            return Err(ParseError::LogInRepeat);
        }
        // `take` moves the exercise out of `self`, so that `self.error` can be
        // called while the exercise is being changed.
        let Some(mut open) = self.exercise.take() else {
            return match detail {
                Detail::Did => self.add_score(text),
                Detail::Warmup | Detail::Progress => Err(ParseError::NoExercise),
            };
        };
        let added = if self.group.is_some() {
            Err(ParseError::TimedDetail)
        } else {
            match detail {
                Detail::Did => self.add_result(&mut open, text),
                Detail::Warmup => open.add_warmup(text),
                Detail::Progress => open.add_progress(text),
            }
        };
        self.exercise = Some(open);
        added
    }

    /// Adds a bodyweight to the session. It isn't about the exercise above, so it
    /// is read even when that one is faulty.
    fn add_bodyweight(&mut self, text: &str) -> Result<(), ParseError> {
        if self.is_repeated() {
            return Err(ParseError::LogInRepeat);
        }
        let weight = read_bodyweight(text)?;
        let open = self.session.get_or_insert_default();
        if open.session.bodyweight.is_some() {
            return Err(ParseError::DuplicateLine);
        }
        open.session.bodyweight = Some(weight);
        open.record(self.line);
        Ok(())
    }

    /// Adds a result to the open timed group.
    fn add_score(&mut self, text: &str) -> Result<(), ParseError> {
        let Some(open) = &mut self.group else {
            return Err(ParseError::NoExercise);
        };
        if mem::replace(&mut open.has_result, true) {
            return Err(ParseError::DuplicateLine);
        }
        // Stays this way if reading fails, as with exercises.
        open.group.status = Status::Done;
        let is_conflicting = open.group.mark == Some(Mark::Skipped);
        let score = parse_score(text, open.group.format);
        open.group.result = score.as_ref().ok().copied();
        if is_conflicting {
            self.error(ParseError::ConflictingMark);
        }
        score.map(|_| ())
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
        if self.skipping == Skipping::Exercise {
            self.skipping = Skipping::Nothing;
        }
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
        if let Some(open) = &self.group {
            exercise.group = Some(session.session.groups.len());
            exercise.status = exercise
                .mark
                .map_or(open.group.status, |mark| status_of(&did, Some(mark)));
        } else {
            exercise.status = status_of(&did, exercise.mark.or(session.session.mark));
        }
        // The result of a timed group is with the group.
        let has_unknown_load = exercise.group.is_none() && {
            let (result, has_unknown_load) = resolve_result(did, &exercise.sets, exercise.status);
            exercise.result = result;
            has_unknown_load
        };

        if uses_percent(&exercise) && !self.maxes.contains(self.aliases.resolve(&exercise.name)) {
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
        if exercise.status == Status::Done {
            session.record(self.group.as_ref().map_or(line, |open| open.line));
        }
        session.session.exercises.push(exercise);
    }

    fn close_group(&mut self) {
        self.close_exercise();
        self.skipping = Skipping::Nothing;
        if let Some(open) = self.group.take() {
            let session = self.session.get_or_insert_default();
            if open.group.status == Status::Done {
                session.record(open.line);
            }
            session.session.groups.push(open.group);
        }
    }

    fn close_session(&mut self) {
        self.close_group();
        if let Some(open) = self.session.take() {
            if let (None, Some(line)) = (open.session.date, open.first_record) {
                let line = open.line.unwrap_or(line);
                self.file
                    .warnings
                    .push(Problem::new(line, Warning::UndatedResult));
            }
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

/// Reads `78.5kg`.
fn read_bodyweight(text: &str) -> Result<Weight, ParseError> {
    let text = normalize(text);
    check_commas(&text)?;
    let mut scanner = Scanner::new(&text);
    let weight = scanner.exact_weight()?;
    weight
        .filter(|weight| scanner.is_empty() && weight.value > 0.0)
        .ok_or_else(|| bad_item("bodyweight is one weight with its unit, as in 78.5kg"))
}

/// Returns the main names of the exercises whose entry in `maxes` is an exact
/// weight.
fn read_maxes(metadata: &Map<String, Value>, aliases: &Aliases) -> HashSet<Name> {
    let is_weight = |max: &Value| {
        max.as_str().map(normalize).is_some_and(|text| {
            let mut scanner = Scanner::new(&text);
            matches!(scanner.exact_weight(), Ok(Some(_))) && scanner.is_empty()
        })
    };
    let maxes = metadata.get("maxes").and_then(Value::as_object);
    maxes
        .into_iter()
        .flatten()
        .filter(|(_, max)| is_weight(max))
        .map(|(name, _)| aliases.resolve(&Name::new(name.trim())).clone())
        .collect()
}

/// The reserved words that start a line.
#[derive(Debug, Clone, Copy)]
enum Keyword {
    Bodyweight,
    Detail(Detail),
}

/// The lines that belong to the exercise above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Detail {
    Did,
    Warmup,
    Progress,
}

impl Keyword {
    fn new(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "bodyweight" => Some(Self::Bodyweight),
            "did" => Some(Self::Detail(Detail::Did)),
            "warmup" => Some(Self::Detail(Detail::Warmup)),
            "progress" => Some(Self::Detail(Detail::Progress)),
            _ => None,
        }
    }
}

/// Splits a line such as `did: 8, 8, 6`.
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
        group: None,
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
    fn a_faulty_exercise_does_not_hide_the_bodyweight() {
        let file = parse("# 2026-12-15\nA: oops\nbodyweight: 80kg\n  did: 5");

        assert!(file.blocks()[0].sessions()[0].bodyweight().is_some());
        assert_eq!(file.errors().len(), 1);
    }

    #[test]
    fn a_faulty_group_ends_where_a_group_would() {
        for end in ["*", "* AMRAP 5min", "#", "="] {
            let file = parse(&format!("* Fran\nA: 5\nB: 5\n{end}\nC: 5"));

            let names: Vec<_> = file
                .blocks()
                .iter()
                .flat_map(Block::sessions)
                .flat_map(Session::exercises)
                .map(|exercise| exercise.name().as_str())
                .collect();
            assert_eq!(names, ["C"], "{end}");
            assert_eq!(file.errors().len(), 1, "{end}");
        }
    }

    #[test]
    fn reserved_and_empty_names() {
        assert_eq!(
            codes("A: 5\n+ did: 5\n: 5"),
            [(2, "bad-name"), (3, "bad-name")]
        );
    }
}
