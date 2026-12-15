//! Timed groups, such as `AMRAP 12min`, and their results.

use crate::error::ParseError;
use crate::model::set::Seconds;
use crate::model::timed::{Format, Score};
use crate::scanner::{Scanner, normalize};

const MAX_ROUNDS: u32 = 100;

const FORMAT_SYNTAX: ParseError = ParseError::BadTimed(
    "a timed group is written `AMRAP 12min`, `EMOM 10min`, `For time` or `5 rounds for time`, \
     and the last two can end with `, cap 10min`",
);
const SCORE_SYNTAX: ParseError = ParseError::BadTimed(
    "the result of a timed group is written `7 rounds`, `7 rounds + 12 reps` or `45 reps`, or as \
     a time such as 6:42 if it was for time",
);

/// Reads what follows the `*` and the mark.
///
/// # Errors
///
/// Returns [`ParseError::BadTimed`], or [`ParseError::MinutesAsM`] for a time in
/// metres.
pub(crate) fn parse_format(text: &str) -> Result<Format, ParseError> {
    let text = normalize(text);
    let mut scanner = Scanner::new(&text);
    let format = if scanner.eat("amrap ") {
        let time = read_time(&mut scanner, FORMAT_SYNTAX)?;
        Format::Amrap { time }
    } else if scanner.eat("emom ") {
        let time = read_time(&mut scanner, FORMAT_SYNTAX)?;
        Format::Emom { time }
    } else {
        let rounds = read_count(&mut scanner, "round").map_err(|_| FORMAT_SYNTAX)?;
        let in_range = rounds.is_none_or(|rounds| (1..=MAX_ROUNDS).contains(&rounds));
        scanner.eat(" ");
        if !in_range || !scanner.eat("for time") {
            return Err(FORMAT_SYNTAX);
        }
        let cap = read_cap(&mut scanner)?;
        Format::ForTime { rounds, cap }
    };
    scanner.is_empty().then_some(format).ok_or(FORMAT_SYNTAX)
}

fn read_cap(scanner: &mut Scanner<'_>) -> Result<Option<Seconds>, ParseError> {
    if scanner.is_empty() {
        return Ok(None);
    }
    scanner.eat(" ");
    if !scanner.eat(",") {
        return Err(FORMAT_SYNTAX);
    }
    scanner.eat(" ");
    if !scanner.eat("cap ") {
        return Err(FORMAT_SYNTAX);
    }
    read_time(scanner, FORMAT_SYNTAX).map(Some)
}

/// Reads the result of a group in this format.
///
/// # Errors
///
/// Returns [`ParseError::BadTimed`] when it can't be read or doesn't suit the
/// format, or [`ParseError::MinutesAsM`] for a time in metres.
pub(crate) fn parse_score(text: &str, format: Format) -> Result<Score, ParseError> {
    let text = normalize(text);
    let mut scanner = Scanner::new(&text);
    let rounds = read_count(&mut scanner, "round").map_err(|_| SCORE_SYNTAX)?;
    if rounds.is_some() {
        scanner.eat(" ");
        if scanner.eat("+") {
            scanner.eat(" ");
            if scanner.is_empty() {
                return Err(SCORE_SYNTAX);
            }
        }
    }
    let reps = read_count(&mut scanner, "rep").map_err(|_| SCORE_SYNTAX)?;
    let score = if rounds.is_some() || reps.is_some() {
        Score::Rounds {
            rounds: rounds.unwrap_or(0),
            reps,
        }
    } else {
        let time = read_time(&mut scanner, SCORE_SYNTAX)?;
        match format {
            Format::ForTime { .. } => Score::Time { time },
            Format::Amrap { .. } | Format::Emom { .. } => return Err(SCORE_SYNTAX),
        }
    };
    scanner.is_empty().then_some(score).ok_or(SCORE_SYNTAX)
}

/// Reads `7 rounds` or `1 round`, where `unit` is the word in singular.
fn read_count(scanner: &mut Scanner<'_>, unit: &str) -> Result<Option<u32>, ParseError> {
    let mut ahead = *scanner;
    let Some(count) = ahead.integer()? else {
        return Ok(None);
    };
    ahead.eat(" ");
    if !ahead.eat(unit) {
        return Ok(None);
    }
    ahead.eat("s");
    *scanner = ahead;
    Ok(Some(count))
}

/// Reads a time, and turns every fault but the one about metres into `syntax`.
fn read_time(scanner: &mut Scanner<'_>, syntax: ParseError) -> Result<Seconds, ParseError> {
    match scanner.time_span() {
        Ok(Some(time)) => Ok(time),
        Err(ParseError::MinutesAsM) => Err(ParseError::MinutesAsM),
        Ok(None) | Err(_) => Err(syntax),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::set::Amount;

    const fn seconds(value: f64) -> Seconds {
        Seconds(Amount::Exact(value))
    }

    #[test]
    fn every_format() {
        let expected = [
            (
                "AMRAP 12min",
                Format::Amrap {
                    time: seconds(720.0),
                },
            ),
            (
                "emom 10:00",
                Format::Emom {
                    time: seconds(600.0),
                },
            ),
            (
                "For time",
                Format::ForTime {
                    rounds: None,
                    cap: None,
                },
            ),
            (
                "1 round for time , cap 5 min",
                Format::ForTime {
                    rounds: Some(1),
                    cap: Some(seconds(300.0)),
                },
            ),
        ];
        for (text, format) in expected {
            assert_eq!(parse_format(text), Ok(format), "{text}");
        }
    }

    #[test]
    fn faulty_formats() {
        for text in [
            "",
            "Fran",
            "AMRAP",
            "AMRAP 12",
            "AMRAP 10-12min",
            "AMRAP 12min fast",
            "5 rounds",
            "0 rounds for time",
            "for timed",
            "for time, cap",
            "for time cap 5min",
            "1234567890 rounds for time",
        ] {
            assert_eq!(parse_format(text), Err(FORMAT_SYNTAX), "{text}");
        }
        assert_eq!(parse_format("AMRAP 12m"), Err(ParseError::MinutesAsM));
    }

    #[test]
    fn scores_suit_the_format() {
        let amrap = Format::Amrap {
            time: seconds(720.0),
        };
        let for_time = Format::ForTime {
            rounds: None,
            cap: None,
        };
        let rounds = |rounds, reps| Ok(Score::Rounds { rounds, reps });

        assert_eq!(parse_score("7 rounds", amrap), rounds(7, None));
        assert_eq!(parse_score("7 rounds+12 reps", amrap), rounds(7, Some(12)));
        assert_eq!(parse_score("1 round 1 rep", for_time), rounds(1, Some(1)));
        assert_eq!(parse_score("45 reps", for_time), rounds(0, Some(45)));
        let time = seconds(402.0);
        assert_eq!(parse_score("6:42", for_time), Ok(Score::Time { time }));
        assert_eq!(parse_score("6:42", amrap), Err(SCORE_SYNTAX));
    }

    #[test]
    fn faulty_scores() {
        let for_time = Format::ForTime {
            rounds: None,
            cap: None,
        };
        for text in [
            "",
            "7",
            "7 rounds +",
            "7 rounds 12",
            "7-8 rounds",
            "7 roundss",
            "rounds",
            "6:42 rx",
        ] {
            assert_eq!(parse_score(text, for_time), Err(SCORE_SYNTAX), "{text}");
        }
        assert_eq!(parse_score("6m", for_time), Err(ParseError::MinutesAsM));
    }
}
