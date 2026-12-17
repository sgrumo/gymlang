//! Sets and the values they hold.

use std::fmt;

use serde::{Serialize, Serializer};

use super::is_false;

/// One set. Reps, time and distance say what the work is; at least one of them
/// is present.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Set {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reps: Option<Amount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) time: Option<Seconds>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) distance: Option<Distance>,
    #[serde(skip_serializing_if = "is_false")]
    pub(crate) per_side: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub(crate) optional: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) load: Option<Load>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) effort: Option<Effort>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) rest: Option<Seconds>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tempo: Option<Tempo>,
}

impl Set {
    /// Returns the number of repetitions.
    #[must_use]
    pub const fn reps(&self) -> Option<Amount> {
        self.reps
    }

    /// Returns how long the set lasts.
    #[must_use]
    pub const fn time(&self) -> Option<Seconds> {
        self.time
    }

    /// Returns the distance covered.
    #[must_use]
    pub const fn distance(&self) -> Option<Distance> {
        self.distance
    }

    /// Returns whether the work is done once on each side.
    #[must_use]
    pub const fn is_per_side(&self) -> bool {
        self.per_side
    }

    /// Returns whether the set may be left out, such as the fourth of `3-4x8`.
    #[must_use]
    pub const fn is_optional(&self) -> bool {
        self.optional
    }

    /// Returns the load.
    #[must_use]
    pub const fn load(&self) -> Option<Load> {
        self.load
    }

    /// Returns the effort.
    #[must_use]
    pub const fn effort(&self) -> Option<Effort> {
        self.effort
    }

    /// Returns the rest after the set.
    #[must_use]
    pub const fn rest(&self) -> Option<Seconds> {
        self.rest
    }

    /// Returns the tempo.
    #[must_use]
    pub const fn tempo(&self) -> Option<&Tempo> {
        self.tempo.as_ref()
    }

    /// Whether the set has no ranges and no open ends, and isn't optional.
    pub(crate) fn is_exact(&self) -> bool {
        !self.optional
            && self.reps.is_none_or(Amount::is_exact)
            && self.time.is_none_or(|time| time.0.is_exact())
            && self
                .distance
                .is_none_or(|distance| distance.value.is_exact())
            && self.load.is_none_or(Load::is_exact)
            && self.effort.is_none_or(|effort| effort.0.is_exact())
            && self.rest.is_none_or(|rest| rest.0.is_exact())
    }

    /// Returns what a progression rule looks at: the reps, or else the distance,
    /// or else the time.
    pub(crate) fn target(&self) -> Option<(Measure, Amount)> {
        [Measure::Reps, Measure::Metres, Measure::Seconds]
            .into_iter()
            .find_map(|measure| Some((measure, self.measured(measure)?)))
    }

    /// Returns one kind of work, if the set has it.
    pub(crate) fn measured(&self, measure: Measure) -> Option<Amount> {
        match measure {
            Measure::Reps => self.reps,
            Measure::Metres => self.distance.map(Distance::metres),
            Measure::Seconds => self.time.map(Seconds::amount),
        }
    }
}

/// A kind of work, in the unit it is compared in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Measure {
    Reps,
    Metres,
    Seconds,
}

/// A number, a range, a number with an open end, or a number for each side.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Amount {
    /// `8`
    Exact(#[serde(serialize_with = "plain_number")] f64),
    /// `8-12`
    Range {
        /// The low end.
        #[serde(serialize_with = "plain_number")]
        min: f64,
        /// The high end, always above `min`.
        #[serde(serialize_with = "plain_number")]
        max: f64,
    },
    /// `5+`, and `max` as "at least 0".
    AtLeast {
        /// The low end.
        #[serde(serialize_with = "plain_number")]
        min: f64,
    },
    /// `10/8`. Only found in work, never in a load, an effort or a rest.
    Sides {
        /// The left side.
        #[serde(serialize_with = "plain_number")]
        left: f64,
        /// The right side, never equal to `left`.
        #[serde(serialize_with = "plain_number")]
        right: f64,
    },
}

impl Amount {
    /// Returns whether everything is known: no range and no open end.
    #[must_use]
    pub const fn is_exact(self) -> bool {
        matches!(self, Self::Exact(_) | Self::Sides { .. })
    }

    /// Returns the amount for the left side and for the right side.
    pub(crate) const fn sides(self) -> [Self; 2] {
        match self {
            Self::Sides { left, right } => [Self::Exact(left), Self::Exact(right)],
            Self::Exact(_) | Self::Range { .. } | Self::AtLeast { .. } => [self, self],
        }
    }

    pub(crate) const fn is_range(self) -> bool {
        matches!(self, Self::Range { .. })
    }

    /// Returns the number, the low end, or the lower side.
    pub(crate) const fn low(self) -> f64 {
        match self {
            Self::Exact(value) => value,
            Self::Range { min, .. } | Self::AtLeast { min } => min,
            Self::Sides { left, right } => left.min(right),
        }
    }

    /// Returns the number, the high end, or the higher side. An open end has only
    /// its low one.
    pub(crate) const fn high(self) -> f64 {
        match self {
            Self::Exact(value) => value,
            Self::Range { max, .. } => max,
            Self::AtLeast { min } => min,
            Self::Sides { left, right } => left.max(right),
        }
    }

    /// Returns the same amount with every number changed.
    pub(crate) fn map(self, change: impl Fn(f64) -> f64) -> Self {
        match self {
            Self::Exact(value) => Self::Exact(change(value)),
            Self::Range { min, max } => Self::Range {
                min: change(min),
                max: change(max),
            },
            Self::AtLeast { min } => Self::AtLeast { min: change(min) },
            Self::Sides { left, right } => Self::Sides {
                left: change(left),
                right: change(right),
            },
        }
    }
}

impl fmt::Display for Amount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exact(value) => write!(formatter, "{value}"),
            Self::Range { min, max } => write!(formatter, "{min}-{max}"),
            Self::AtLeast { min } => write!(formatter, "{min}+"),
            Self::Sides { left, right } => write!(formatter, "{left}/{right}"),
        }
    }
}

/// Writes whole numbers as `8` rather than `8.0`.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde requires this signature"
)]
#[expect(
    clippy::cast_possible_truncation,
    reason = "only whole numbers get here, and the scanner caps their digits far below i64::MAX"
)]
pub(super) fn plain_number<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    if value.fract() == 0.0 {
        serializer.serialize_i64(*value as i64)
    } else {
        serializer.serialize_f64(*value)
    }
}

/// A length of time in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Seconds(pub(crate) Amount);

impl Seconds {
    /// Returns the number of seconds.
    #[must_use]
    pub const fn amount(self) -> Amount {
        self.0
    }
}

/// Effort as RPE, always between 1 and 10.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Effort(Amount);

impl Effort {
    /// Returns `None` when the amount goes outside the scale.
    pub(crate) fn new(amount: Amount) -> Option<Self> {
        (amount.low() >= 1.0 && amount.high() <= 10.0).then_some(Self(amount))
    }

    /// Returns the RPE.
    #[must_use]
    pub const fn amount(self) -> Amount {
        self.0
    }
}

/// Lowering, pause, lifting, pause: a digit each, or `X` for explosive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Tempo(String);

impl Tempo {
    /// Returns `None` unless the text is four digits or `x`.
    pub(crate) fn new(text: &str) -> Option<Self> {
        let valid = text.len() == 4
            && text
                .bytes()
                .all(|b| b.is_ascii_digit() || b.eq_ignore_ascii_case(&b'x'));
        valid.then(|| Self(text.to_ascii_uppercase()))
    }

    /// Returns the four characters, such as `31X0`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A distance with the unit it was written in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Distance {
    pub(crate) value: Amount,
    pub(crate) unit: DistanceUnit,
}

impl Distance {
    /// Returns the number.
    #[must_use]
    pub const fn value(&self) -> Amount {
        self.value
    }

    /// Returns the unit.
    #[must_use]
    pub const fn unit(&self) -> DistanceUnit {
        self.unit
    }

    fn metres(self) -> Amount {
        let factor = match self.unit {
            DistanceUnit::Metre => 1.0,
            DistanceUnit::Kilometre => 1000.0,
            DistanceUnit::Mile => 1609.344,
            DistanceUnit::Yard => 0.9144,
        };
        self.value.map(|value| value * factor)
    }
}

/// A unit of distance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum DistanceUnit {
    /// Metres.
    #[serde(rename = "m")]
    Metre,
    /// Kilometres.
    #[serde(rename = "km")]
    Kilometre,
    /// Miles.
    #[serde(rename = "mi")]
    Mile,
    /// Yards.
    #[serde(rename = "yd")]
    Yard,
}

/// An exact weight. Negative when it is assistance on a bodyweight exercise.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Weight {
    #[serde(serialize_with = "plain_number")]
    pub(crate) value: f64,
    pub(crate) unit: WeightUnit,
}

impl Weight {
    /// Returns the number.
    #[must_use]
    pub const fn value(&self) -> f64 {
        self.value
    }

    /// Returns the unit.
    #[must_use]
    pub const fn unit(&self) -> WeightUnit {
        self.unit
    }

    /// Returns the number in another unit.
    pub(crate) fn value_in(self, unit: WeightUnit) -> f64 {
        const KILOGRAMS_PER_POUND: f64 = 0.453_592_37;
        match (self.unit, unit) {
            (WeightUnit::Kilogram, WeightUnit::Kilogram)
            | (WeightUnit::Pound, WeightUnit::Pound) => self.value,
            (WeightUnit::Pound, WeightUnit::Kilogram) => self.value * KILOGRAMS_PER_POUND,
            (WeightUnit::Kilogram, WeightUnit::Pound) => self.value / KILOGRAMS_PER_POUND,
        }
    }
}

impl fmt::Display for Weight {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{}", self.value, self.unit)
    }
}

/// Rounds to three decimals. Without it, 60.1 + 0.2 isn't quite 60.3, and 1.1 km
/// is a little more than 1100 m.
pub(crate) fn round(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// A unit of weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum WeightUnit {
    /// Kilograms.
    #[serde(rename = "kg")]
    Kilogram,
    /// Pounds.
    #[serde(rename = "lb")]
    Pound,
}

impl fmt::Display for WeightUnit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Kilogram => "kg",
            Self::Pound => "lb",
        })
    }
}

/// What is lifted.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(into = "LoadFields")]
pub enum Load {
    /// `80kg`, or `12kg each`
    Weight {
        /// The number. With `each`, the weight of one.
        value: Amount,
        /// The unit.
        unit: WeightUnit,
        /// Whether there is one such weight in each hand.
        each: bool,
    },
    /// `80%`, of the one-rep max.
    Percent(Amount),
    /// `bw`, with weight added or taken away.
    Bodyweight(Option<Weight>),
}

impl Load {
    /// Returns whether the load holds no range.
    #[must_use]
    pub const fn is_exact(self) -> bool {
        match self {
            Self::Weight { value, .. } | Self::Percent(value) => value.is_exact(),
            Self::Bodyweight(_) => true,
        }
    }
}

/// Writes the load the way it is written in a file.
impl fmt::Display for Load {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Weight { value, unit, each } => {
                let each = if *each { " each" } else { "" };
                write!(formatter, "{value}{unit}{each}")
            }
            Self::Percent(percent) => write!(formatter, "{percent}%"),
            Self::Bodyweight(None) => formatter.write_str("bw"),
            Self::Bodyweight(Some(added)) => write!(formatter, "bw{:+}{}", added.value, added.unit),
        }
    }
}

/// The shape of a [`Load`] in the data model.
#[derive(Serialize)]
struct LoadFields {
    #[serde(skip_serializing_if = "is_false")]
    bodyweight: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    percent: Option<Amount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<Amount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unit: Option<WeightUnit>,
    #[serde(skip_serializing_if = "is_false")]
    each: bool,
}

impl From<Load> for LoadFields {
    fn from(load: Load) -> Self {
        let empty = Self {
            bodyweight: false,
            percent: None,
            value: None,
            unit: None,
            each: false,
        };
        match load {
            Load::Weight { value, unit, each } => Self {
                value: Some(value),
                unit: Some(unit),
                each,
                ..empty
            },
            Load::Percent(percent) => Self {
                percent: Some(percent),
                ..empty
            },
            Load::Bodyweight(added) => Self {
                bodyweight: true,
                value: added.map(|weight| Amount::Exact(weight.value)),
                unit: added.map(|weight| weight.unit),
                ..empty
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::scanner::Scanner;
    use crate::sets::parse_sets;

    #[test]
    fn amounts_serialize_as_numbers_or_ends() {
        let amounts = [
            Amount::Exact(8.0),
            Amount::Exact(82.5),
            Amount::Range {
                min: 8.0,
                max: 12.0,
            },
            Amount::AtLeast { min: 5.0 },
            Amount::Sides {
                left: 10.0,
                right: 8.0,
            },
        ];

        let written = serde_json::to_string(&amounts).unwrap();

        let expected = r#"[8,82.5,{"min":8,"max":12},{"min":5},{"left":10,"right":8}]"#;
        assert_eq!(written, expected);
    }

    #[test]
    fn loads_serialize_in_three_shapes() {
        let assistance = Weight {
            value: -20.0,
            unit: WeightUnit::Kilogram,
        };
        let loads = [
            Load::Weight {
                value: Amount::Exact(175.0),
                unit: WeightUnit::Pound,
                each: false,
            },
            Load::Weight {
                value: Amount::Exact(12.0),
                unit: WeightUnit::Kilogram,
                each: true,
            },
            Load::Percent(Amount::Exact(80.0)),
            Load::Bodyweight(None),
            Load::Bodyweight(Some(assistance)),
        ];

        let written = serde_json::to_value(loads).unwrap();

        let expected = json!([
            {"value": 175, "unit": "lb"},
            {"value": 12, "unit": "kg", "each": true},
            {"percent": 80},
            {"bodyweight": true},
            {"bodyweight": true, "value": -20, "unit": "kg"},
        ]);
        assert_eq!(written, expected);
    }

    #[test]
    fn effort_stays_on_the_scale() {
        assert!(Effort::new(Amount::Exact(1.0)).is_some());
        assert!(
            Effort::new(Amount::Range {
                min: 7.0,
                max: 10.0
            })
            .is_some()
        );
        assert!(Effort::new(Amount::Exact(0.5)).is_none());
        assert!(
            Effort::new(Amount::Range {
                min: 9.0,
                max: 10.5
            })
            .is_none()
        );
    }

    #[test]
    fn tempo_is_four_digits_or_x() {
        assert_eq!(Tempo::new("31x0").unwrap().as_str(), "31X0");
        assert!(Tempo::new("310").is_none());
        assert!(Tempo::new("3a10").is_none());
    }

    #[test]
    fn loads_display_as_they_are_written() {
        for text in [
            "80kg",
            "82.5lb",
            "60-70kg",
            "12kg each",
            "80%",
            "bw",
            "bw+2.5kg",
            "bw-20lb",
        ] {
            let load = Scanner::new(text).load().unwrap().unwrap();

            assert_eq!(load.to_string(), text);
        }
    }

    #[test]
    fn the_target_is_reps_then_distance_then_time() {
        let target = |text| parse_sets(text).unwrap().first().and_then(Set::target);

        assert_eq!(target("8 30s"), Some((Measure::Reps, Amount::Exact(8.0))));
        assert_eq!(
            target("0.5km 30s"),
            Some((Measure::Metres, Amount::Exact(500.0)))
        );
        assert_eq!(
            target("1min"),
            Some((Measure::Seconds, Amount::Exact(60.0)))
        );
    }

    #[test]
    fn one_range_makes_a_set_inexact() {
        let exact = Set {
            reps: Some(Amount::Exact(5.0)),
            ..Set::default()
        };
        let rest = Seconds(Amount::Range {
            min: 60.0,
            max: 90.0,
        });
        let inexact = Set {
            rest: Some(rest),
            ..exact.clone()
        };

        let optional = Set {
            optional: true,
            ..exact.clone()
        };

        assert!(exact.is_exact());
        assert!(!inexact.is_exact());
        assert!(!optional.is_exact());
    }
}
