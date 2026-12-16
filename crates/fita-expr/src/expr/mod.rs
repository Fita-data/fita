//! The compiled form of a rule's conditions, ready to run on pairs of
//! records: [`Condition`], the [`Expr`] that combines them, the [`Key`]s a
//! matcher groups by, and how values are compared.

mod case;
mod comparison;
mod condition;
mod key;
mod logic;

use fita_core::RecordView;

pub use case::CaseSensitive;
pub(crate) use case::{fold, same_text};
pub(crate) use comparison::{Bound, Interval};
pub use comparison::{Comparison, Operator};
pub(crate) use condition::quoted;
pub use condition::{Condition, ConditionTrace, SideTrace};
pub use key::Key;

/// Conditions combined with logic, as written in a rule's `when`.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// A single condition.
    Condition(Condition),
    /// Every expression must hold, as in a `when` list. An empty list holds
    /// for every pair, so callers should reject an empty `when`.
    All(Vec<Expr>),
}

impl Expr {
    /// Tells whether the expression holds for `left` and `right`, comparing
    /// every attribute without regard to case.
    pub fn evaluate(&self, left: &dyn RecordView, right: &dyn RecordView) -> bool {
        self.evaluate_with(left, right, &CaseSensitive::default())
    }

    /// Tells whether the expression holds for `left` and `right`, comparing
    /// the attributes in `case` with their case and the rest without.
    pub fn evaluate_with(
        &self,
        left: &dyn RecordView,
        right: &dyn RecordView,
        case: &CaseSensitive,
    ) -> bool {
        match self {
            Expr::Condition(condition) => condition.evaluate_with(left, right, case),
            Expr::All(expressions) => expressions
                .iter()
                .all(|expression| expression.evaluate_with(left, right, case)),
        }
    }

    /// Every condition in the expression, in the order they are written.
    pub fn conditions(&self) -> Vec<&Condition> {
        let mut found = Vec::new();
        self.collect_conditions(&mut found);
        found
    }

    fn collect_conditions<'a>(&'a self, found: &mut Vec<&'a Condition>) {
        match self {
            Expr::Condition(condition) => found.push(condition),
            Expr::All(expressions) => {
                for expression in expressions {
                    expression.collect_conditions(found);
                }
            }
        }
    }

    /// Attributes that must be equal for the expression to hold, in the
    /// order they are written: those of every `equal` reached only through
    /// [`Expr::All`]. A matcher can group records by these values before
    /// comparing pairs.
    pub fn equal_attributes(&self) -> Vec<&str> {
        self.required_attributes(|condition| matches!(condition, Condition::Equal(_)))
    }

    /// Values both records must share for the expression to hold, in the
    /// order they are written: the key of every `equal`, `prefix` and
    /// `suffix` reached only through [`Expr::All`]. A matcher groups records
    /// by these before comparing pairs.
    pub fn keys(&self) -> Vec<Key<'_>> {
        self.required()
            .into_iter()
            .filter_map(Condition::key)
            .collect()
    }

    /// Attributes that must be valid in both records for the expression to
    /// hold: those of every `valid` reached only through [`Expr::All`]. A
    /// matcher can leave out records without a valid value before comparing.
    pub fn valid_attributes(&self) -> Vec<&str> {
        self.required_attributes(|condition| matches!(condition, Condition::Valid(_)))
    }

    fn required_attributes(&self, wanted: impl Fn(&Condition) -> bool) -> Vec<&str> {
        let mut found = Vec::new();
        for condition in self.required() {
            if wanted(condition) {
                found.extend(condition.attributes());
            }
        }
        found
    }

    /// Conditions that must all hold for the expression to hold.
    fn required(&self) -> Vec<&Condition> {
        let mut found = Vec::new();
        self.collect_required(&mut found);
        found
    }

    // An explicit match on purpose: a new way of combining expressions, such
    // as `any`, must decide here whether its conditions are required.
    fn collect_required<'a>(&'a self, found: &mut Vec<&'a Condition>) {
        match self {
            Expr::Condition(condition) => found.push(condition),
            Expr::All(expressions) => {
                for expression in expressions {
                    expression.collect_required(found);
                }
            }
        }
    }
}
