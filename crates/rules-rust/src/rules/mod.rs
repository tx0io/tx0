//! The rules of the Rust pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`]. Most modules declare their rule with [`declare`] and implement `run`; rules
//! with parameters implement [`Rule`] themselves.

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

/// Declares a rule: the struct holding its metadata, its constructor, and the [`Rule`]
/// implementation that calls the struct's `run` function.
macro_rules! declare {
    (
        $(#[$doc:meta])*
        $name:ident, $id:literal, $tier:ident, $level:ident, [$($tag:literal),*], $summary:literal
    ) => {
        $(#[$doc])*
        pub(crate) struct $name(tx0_config::RuleInfo);

        impl $name {
            pub(crate) fn new() -> Self {
                Self(super::info(
                    $id,
                    tx0_config::Tier::$tier,
                    tx0_config::Level::$level,
                    &[$($tag),*],
                    $summary,
                ))
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl tx0_rule::Rule for $name {
            fn info(&self) -> &tx0_config::RuleInfo {
                &self.0
            }

            fn check(&self, cx: &mut tx0_rule::Context<'_>) {
                Self::run(cx);
            }
        }
    };
}

mod approximate_constant;
mod assert_same_arguments;
mod bool_assert_comparison;
mod bool_literal_comparison;
mod collapsible_if;
mod constant_assertion;
mod debug_assert_side_effect;
mod discarded_error;
mod double_negation;
mod duplicate_condition;
mod eager_expect_message;
mod empty_loop;
mod exit_in_library;
mod expect_outside_tests;
mod float_literal_equality;
mod guard_dropped_at_once;
mod identical_branches;
mod identical_match_arms;
mod identical_operands;
mod identity_operation;
mod impossible_length_check;
mod index_outside_tests;
mod leading_zero_literal;
mod leftover_dbg;
mod leftover_placeholder;
mod len_zero_comparison;
mod match_on_bool;
mod missing_else;
mod nan_comparison;
mod needless_bool_if;
mod needless_question_mark;
mod negated_condition_with_else;
mod panic_outside_tests;
mod print_in_library;
mod remainder_by_one;
mod reversed_assign_operator;
mod reversed_range;
mod self_assignment;
mod shift_precedence;
mod single_arm_match;
mod step_by_zero;
mod unit_error_type;
mod unwrap_after_check;
mod unwrap_after_failed_check;
mod unwrap_outside_tests;
mod xor_as_power;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules: Vec<Box<dyn Rule>> = Vec::new();
    rules.extend(operators_and_conditions());
    rules.extend(panics_and_errors());
    rules
}

/// Comparisons, operators, conditions and branches.
fn operators_and_conditions() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(nan_comparison::NanComparison::new()),
        Box::new(impossible_length_check::ImpossibleLengthCheck::new()),
        Box::new(xor_as_power::XorAsPower::new()),
        Box::new(shift_precedence::ShiftPrecedence::new()),
        Box::new(reversed_assign_operator::ReversedAssignOperator::new()),
        Box::new(missing_else::MissingElse::new()),
        Box::new(leading_zero_literal::LeadingZeroLiteral::new()),
        Box::new(remainder_by_one::RemainderByOne::new()),
        Box::new(identity_operation::IdentityOperation::new()),
        Box::new(double_negation::DoubleNegation::new()),
        Box::new(bool_literal_comparison::BoolLiteralComparison::new()),
        Box::new(needless_bool_if::NeedlessBoolIf::new()),
        Box::new(identical_branches::IdenticalBranches::new()),
        Box::new(duplicate_condition::DuplicateCondition::new()),
        Box::new(identical_match_arms::IdenticalMatchArms::new()),
        Box::new(reversed_range::ReversedRange::new()),
        Box::new(step_by_zero::StepByZero::new()),
        Box::new(len_zero_comparison::LenZeroComparison::new()),
        Box::new(approximate_constant::ApproximateConstant::new()),
        Box::new(float_literal_equality::FloatLiteralEquality::new()),
        Box::new(collapsible_if::CollapsibleIf::new()),
        Box::new(negated_condition_with_else::NegatedConditionWithElse::new()),
        Box::new(match_on_bool::MatchOnBool::new()),
        Box::new(single_arm_match::SingleArmMatch::new()),
        Box::new(empty_loop::EmptyLoop::new()),
    ]
}

/// Panics, error handling and assertions.
fn panics_and_errors() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(unwrap_outside_tests::UnwrapOutsideTests::new()),
        Box::new(expect_outside_tests::ExpectOutsideTests::new()),
        Box::new(index_outside_tests::IndexOutsideTests::new()),
        Box::new(panic_outside_tests::PanicOutsideTests::new()),
        Box::new(leftover_placeholder::LeftoverPlaceholder::new()),
        Box::new(leftover_dbg::LeftoverDbg::new()),
        Box::new(print_in_library::PrintInLibrary::new()),
        Box::new(exit_in_library::ExitInLibrary::new()),
        Box::new(unwrap_after_failed_check::UnwrapAfterFailedCheck::new()),
        Box::new(unwrap_after_check::UnwrapAfterCheck::new()),
        Box::new(eager_expect_message::EagerExpectMessage::new()),
        Box::new(unit_error_type::UnitErrorType::new()),
        Box::new(needless_question_mark::NeedlessQuestionMark::new()),
        Box::new(discarded_error::DiscardedError::new()),
        Box::new(guard_dropped_at_once::GuardDroppedAtOnce::new()),
        Box::new(constant_assertion::ConstantAssertion::new()),
        Box::new(assert_same_arguments::AssertSameArguments::new()),
        Box::new(bool_assert_comparison::BoolAssertComparison::new()),
        Box::new(debug_assert_side_effect::DebugAssertSideEffect::new()),
    ]
}

/// Metadata of a rule in the `tx0/rust` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/rust:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
    }
}
