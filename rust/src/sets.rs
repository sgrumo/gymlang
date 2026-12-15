//! Set lists, such as `1x5 100kg, 3x8 80kg, @8`.

use std::iter;

use crate::error::ParseError;
use crate::model::set::{Amount, Distance, Effort, Seconds, Set, Tempo};
use crate::scanner::{Scanner, bad_item, is_unit, normalize, range, unreadable};

/// Keeps a typo such as `3000000x5` from filling the memory.
const MAX_SETS: usize = 100;

/// Reads a set list and returns one entry per set.
///
/// # Errors
///
/// Returns the first problem on the line.
pub(crate) fn parse_sets(text: &str) -> Result<Vec<Set>, ParseError> {
    let text = normalize(text);
    check_commas(&text)?;

    let mut sets = Vec::new();
    let mut shared = Set::default();
    let mut has_optional = false;
    for item in text.split(',').map(str::trim) {
        if item.is_empty() {
            return Err(bad_item("a set is missing before or after a comma"));
        }
        match parse_work(item)? {
            Some(_) if has_optional => {
                return Err(bad_item("no sets can follow a range of sets such as 3-4x8"));
            }
            Some((count, set)) => {
                let optional = Set {
                    optional: true,
                    ..set.clone()
                };
                has_optional = count.optional > 0;
                sets.extend(iter::repeat_n(set, count.required));
                sets.extend(iter::repeat_n(optional, count.optional));
            }
            None => parse_shared(item, &mut shared)?,
        }
    }
    if sets.is_empty() {
        return Err(bad_item("there are no reps, time or distance on this line"));
    }
    for set in &mut sets {
        fill_missing(set, &shared);
    }
    Ok(sets)
}

/// Gives a set the shared values it doesn't have itself.
fn fill_missing(set: &mut Set, shared: &Set) {
    set.load = set.load.or(shared.load);
    set.effort = set.effort.or(shared.effort);
    set.rest = set.rest.or(shared.rest);
    if set.tempo.is_none() {
        set.tempo.clone_from(&shared.tempo);
    }
}

/// Refuses `82,5kg`, which would otherwise be 82 reps and then 5 kg. A comma
/// between two digits is fine only in a plain list of reps such as `8,8,6` or
/// `10/8,9/8`.
pub(crate) fn check_commas(text: &str) -> Result<(), ParseError> {
    let items = text.split(',');
    for (before, after) in items.clone().zip(items.skip(1)) {
        let touches_digits = before.ends_with(|c: char| c.is_ascii_digit())
            && after.starts_with(|c: char| c.is_ascii_digit());
        if !touches_digits {
            continue;
        }
        let is_plain = before
            .trim()
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'/');
        // Other faults, such as a backwards range, are reported when the item is
        // read.
        let quantity = Scanner::new(after).quantity(|unit| is_unit(unit).then_some(()));
        let has_unit = matches!(quantity, Ok(Some(_)));
        if !is_plain || has_unit {
            return Err(ParseError::DecimalComma);
        }
    }
    Ok(())
}

/// How many sets an item stands for.
struct Count {
    required: usize,
    optional: usize,
}

/// Reads an item with work in it and returns how many sets it stands for.
/// Returns `None` for an item that only holds values to share.
fn parse_work(item: &str) -> Result<Option<(Count, Set)>, ParseError> {
    let mut scanner = Scanner::new(item);
    let count = parse_count(&mut scanner)?;
    let mut set = Set::default();

    if let Some(time) = scanner.duration()? {
        let left = if scanner.eat("+") {
            open_end(time.amount())?
        } else {
            time.amount()
        };
        let right = |scanner: &mut Scanner<'_>| Ok(scanner.duration()?.map(Seconds::amount));
        let (amount, per_side) = parse_sides(&mut scanner, left, right)?;
        set.time = Some(Seconds(amount));
        set.per_side = per_side;
    } else if let Some(Distance { value, unit }) = scanner.distance()? {
        let right = |scanner: &mut Scanner<'_>| {
            let right = scanner.distance()?.filter(|right| right.unit == unit);
            Ok(right.map(|right| right.value))
        };
        let (value, per_side) = parse_sides(&mut scanner, value, right)?;
        set.distance = Some(Distance { value, unit });
        set.per_side = per_side;
    } else if let Some(left) = parse_reps(&mut scanner)? {
        let right =
            |scanner: &mut Scanner<'_>| Ok(scanner.integer()?.map(f64::from).map(Amount::Exact));
        let (reps, per_side) = parse_sides(&mut scanner, left, right)?;
        set.reps = Some(reps);
        set.per_side = per_side;
    } else if count.is_some() {
        return Err(unreadable(item));
    } else {
        return Ok(None);
    }
    end_word(&mut scanner, item)?;

    while !scanner.is_empty() {
        // A second measure, as in `5km 25min`.
        if let Some(time) = scanner.duration()? {
            fill(&mut set.time, time, "time")?;
        } else if let Some(distance) = scanner.distance()? {
            fill(&mut set.distance, distance, "distance")?;
        } else {
            parse_setting(&mut scanner, &mut set)?;
        }
        end_word(&mut scanner, item)?;
    }
    let count = count.unwrap_or(Count {
        required: 1,
        optional: 0,
    });
    Ok(Some((count, set)))
}

/// Reads what follows the work of the left side: `/side`, or the work of the
/// right side in the form that `read_right` accepts. Returns the work, and
/// whether it is per side.
fn parse_sides(
    scanner: &mut Scanner<'_>,
    left: Amount,
    read_right: impl Fn(&mut Scanner<'_>) -> Result<Option<Amount>, ParseError>,
) -> Result<(Amount, bool), ParseError> {
    if scanner.eat("/side") {
        return Ok((left, true));
    }
    if !scanner.eat("/") {
        return Ok((left, false));
    }
    let right = read_right(scanner)?;
    if right == Some(left) && left.is_exact() {
        return Ok((left, true));
    }
    let (Amount::Exact(left), Some(Amount::Exact(right))) = (left, right) else {
        return Err(bad_item(
            "different work on each side is written left/right, as in 10/8 or 30s/25s",
        ));
    };
    Ok((Amount::Sides { left, right }, true))
}

/// Reads the `3x` of `3x8`, or the `3-4x` of `3-4x8`.
fn parse_count(scanner: &mut Scanner<'_>) -> Result<Option<Count>, ParseError> {
    let mut ahead = *scanner;
    let Some(low) = read_sets(&mut ahead)? else {
        return Ok(None);
    };
    let high = if ahead.eat("-") {
        let Some(high) = read_sets(&mut ahead)? else {
            return Ok(None);
        };
        Some(high)
    } else {
        None
    };
    ahead.eat(" ");
    if !ahead.eat("x") {
        return Ok(None);
    }
    ahead.eat(" ");
    *scanner = ahead;
    if high.is_some_and(|high| high <= low) {
        return Err(bad_item("in a range, the second number is the larger"));
    }
    let high = high.unwrap_or(low);
    if low == 0 || high > MAX_SETS {
        return Err(bad_item(format!(
            "the number of sets goes from 1 to {MAX_SETS}"
        )));
    }
    Ok(Some(Count {
        required: low,
        optional: high - low,
    }))
}

/// Reads a number of sets. One that doesn't fit is out of range anyway.
fn read_sets(scanner: &mut Scanner<'_>) -> Result<Option<usize>, ParseError> {
    let count = scanner.integer()?;
    Ok(count.map(|count| usize::try_from(count).unwrap_or(usize::MAX)))
}

/// Reads `8`, `8-12`, `5+` or `max`.
fn parse_reps(scanner: &mut Scanner<'_>) -> Result<Option<Amount>, ParseError> {
    if scanner.eat("max") {
        return Ok(Some(Amount::AtLeast { min: 0.0 }));
    }
    // `80 kg` starts with a number too, but is a load.
    let mut load = *scanner;
    if load.load()?.is_some() {
        return Ok(None);
    }
    let Some(min) = scanner.integer()?.map(f64::from) else {
        return Ok(None);
    };
    let reps = if scanner.eat("-") {
        let max = scanner
            .integer()?
            .ok_or_else(|| bad_item("a range is written 8-12"))?;
        range(min, f64::from(max))?
    } else {
        Amount::Exact(min)
    };
    if scanner.eat("+") {
        open_end(reps).map(Some)
    } else {
        Ok(Some(reps))
    }
}

/// Turns `5` into `5+`.
fn open_end(amount: Amount) -> Result<Amount, ParseError> {
    match amount {
        Amount::Exact(min) => Ok(Amount::AtLeast { min }),
        Amount::Range { .. } | Amount::AtLeast { .. } | Amount::Sides { .. } => {
            Err(bad_item("`+` goes after a single number, not a range"))
        }
    }
}

/// Reads an item that only holds values to share.
fn parse_shared(item: &str, shared: &mut Set) -> Result<(), ParseError> {
    let mut scanner = Scanner::new(item);
    while !scanner.is_empty() {
        let mut measure = scanner;
        if measure.duration()?.is_some() || measure.distance()?.is_some() {
            return Err(bad_item(
                "time and distance go before the load, as in 30s 20kg",
            ));
        }
        parse_setting(&mut scanner, shared)?;
        end_word(&mut scanner, item)?;
    }
    Ok(())
}

/// Reads one load, effort, rest or tempo into `set`.
fn parse_setting(scanner: &mut Scanner<'_>, set: &mut Set) -> Result<(), ParseError> {
    if scanner.eat("@") {
        fill(&mut set.effort, parse_effort(scanner)?, "effort")
    } else if scanner.eat("rest ") {
        fill(&mut set.rest, parse_rest(scanner)?, "rest")
    } else if scanner.eat("tempo ") {
        fill(&mut set.tempo, parse_tempo(scanner)?, "tempo")
    } else if let Some(load) = scanner.load()? {
        fill(&mut set.load, load, "load")
    } else {
        Err(unknown_word(scanner.peek_word()))
    }
}

fn parse_effort(scanner: &mut Scanner<'_>) -> Result<Effort, ParseError> {
    let amount = scanner.amount()?.filter(|_| scanner.at_boundary());
    let amount =
        amount.ok_or_else(|| bad_item("`@` is for effort, as in @8; loads have no `@`"))?;
    Effort::new(amount).ok_or_else(|| bad_item("effort goes from 1 to 10"))
}

fn parse_rest(scanner: &mut Scanner<'_>) -> Result<Seconds, ParseError> {
    scanner.refuse_metres()?;
    scanner
        .duration()?
        .ok_or_else(|| bad_item("rest is written with a unit, as in rest 90s"))
}

fn parse_tempo(scanner: &mut Scanner<'_>) -> Result<Tempo, ParseError> {
    let word = scanner.peek_word();
    scanner.eat(word);
    Tempo::new(word).ok_or_else(|| bad_item("tempo is four digits or X, as in tempo 31X0"))
}

fn unknown_word(word: &str) -> ParseError {
    if word == "each" {
        return bad_item("`each` goes right after a weight, as in 12kg each");
    }
    if word.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return bad_item(format!("`{word}` needs a unit, such as {word}kg"));
    }
    unreadable(word)
}

/// Puts `value` in `slot`, unless something is there already.
fn fill<T>(slot: &mut Option<T>, value: T, what: &str) -> Result<(), ParseError> {
    if slot.is_some() {
        return Err(bad_item(format!("{what} is given twice")));
    }
    *slot = Some(value);
    Ok(())
}

/// Moves to the next word, and refuses leftovers such as the `b` of `@8b`.
fn end_word(scanner: &mut Scanner<'_>, item: &str) -> Result<(), ParseError> {
    if !scanner.at_boundary() {
        return Err(unreadable(item));
    }
    scanner.eat(" ");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(text: &str) -> &'static str {
        parse_sets(text).expect_err(text).code()
    }

    #[test]
    fn counts_become_separate_sets() {
        let sets = parse_sets("1x5, 3 x 8").unwrap();

        let reps: Vec<_> = sets.iter().filter_map(Set::reps).collect();
        let expected = [5.0, 8.0, 8.0, 8.0].map(Amount::Exact);
        assert_eq!(reps, expected);
    }

    #[test]
    fn a_range_of_sets_ends_with_optional_ones() {
        let sets = parse_sets("1x5, 2-4x8, @8").unwrap();

        let optional: Vec<_> = sets.iter().map(Set::is_optional).collect();
        assert_eq!(optional, [false, false, false, true, true]);
        assert_eq!(code("2-4x8, 5"), "bad-item");
        assert_eq!(code("4-4x8"), "bad-item");
    }

    #[test]
    fn sides_can_differ() {
        let sets = parse_sets("10/8, 10/10, 10/side").unwrap();

        let expected = [
            Amount::Sides {
                left: 10.0,
                right: 8.0,
            },
            Amount::Exact(10.0),
            Amount::Exact(10.0),
        ];
        let reps: Vec<_> = sets.iter().filter_map(Set::reps).collect();
        assert_eq!(reps, expected);
        assert!(sets.iter().all(Set::is_per_side));
        for text in ["max/max", "5+/5", "30s/30", "20m/20km", "10/8/6"] {
            assert_eq!(code(text), "bad-item", "{text}");
        }
    }

    #[test]
    fn shared_values_only_fill_gaps() {
        let sets = parse_sets("5 @9, 8, @7").unwrap();

        let effort: Vec<_> = sets
            .iter()
            .filter_map(Set::effort)
            .map(Effort::amount)
            .collect();
        assert_eq!(effort, [Amount::Exact(9.0), Amount::Exact(7.0)]);
    }

    #[test]
    fn commas_between_digits() {
        assert_eq!(parse_sets("8,8,6 @9").unwrap().len(), 3);
        assert_eq!(parse_sets("10/8,9/8").unwrap().len(), 2);
        assert_eq!(parse_sets("5 80kg, 5 82.5kg").unwrap().len(), 2);
        for text in [
            "82,5kg",
            "82,5 kg",
            "3x8 82,5kg",
            "5 @8,5",
            "60,5-70kg",
            "8,30s",
        ] {
            assert_eq!(code(text), "decimal-comma", "{text}");
        }
    }

    #[test]
    fn a_decimal_comma_is_reported_before_other_faults() {
        assert_eq!(code("5,12-8 82,5kg"), "decimal-comma");
        assert_eq!(code("5,12-8"), "bad-item");
    }

    #[test]
    fn minutes_need_min() {
        assert_eq!(code("3x8 rest 2m"), "minutes-as-m");
        assert_eq!(code("3x8 rest 2-3 m"), "minutes-as-m");
        assert!(parse_sets("3x8 rest 2min").is_ok());
    }

    #[test]
    fn a_number_before_a_unit_is_not_reps() {
        let sets = parse_sets("5, 80 kg").unwrap();

        assert_eq!(sets.len(), 1);
        assert!(sets[0].load().is_some());
    }

    #[test]
    fn unreadable_items() {
        for text in [
            "",
            ",",
            "5,",
            "x5",
            "0x5",
            "101x5",
            "3x",
            "3x80kg",
            "5 5",
            "5 @11",
            "5 @80kg",
            "5 @",
            "5 rest",
            "5 rest 90",
            "5 tempo 30",
            "5 80kg 90kg",
            "8-12+",
            "8-",
            "5kgs",
            "5 30s 40s",
            "80kg",
            "5 oops",
            "5 /side",
            "8.5",
        ] {
            assert_eq!(code(text), "bad-item", "{text}");
        }
    }

    #[test]
    fn work_after_a_load_is_not_dropped() {
        for text in ["175lb 90s, 8", "8, 80kg 5km", "8, @8 30s", "80kg 8"] {
            assert_eq!(code(text), "bad-item", "{text}");
        }
    }

    #[test]
    fn messages_name_the_missing_unit() {
        let error = parse_sets("3x8 80").unwrap_err();

        assert_eq!(error.to_string(), "`80` needs a unit, such as 80kg");
    }
}
