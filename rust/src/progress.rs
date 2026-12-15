//! Progression rules, such as `linear +2.5kg, deload 10% after 3`.

use crate::error::ParseError;
use crate::model::progress::{Deload, Progress, Rule};
use crate::model::set::{Amount, Load, Set, WeightUnit};
use crate::scanner::{Scanner, normalize};

const SYNTAX: ParseError = ParseError::BadProgress(
    "write `linear +2.5kg` or `double +2.5kg`, then optionally `, deload 10% after 3`",
);

/// Reads a rule and checks that it can work on the planned sets.
///
/// # Errors
///
/// Returns [`ParseError::BadProgress`] when either goes wrong.
pub(crate) fn parse_progress(text: &str, sets: &[Set]) -> Result<Progress, ParseError> {
    let progress = read_rule(&normalize(text)).ok_or(SYNTAX)?;
    check_fit(&progress, sets)?;
    Ok(progress)
}

/// Checks that a rule can work on the planned sets.
///
/// # Errors
///
/// Returns [`ParseError::BadProgress`] with the reason when it can't.
pub(crate) fn check_fit(progress: &Progress, sets: &[Set]) -> Result<(), ParseError> {
    if sets.is_empty() {
        return Err(ParseError::BadProgress("progress needs planned sets"));
    }
    sets.iter().try_for_each(|set| check_set(progress, set))
}

fn read_rule(text: &str) -> Option<Progress> {
    let mut scanner = Scanner::new(text);
    let rule = if scanner.eat("linear ") {
        Rule::Linear
    } else if scanner.eat("double ") {
        Rule::Double
    } else {
        return None;
    };
    if !scanner.eat("+") {
        return None;
    }
    let increase = scanner
        .exact_weight()
        .ok()?
        .filter(|weight| weight.value > 0.0)?;
    scanner.eat(" ");
    let deload = if scanner.is_empty() {
        None
    } else {
        Some(read_deload(&mut scanner)?)
    };
    scanner.is_empty().then_some(Progress {
        rule,
        increase,
        deload,
    })
}

fn read_deload(scanner: &mut Scanner<'_>) -> Option<Deload> {
    if !scanner.eat(",") {
        return None;
    }
    scanner.eat(" ");
    if !scanner.eat("deload ") {
        return None;
    }
    let Amount::Exact(percent) = scanner.percent().ok()?? else {
        return None;
    };
    if !scanner.eat(" after ") {
        return None;
    }
    let after = scanner.integer().ok()??;
    (percent > 0.0 && percent < 100.0 && after > 0).then_some(Deload { percent, after })
}

fn check_set(progress: &Progress, set: &Set) -> Result<(), ParseError> {
    if progress.deload.is_some() && matches!(set.load, Some(Load::Bodyweight(_))) {
        return Err(ParseError::BadProgress("deload doesn't work on bodyweight"));
    }
    let unit = exact_unit(set.load).ok_or(ParseError::BadProgress(
        "progress needs an exact weight or bw on every set",
    ))?;
    if unit.is_some_and(|unit| unit != progress.increase.unit) {
        return Err(ParseError::BadProgress(
            "the increase and the load are in different units",
        ));
    }
    let has_range = set.target().is_some_and(|(_, amount)| amount.is_range());
    if progress.rule == Rule::Double && !has_range {
        return Err(ParseError::BadProgress(
            "double needs a range on every set, as in 3x8-12",
        ));
    }
    Ok(())
}

/// Returns the unit of a load that can grow, which is `Some(None)` for plain
/// bodyweight. Returns `None` for a load that can't.
#[expect(
    clippy::option_option,
    reason = "no unit and no usable load are different answers"
)]
const fn exact_unit(load: Option<Load>) -> Option<Option<WeightUnit>> {
    match load {
        Some(Load::Weight {
            value: Amount::Exact(_),
            unit,
            ..
        }) => Some(Some(unit)),
        Some(Load::Bodyweight(Some(added))) => Some(Some(added.unit)),
        Some(Load::Bodyweight(None)) => Some(None),
        Some(Load::Weight { .. } | Load::Percent(_)) | None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sets::parse_sets;

    fn parse(rule: &str, sets: &str) -> Result<Progress, ParseError> {
        parse_progress(rule, &parse_sets(sets).unwrap())
    }

    #[test]
    fn a_full_rule() {
        let progress = parse("Linear +2.5 kg , deload 10% after 3", "3x5 100kg").unwrap();

        assert_eq!(progress.rule(), Rule::Linear);
        assert_eq!(
            progress.deload(),
            Some(Deload {
                percent: 10.0,
                after: 3
            })
        );
    }

    #[test]
    fn rules_that_are_not_rules() {
        for rule in [
            "",
            "linear",
            "linear 2.5kg",
            "linear +2,5kg",
            "linear +0kg",
            "linear +5%",
            "faster +5kg",
            "linear +5kg deload 10% after 3",
            "linear +5kg, deload 10%",
            "linear +5kg, deload 100% after 3",
            "linear +5kg, deload 10% after 0",
            "linear +5kg, deload 10% after 3 times",
        ] {
            assert_eq!(parse(rule, "3x5 100kg"), Err(SYNTAX), "{rule}");
        }
    }

    #[test]
    fn rules_that_do_not_fit_the_sets() {
        for (rule, sets) in [
            ("linear +5kg", "3x5"),
            ("linear +5kg", "3x5 80%"),
            ("linear +5kg", "3x5 60-70kg"),
            ("linear +5kg", "3x5 100lb"),
            ("linear +5kg", "3x5 bw+10lb"),
            ("linear +5kg, deload 10% after 3", "3x5 bw"),
            ("double +5kg", "3x5 100kg"),
            ("double +5kg", "1x8-12 100kg, 1x8 100kg"),
        ] {
            assert!(parse(rule, sets).is_err(), "{rule} on {sets}");
        }
    }

    #[test]
    fn bodyweight_can_grow() {
        assert!(parse("double +2.5kg", "3x6-10 bw").is_ok());
        assert!(parse("linear +2.5kg", "3x5 bw-20kg").is_ok());
    }
}
