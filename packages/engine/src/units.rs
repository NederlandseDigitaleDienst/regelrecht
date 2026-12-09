//! What the unit pass of RFC-023 refused.
//!
//! RFC-023 checked units with every action the engine ran, and in `just
//! validate`. RFC-055's rule U1 replaces that pass: the type checker holds
//! the measures of an operation against the tables in
//! [`crate::signatures`] when a rulework loads. What is left here is the
//! algebra of the old pass, and it has one reader: the checker asks it
//! whether RFC-023 refused the same operands. A finding the old pass made
//! too refused the rulework while one only U1 makes was reported (RFC-055,
//! Migration). Both refuse since [`crate::typecheck::REPORTED`] is an error,
//! so the answer decides only which message a mismatch gets, and this module
//! can go once the checker words those itself.
//!
//! The old pass knew a unit only from `type_spec.unit` on a definition, an
//! input or an output, and an operand without one never took part: it was
//! skipped, so a declared unit kept flowing past a plain literal.

use crate::signatures::{Measure, Measures, Unit};

/// A unit as RFC-023 labelled a value with it: the `type_spec.unit` of the
/// released schemas, the money units `euro` and `eurocent` included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Label {
    Euro,
    Eurocent,
    Years,
    Months,
    Weeks,
    Days,
    Ratio,
    Percentage,
}

/// What two labels of one dimension share. Two labels added up had to be the
/// same label, not only of one dimension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dimension {
    Money,
    Time,
    Ratio,
    Percentage,
}

impl Label {
    /// The label a declared unit gives, or `None` without a unit or for text
    /// that names none.
    pub(crate) fn parse(unit: Option<&str>) -> Option<Label> {
        match unit? {
            "euro" => Some(Label::Euro),
            "eurocent" => Some(Label::Eurocent),
            "years" => Some(Label::Years),
            "months" => Some(Label::Months),
            "weeks" => Some(Label::Weeks),
            "days" => Some(Label::Days),
            "ratio" => Some(Label::Ratio),
            "percentage" => Some(Label::Percentage),
            _ => None,
        }
    }

    /// The name of the unit as a rulework declares it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Label::Euro => "euro",
            Label::Eurocent => "eurocent",
            Label::Years => "years",
            Label::Months => "months",
            Label::Weeks => "weeks",
            Label::Days => "days",
            Label::Ratio => "ratio",
            Label::Percentage => "percentage",
        }
    }

    fn dimension(self) -> Dimension {
        match self {
            Label::Euro | Label::Eurocent => Dimension::Money,
            Label::Years | Label::Months | Label::Weeks | Label::Days => Dimension::Time,
            Label::Ratio => Dimension::Ratio,
            Label::Percentage => Dimension::Percentage,
        }
    }

    /// A ratio and a percentage scaled the other operand and left its label.
    fn is_scalar(self) -> bool {
        matches!(self, Label::Ratio | Label::Percentage)
    }
}

/// Two labels the old pass refused to combine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Clash {
    pub(crate) left: Label,
    pub(crate) right: Label,
}

/// The old rule for two labels under `rule`.
fn pair(rule: Measures, left: Label, right: Label) -> Result<Label, Clash> {
    let clash = Err(Clash { left, right });
    match rule {
        Measures::Product => {
            if right.is_scalar() {
                Ok(left)
            } else if left.is_scalar() {
                Ok(right)
            } else {
                clash
            }
        }
        Measures::Quotient => {
            if right.is_scalar() {
                Ok(left)
            } else if left.dimension() == right.dimension() {
                Ok(Label::Ratio)
            } else {
                clash
            }
        }
        _ => {
            if left == right {
                Ok(left)
            } else {
                clash
            }
        }
    }
}

/// What the old pass made of operands with these labels under the rule the
/// operation has now, where `None` is an operand without a declared unit. It
/// folded from the first operand on and skipped the ones without a label.
///
/// # Errors
///
/// The first two labels it refused to combine.
pub(crate) fn labelled(
    rule: Measures,
    labels: impl IntoIterator<Item = Option<Label>>,
) -> Result<Option<Label>, Clash> {
    match rule {
        Measures::Alike
        | Measures::Compared
        | Measures::Product
        | Measures::Quotient
        | Measures::Kept => {
            let mut so_far: Option<Label> = None;
            for label in labels.into_iter().flatten() {
                so_far = Some(match so_far {
                    None => label,
                    Some(before) => pair(rule, before, label)?,
                });
            }
            Ok(so_far)
        }
        Measures::Gives(Measure::Unit(Unit::Years)) => Ok(Some(Label::Years)),
        // `PERCENTAGE_OF` came with RFC-055: the old pass never saw one.
        Measures::Gives(_)
        | Measures::NamedUnit
        | Measures::PlainParts
        | Measures::Counts
        | Measures::PercentageOf => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(rule: Measures, left: Label, right: Label) -> bool {
        labelled(rule, [Some(left), Some(right)]).is_err()
    }

    #[test]
    fn parse_maps_every_unit_of_the_released_schemas() {
        for name in [
            "euro",
            "eurocent",
            "years",
            "months",
            "weeks",
            "days",
            "ratio",
            "percentage",
        ] {
            assert_eq!(Label::parse(Some(name)).map(Label::name), Some(name));
        }
        assert_eq!(Label::parse(Some("Euro")), None);
        assert_eq!(Label::parse(Some("kilogram")), None);
        assert_eq!(Label::parse(None), None);
    }

    #[test]
    fn adding_and_comparing_refused_two_different_labels() {
        for rule in [Measures::Alike, Measures::Compared] {
            assert!(refused(rule, Label::Eurocent, Label::Days));
            // The factor of 100 RFC-023 was written for.
            assert!(refused(rule, Label::Euro, Label::Eurocent));
            assert!(!refused(rule, Label::Eurocent, Label::Eurocent));
        }
        assert_eq!(
            labelled(Measures::Alike, [Some(Label::Euro), Some(Label::Eurocent)]),
            Err(Clash {
                left: Label::Euro,
                right: Label::Eurocent
            })
        );
    }

    #[test]
    fn an_operand_without_a_label_was_skipped() {
        assert_eq!(
            labelled(Measures::Alike, [Some(Label::Eurocent), None]),
            Ok(Some(Label::Eurocent))
        );
        // The label kept flowing, so a later one was still held against it.
        assert!(
            labelled(
                Measures::Alike,
                [Some(Label::Eurocent), None, Some(Label::Days)]
            )
            .is_err()
        );
        assert_eq!(labelled(Measures::Product, [None, None]), Ok(None));
    }

    #[test]
    fn multiplying_refused_two_labels_of_which_neither_is_a_share() {
        assert_eq!(
            labelled(
                Measures::Product,
                [Some(Label::Eurocent), Some(Label::Ratio)]
            ),
            Ok(Some(Label::Eurocent))
        );
        // RFC-055 refuses this one; the old pass did not.
        assert!(!refused(
            Measures::Product,
            Label::Eurocent,
            Label::Percentage
        ));
        assert!(refused(Measures::Product, Label::Eurocent, Label::Eurocent));
        assert!(refused(Measures::Product, Label::Eurocent, Label::Days));
    }

    #[test]
    fn dividing_refused_labels_of_two_dimensions() {
        assert_eq!(
            labelled(
                Measures::Quotient,
                [Some(Label::Eurocent), Some(Label::Eurocent)]
            ),
            Ok(Some(Label::Ratio))
        );
        assert!(!refused(Measures::Quotient, Label::Eurocent, Label::Ratio));
        // One dimension, two units: RFC-055 refuses it, the old pass did not.
        assert!(!refused(Measures::Quotient, Label::Years, Label::Months));
        assert!(refused(Measures::Quotient, Label::Eurocent, Label::Days));
        assert!(refused(Measures::Quotient, Label::Ratio, Label::Eurocent));
    }

    #[test]
    fn rounding_kept_the_label_and_an_age_was_in_years() {
        assert_eq!(
            labelled(Measures::Kept, [Some(Label::Eurocent)]),
            Ok(Some(Label::Eurocent))
        );
        assert_eq!(
            labelled(
                Measures::Gives(Measure::Unit(Unit::Years)),
                [None::<Label>, None]
            ),
            Ok(Some(Label::Years))
        );
        assert_eq!(
            labelled(Measures::Gives(Measure::Plain), [None::<Label>]),
            Ok(None)
        );
    }
}
