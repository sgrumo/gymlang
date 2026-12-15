//! Blocks and sessions: names, repeats, marks, dates and times.

use chrono::{NaiveDate, NaiveTime};

use crate::error::ParseError;
use crate::model::file::{Block, Mark, Name, Session};
use crate::scanner::{Scanner, normalize};

/// Reads what follows the `=` of a block line. The block always opens, with the
/// whole text as its name if the repeat is faulty.
pub(super) fn read_block(heading: &str) -> (Block, Option<ParseError>) {
    let (name, last_part) = heading.rsplit_once(',').unwrap_or(("", heading));
    let (name, repeat, error) = match read_repeat(last_part) {
        Ok(Some(repeat)) => (name.trim_end(), Some(repeat), None),
        Ok(None) => (heading, None, None),
        Err(error) => (heading, None, Some(error)),
    };
    let block = Block {
        name: (!name.is_empty()).then(|| name.to_owned()),
        repeat,
        ..Block::default()
    };
    (block, error)
}

/// Reads `repeat 4`. Returns `None` when the text doesn't start with that word.
fn read_repeat(text: &str) -> Result<Option<u32>, ParseError> {
    let text = normalize(text);
    let mut scanner = Scanner::new(&text);
    if !scanner.eat("repeat") || !scanner.at_boundary() {
        return Ok(None);
    }
    scanner.eat(" ");
    let times = scanner.integer().map_err(|_| ParseError::BadRepeat)?;
    times
        .filter(|times| scanner.is_empty() && (2..=100).contains(times))
        .map(Some)
        .ok_or(ParseError::BadRepeat)
}

/// Reads what follows the `#` of a session line. The session always opens, so
/// that its exercises don't end up in the one above.
pub(super) fn read_session(heading: &str) -> (Session, Vec<ParseError>) {
    let mut session = Session::default();
    let mut errors = Vec::new();
    let mut name = heading;
    match read_mark(heading) {
        Ok((mark, rest)) => {
            session.mark = mark;
            name = rest;
        }
        Err(error) => errors.push(error),
    }
    match read_date(name) {
        Ok((date, time, rest)) => {
            session.date = date;
            session.time = time;
            name = rest;
        }
        Err(error) => errors.push(error),
    }
    session.name = (!name.is_empty()).then(|| Name::new(name));
    (session, errors)
}

/// Splits a mark off the front of a line.
///
/// # Errors
///
/// Returns [`ParseError::BadMark`] when the line starts with a square bracket
/// that isn't a mark.
pub(super) fn read_mark(text: &str) -> Result<(Option<Mark>, &str), ParseError> {
    let Some(inside) = text.strip_prefix('[') else {
        return Ok((None, text));
    };
    let (symbol, rest) = inside.split_once(']').ok_or(ParseError::BadMark)?;
    let mark = match symbol {
        "x" | "X" => Mark::Done,
        "-" | "–" => Mark::Skipped,
        " " => Mark::Open,
        _ => return Err(ParseError::BadMark),
    };
    Ok((Some(mark), rest.trim_start()))
}

type Dated<'a> = (Option<NaiveDate>, Option<NaiveTime>, &'a str);

/// Splits a date, and a time after it, off the front of a session line.
fn read_date(text: &str) -> Result<Dated<'_>, ParseError> {
    let (word, rest) = split_word(text);
    if !looks_like_date(word) {
        return Ok((None, None, text));
    }
    let date = parse_date(word).ok_or(ParseError::BadDate)?;
    let (word, after) = split_word(rest);
    if !word.contains(':') || !word.bytes().all(|b| b.is_ascii_digit() || b == b':') {
        return Ok((Some(date), None, rest));
    }
    let time = parse_time(word).ok_or(ParseError::BadDate)?;
    Ok((Some(date), Some(time), after))
}

fn split_word(text: &str) -> (&str, &str) {
    text.split_once(char::is_whitespace)
        .map_or((text, ""), |(word, rest)| (word, rest.trim_start()))
}

/// Whether the word starts with a day, a month and a four-digit year in some
/// order. Two-digit years don't count, because `5/3/1` is a training program.
fn looks_like_date(word: &str) -> bool {
    let is_separator = |c| matches!(c, '-' | '/' | '.');
    let end = word
        .find(|c: char| !c.is_ascii_digit() && !is_separator(c))
        .unwrap_or(word.len());
    let lengths: Vec<_> = word
        .split_at(end)
        .0
        .split(is_separator)
        .map(str::len)
        .collect();
    matches!(lengths.as_slice(), [4, 1 | 2, 1 | 2] | [1 | 2, 1 | 2, 4])
}

/// chrono accepts `2026-1-5` too, so the length is checked first.
fn parse_date(word: &str) -> Option<NaiveDate> {
    (word.len() == 10).then(|| NaiveDate::parse_from_str(word, "%Y-%m-%d").ok())?
}

fn parse_time(word: &str) -> Option<NaiveTime> {
    (word.len() == 5).then(|| NaiveTime::parse_from_str(word, "%H:%M").ok())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name_and_errors(heading: &str) -> (Option<String>, Vec<ParseError>) {
        let (session, errors) = read_session(heading);
        assert_eq!(session.date(), None, "{heading}");
        (session.name().map(|name| name.as_str().to_owned()), errors)
    }

    #[test]
    fn the_last_part_of_a_block_can_repeat_it() {
        let read = |heading| {
            let (block, error) = read_block(heading);
            (block.name().map(str::to_owned), block.repeat(), error)
        };
        let named = |name: &str| Some(name.to_owned());

        assert_eq!(read(""), (None, None, None));
        assert_eq!(read("A, b , Repeat 4"), (named("A, b"), Some(4), None));
        assert_eq!(read("repeat 4"), (None, Some(4), None));
        assert_eq!(read("A, repeats"), (named("A, repeats"), None, None));
        for heading in ["A, repeat", "A, repeat 1", "A, repeat 4 times", "repeat A"] {
            let expected = (named(heading), None, Some(ParseError::BadRepeat));
            assert_eq!(read(heading), expected);
        }
    }

    #[test]
    fn a_full_heading() {
        let (session, errors) = read_session("[x] 2026-12-15 18:30 Upper A");

        assert_eq!(errors, []);
        assert_eq!(session.mark(), Some(Mark::Done));
        assert_eq!(session.date(), NaiveDate::from_ymd_opt(2026, 12, 15));
        assert_eq!(session.time(), NaiveTime::from_hms_opt(18, 30, 0));
        assert_eq!(session.name(), Some(&Name::new("Upper A")));
    }

    #[test]
    fn wrong_dates_and_times_become_the_name() {
        for heading in [
            "2026-13-40 A",
            "2026-02-29 A",
            "2026-1-5 A",
            "15/12/2026 A",
            "2026-12-15T18:30 A",
            "2026-12-15 25:00 A",
            "2026-12-15 9:30 A",
        ] {
            let expected = (Some(heading.to_owned()), vec![ParseError::BadDate]);
            assert_eq!(name_and_errors(heading), expected);
        }
    }

    #[test]
    fn program_names_are_not_dates() {
        for heading in ["5/3/1 Squat", "3-2-1", "Upper 2026-12-15", "100 pull-ups"] {
            assert_eq!(name_and_errors(heading), (Some(heading.to_owned()), vec![]));
        }
    }

    #[test]
    fn marks() {
        assert_eq!(read_mark("[X] A"), Ok((Some(Mark::Done), "A")));
        assert_eq!(read_mark("[-]A"), Ok((Some(Mark::Skipped), "A")));
        assert_eq!(read_mark("[ ] A"), Ok((Some(Mark::Open), "A")));
        assert_eq!(read_mark("A"), Ok((None, "A")));
        for text in ["[] A", "[ x] A", "[y] A", "[x A"] {
            assert_eq!(read_mark(text), Err(ParseError::BadMark), "{text}");
        }
    }
}
