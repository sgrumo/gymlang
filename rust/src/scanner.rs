//! Reads numbers, units and loads off the front of a text.

use crate::error::ParseError;
use crate::model::set::{Amount, Distance, DistanceUnit, Load, Seconds, Weight, WeightUnit};

/// More digits than this is a typo.
const MAX_DIGITS: usize = 9;

/// Makes loose typing uniform: lower case, single spaces, `x` and `-`.
pub(crate) fn normalize(text: &str) -> String {
    let mut normal = String::with_capacity(text.len());
    for word in text.split_whitespace() {
        if !normal.is_empty() {
            normal.push(' ');
        }
        normal.extend(word.chars().map(|c| match c {
            '×' => 'x',
            '–' => '-',
            other => other.to_ascii_lowercase(),
        }));
    }
    normal
}

/// A position in a normalized text. Methods that return an `Option` don't move
/// when they find nothing.
///
/// The scanner is `Copy`: assigning it to a new variable makes a second,
/// independent position, which is how the methods look ahead.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scanner<'a> {
    rest: &'a str,
}

impl<'a> Scanner<'a> {
    pub(crate) const fn new(text: &'a str) -> Self {
        Self { rest: text }
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }

    /// Moves past `token` and returns true, if the text starts with it.
    pub(crate) fn eat(&mut self, token: &str) -> bool {
        let after = self.rest.strip_prefix(token);
        self.rest = after.unwrap_or(self.rest);
        after.is_some()
    }

    /// Whether a word ends here.
    pub(crate) fn at_boundary(&self) -> bool {
        self.rest.is_empty() || self.rest.starts_with(' ')
    }

    /// Returns the text up to the next space, without moving.
    pub(crate) fn peek_word(&self) -> &'a str {
        self.rest.split(' ').next().unwrap_or_default()
    }

    /// Moves past the characters that satisfy `accept` and returns them.
    fn take_while(&mut self, accept: impl Fn(char) -> bool) -> &'a str {
        let end = self.rest.find(|c| !accept(c)).unwrap_or(self.rest.len());
        let (taken, rest) = self.rest.split_at(end);
        self.rest = rest;
        taken
    }

    /// Reads a whole number.
    pub(crate) fn integer(&mut self) -> Result<Option<u32>, ParseError> {
        let digits = self.take_while(|c| c.is_ascii_digit());
        if digits.is_empty() {
            return Ok(None);
        }
        check_digits(digits)?;
        digits.parse().map(Some).map_err(|_| unreadable(digits))
    }

    /// Reads `80` or `82.5`.
    fn number(&mut self) -> Result<Option<f64>, ParseError> {
        let start = self.rest;
        if self.take_while(|c| c.is_ascii_digit()).is_empty() {
            return Ok(None);
        }
        let mut fraction = *self;
        if fraction.eat(".") && !fraction.take_while(|c| c.is_ascii_digit()).is_empty() {
            *self = fraction;
        }
        let (text, _) = start.split_at(start.len() - self.rest.len());
        check_digits(text)?;
        text.parse().map(Some).map_err(|_| unreadable(text))
    }

    /// Reads `80` or `80-90`.
    pub(crate) fn amount(&mut self) -> Result<Option<Amount>, ParseError> {
        let Some(min) = self.number()? else {
            return Ok(None);
        };
        let mut upper = *self;
        if upper.eat("-")
            && let Some(max) = upper.number()?
        {
            *self = upper;
            return range(min, max).map(Some);
        }
        Ok(Some(Amount::Exact(min)))
    }

    /// Reads an amount followed by a unit that `known` accepts.
    pub(crate) fn quantity<Unit>(
        &mut self,
        known: impl Fn(&str) -> Option<Unit>,
    ) -> Result<Option<(Amount, Unit)>, ParseError> {
        let mut ahead = *self;
        let Some(amount) = ahead.amount()? else {
            return Ok(None);
        };
        ahead.eat(" ");
        let unit = if ahead.eat("%") {
            "%"
        } else {
            ahead.take_while(char::is_alphabetic)
        };
        let found = known(unit).map(|unit| (amount, unit));
        if found.is_some() {
            *self = ahead;
        }
        Ok(found)
    }

    /// Reads `90s`, `2-3min`, `1min30s`, `1:30` or `1:05:00`.
    pub(crate) fn duration(&mut self) -> Result<Option<Seconds>, ParseError> {
        if let Some(seconds) = self.clock()? {
            return Ok(Some(seconds));
        }
        if let Some(seconds) = self.compound()? {
            return Ok(Some(seconds));
        }
        let found = self.quantity(seconds_in)?;
        Ok(found.map(|(amount, factor)| {
            // To the millisecond, because 1.1 * 60 isn't quite 66.
            let convert = |value: f64| (value * factor * 1000.0).round() / 1000.0;
            Seconds(amount.map(convert))
        }))
    }

    /// Reads `1:30` or `1:05:00`.
    fn clock(&mut self) -> Result<Option<Seconds>, ParseError> {
        let mut ahead = *self;
        let text = ahead.take_while(|c| c.is_ascii_digit() || c == ':');
        let Some((first, others)) = text.split_once(':') else {
            return Ok(None);
        };
        let mut scanner = Scanner::new(first);
        let mut total = scanner.integer()?.map(f64::from);
        let mut parts = 1;
        for part in others.split(':') {
            parts += 1;
            let sixtieths = part
                .parse::<u32>()
                .ok()
                .filter(|n| part.len() == 2 && *n < 60);
            total = total
                .zip(sixtieths)
                .map(|(total, n)| total.mul_add(60.0, f64::from(n)));
        }
        let Some(seconds) = total.filter(|_| parts <= 3) else {
            return Err(bad_item("a clock time is written 1:30 or 1:05:00"));
        };
        *self = ahead;
        Ok(Some(Seconds(Amount::Exact(seconds))))
    }

    /// Reads `1min30s` and the like: at least two units, from long to short.
    fn compound(&mut self) -> Result<Option<Seconds>, ParseError> {
        let mut ahead = *self;
        let mut seconds = 0.0;
        let mut parts = 0;
        for unit in ["h", "min", "s"] {
            let mut part = ahead;
            if let Some(value) = part.integer()?
                && part.take_while(char::is_alphabetic) == unit
                && let Some(factor) = seconds_in(unit)
            {
                ahead = part;
                seconds = f64::from(value).mul_add(factor, seconds);
                parts += 1;
            }
        }
        if parts < 2 {
            return Ok(None);
        }
        *self = ahead;
        Ok(Some(Seconds(Amount::Exact(seconds))))
    }

    /// Reads `400m` or `5-6km`.
    pub(crate) fn distance(&mut self) -> Result<Option<Distance>, ParseError> {
        let found = self.quantity(distance_unit)?;
        Ok(found.map(|(value, unit)| Distance { value, unit }))
    }

    /// Reads a weight that is not a range.
    pub(crate) fn exact_weight(&mut self) -> Result<Option<Weight>, ParseError> {
        let mut ahead = *self;
        let Some((Amount::Exact(value), unit)) = ahead.quantity(weight_unit)? else {
            return Ok(None);
        };
        *self = ahead;
        Ok(Some(Weight { value, unit }))
    }

    /// Reads a percentage.
    pub(crate) fn percent(&mut self) -> Result<Option<Amount>, ParseError> {
        let found = self.quantity(|unit| (unit == "%").then_some(()))?;
        Ok(found.map(|(value, ())| value))
    }

    /// Reads the length of something that has one: no range, and not in metres.
    pub(crate) fn time_span(&mut self) -> Result<Option<Seconds>, ParseError> {
        self.refuse_metres()?;
        let mut ahead = *self;
        let seconds = ahead.duration()?.filter(|time| time.amount().is_exact());
        if seconds.is_some() {
            *self = ahead;
        }
        Ok(seconds)
    }

    /// Refuses `2m` where a time belongs, because it probably means minutes.
    pub(crate) fn refuse_metres(&self) -> Result<(), ParseError> {
        let mut ahead = *self;
        match ahead.quantity(|unit| (unit == "m").then_some(()))? {
            Some(_) => Err(ParseError::MinutesAsM),
            None => Ok(()),
        }
    }

    /// Reads `80kg`, `12kg each`, `80%`, `bw` or `bw+10kg`.
    pub(crate) fn load(&mut self) -> Result<Option<Load>, ParseError> {
        if self.eat("bw") {
            return self
                .added_weight()
                .map(|added| Some(Load::Bodyweight(added)));
        }
        if let Some((value, unit)) = self.quantity(weight_unit)? {
            let mut ahead = *self;
            let each = ahead.eat(" each") && ahead.at_boundary();
            if each {
                *self = ahead;
            }
            return Ok(Some(Load::Weight { value, unit, each }));
        }
        Ok(self.percent()?.map(Load::Percent))
    }

    /// Reads the `+10kg` of `bw+10kg`.
    fn added_weight(&mut self) -> Result<Option<Weight>, ParseError> {
        let is_assistance = self.eat("-");
        if !is_assistance && !self.eat("+") {
            return Ok(None);
        }
        let Some(weight) = self.exact_weight()? else {
            return Err(bad_item(
                "weight on top of bw is written bw+10kg, assistance bw-20kg",
            ));
        };
        let value = if is_assistance {
            -weight.value
        } else {
            weight.value
        };
        Ok(Some(Weight { value, ..weight }))
    }
}

/// Whether `unit` is any unit of the format.
pub(crate) fn is_unit(unit: &str) -> bool {
    unit == "%"
        || seconds_in(unit).is_some()
        || distance_unit(unit).is_some()
        || weight_unit(unit).is_some()
}

fn seconds_in(unit: &str) -> Option<f64> {
    match unit {
        "s" => Some(1.0),
        "min" => Some(60.0),
        "h" => Some(3600.0),
        _ => None,
    }
}

fn distance_unit(unit: &str) -> Option<DistanceUnit> {
    match unit {
        "m" => Some(DistanceUnit::Metre),
        "km" => Some(DistanceUnit::Kilometre),
        "mi" => Some(DistanceUnit::Mile),
        "yd" => Some(DistanceUnit::Yard),
        _ => None,
    }
}

fn weight_unit(unit: &str) -> Option<WeightUnit> {
    match unit {
        "kg" => Some(WeightUnit::Kilogram),
        "lb" => Some(WeightUnit::Pound),
        _ => None,
    }
}

/// Builds a range.
///
/// # Errors
///
/// Returns [`ParseError::BadItem`] unless `max` is above `min`.
pub(crate) fn range(min: f64, max: f64) -> Result<Amount, ParseError> {
    if max <= min {
        return Err(bad_item(format!(
            "the range {min}-{max} must go from low to high"
        )));
    }
    Ok(Amount::Range { min, max })
}

pub(crate) fn bad_item(message: impl Into<String>) -> ParseError {
    ParseError::BadItem(message.into())
}

pub(crate) fn unreadable(text: &str) -> ParseError {
    bad_item(format!("can't read `{text}`"))
}

fn check_digits(number: &str) -> Result<(), ParseError> {
    if number.len() > MAX_DIGITS {
        return Err(bad_item(format!("`{number}` has too many digits")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(text: &str) -> Option<Amount> {
        Scanner::new(text).duration().unwrap().map(Seconds::amount)
    }

    #[test]
    fn normalize_evens_out_phone_typing() {
        let normal = normalize("  3 ×  8–10\u{a0}82.5 KG ");

        assert_eq!(normal, "3 x 8-10 82.5 kg");
    }

    #[test]
    fn durations_in_every_form() {
        assert_eq!(seconds("90s"), Some(Amount::Exact(90.0)));
        assert_eq!(seconds("1.1min"), Some(Amount::Exact(66.0)));
        assert_eq!(seconds("1h30min"), Some(Amount::Exact(5400.0)));
        assert_eq!(seconds("1:30"), Some(Amount::Exact(90.0)));
        assert_eq!(seconds("1:05:00"), Some(Amount::Exact(3900.0)));
        assert_eq!(seconds("90"), None);
        assert_eq!(seconds("400m"), None);
    }

    #[test]
    fn impossible_clock_times_are_refused() {
        for text in ["1:60", "1:5", ":30", "1:00:00:00", "1:"] {
            assert!(Scanner::new(text).duration().is_err(), "{text}");
        }
    }

    #[test]
    fn a_scanner_that_finds_nothing_stays_where_it_is() {
        let mut scanner = Scanner::new("80kg");

        let distance = scanner.distance().unwrap();

        assert_eq!(distance, None);
        assert_eq!(scanner.peek_word(), "80kg");
    }

    #[test]
    fn bodyweight_loads() {
        let load = |text| Scanner::new(text).load();
        let added = Weight {
            value: -20.0,
            unit: WeightUnit::Kilogram,
        };

        assert_eq!(load("bw"), Ok(Some(Load::Bodyweight(None))));
        assert_eq!(load("bw-20kg"), Ok(Some(Load::Bodyweight(Some(added)))));
        assert!(load("bw+").is_err());
        assert!(load("bw+5-10kg").is_err());
    }

    #[test]
    fn numbers_have_a_sane_length() {
        assert!(Scanner::new("1234567890").integer().is_err());
        assert!(Scanner::new("1234567890kg").load().is_err());
    }

    #[test]
    fn ranges_go_up() {
        assert!(range(8.0, 12.0).is_ok());
        assert!(range(8.0, 8.0).is_err());
    }
}
