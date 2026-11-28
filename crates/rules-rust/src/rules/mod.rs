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

mod allocating_fallback;
mod approximate_constant;
mod assert_same_arguments;
mod blocking_call_in_async;
mod bool_assert_comparison;
mod bool_literal_comparison;
mod boxed_collection;
mod cleartext_url;
mod collapsible_if;
mod collect_then_count;
mod complex_condition;
mod const_to_mut_cast;
mod constant_assertion;
mod dangling_cstring_pointer;
mod debug_assert_side_effect;
mod deep_nesting;
mod derive_with_manual_counterpart;
mod discarded_error;
mod double_negation;
mod drop_of_reference;
mod duplicate_condition;
mod eager_expect_message;
mod empty_loop;
mod exit_in_library;
mod expect_outside_tests;
mod filter_then_next;
mod fixed_temp_path;
mod float_literal_equality;
mod guard_dropped_at_once;
mod hardcoded_credential;
mod high_complexity;
mod identical_branches;
mod identical_match_arms;
mod identical_operands;
mod identity_map;
mod identity_operation;
mod impossible_length_check;
mod index_outside_tests;
mod infinite_iterator_consumed;
mod leading_zero_literal;
mod leftover_dbg;
mod leftover_placeholder;
mod len_zero_comparison;
mod lock_held_across_await;
mod long_file;
mod long_function;
mod long_parameter_list;
mod loop_over_option;
mod many_bool_fields;
mod match_on_bool;
mod mismatched_shared_cell;
mod missing_else;
mod missing_safety_doc;
mod mutex_of_primitive;
mod nan_comparison;
mod needless_bool_if;
mod needless_question_mark;
mod needless_return;
mod negated_condition_with_else;
mod nested_option;
mod newline_in_format;
mod owned_type_reference_param;
mod panic_outside_tests;
mod print_in_library;
mod recursive_display;
mod redundant_closure;
mod regex_in_loop;
mod remainder_by_one;
mod replace_with_default;
mod reversed_assign_operator;
mod reversed_range;
mod self_assignment;
mod shell_command_built;
mod shift_precedence;
mod single_arm_match;
mod sql_built_with_format;
mod static_mut;
mod step_by_zero;
mod task_comment;
mod tls_verification_disabled;
mod to_string_in_format;
mod too_many_returns;
mod transmute_call;
mod undocumented_unsafe_block;
mod undocumented_unsafe_impl;
mod uninitialized_memory;
mod unit_error_type;
mod unused_async;
mod unwrap_after_check;
mod unwrap_after_failed_check;
mod unwrap_outside_tests;
mod useless_format;
mod weak_cipher;
mod weak_hash;
mod wildcard_import;
mod world_writable_permissions;
mod xor_as_power;
mod zero_index_method;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules: Vec<Box<dyn Rule>> = Vec::new();
    rules.extend(operators_and_conditions());
    rules.extend(panics_and_errors());
    rules.extend(unsafe_code());
    rules.extend(security());
    rules.extend(concurrency());
    rules.extend(api_misuse());
    rules.extend(design());
    rules.extend(metrics());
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

/// Unsafe code and memory.
fn unsafe_code() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(undocumented_unsafe_block::UndocumentedUnsafeBlock::new()),
        Box::new(missing_safety_doc::MissingSafetyDoc::new()),
        Box::new(undocumented_unsafe_impl::UndocumentedUnsafeImpl::new()),
        Box::new(uninitialized_memory::UninitializedMemory::new()),
        Box::new(transmute_call::TransmuteCall::new()),
        Box::new(const_to_mut_cast::ConstToMutCast::new()),
        Box::new(dangling_cstring_pointer::DanglingCstringPointer::new()),
        Box::new(static_mut::StaticMut::new()),
        Box::new(drop_of_reference::DropOfReference::new()),
    ]
}

/// Security patterns: commands, TLS, secrets, cryptography, queries and files.
fn security() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(shell_command_built::ShellCommandBuilt::new()),
        Box::new(tls_verification_disabled::TlsVerificationDisabled::new()),
        Box::new(hardcoded_credential::HardcodedCredential::new()),
        Box::new(weak_hash::WeakHash::new()),
        Box::new(weak_cipher::WeakCipher::new()),
        Box::new(sql_built_with_format::SqlBuiltWithFormat::new()),
        Box::new(world_writable_permissions::WorldWritablePermissions::new()),
        Box::new(fixed_temp_path::FixedTempPath::new()),
        Box::new(cleartext_url::CleartextUrl::new()),
    ]
}

/// Locks, async code and shared state.
fn concurrency() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(lock_held_across_await::LockHeldAcrossAwait::new()),
        Box::new(blocking_call_in_async::BlockingCallInAsync::new()),
        Box::new(mismatched_shared_cell::MismatchedSharedCell::new()),
        Box::new(mutex_of_primitive::MutexOfPrimitive::new()),
    ]
}

/// Misused standard library APIs, iterators and formatting.
fn api_misuse() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(infinite_iterator_consumed::InfiniteIteratorConsumed::new()),
        Box::new(loop_over_option::LoopOverOption::new()),
        Box::new(recursive_display::RecursiveDisplay::new()),
        Box::new(derive_with_manual_counterpart::DeriveWithManualCounterpart::new()),
        Box::new(regex_in_loop::RegexInLoop::new()),
        Box::new(replace_with_default::ReplaceWithDefault::new()),
        Box::new(identity_map::IdentityMap::new()),
        Box::new(filter_then_next::FilterThenNext::new()),
        Box::new(collect_then_count::CollectThenCount::new()),
        Box::new(allocating_fallback::AllocatingFallback::new()),
        Box::new(zero_index_method::ZeroIndexMethod::new()),
        Box::new(useless_format::UselessFormat::new()),
        Box::new(to_string_in_format::ToStringInFormat::new()),
        Box::new(newline_in_format::NewlineInFormat::new()),
    ]
}

/// Types, signatures, imports and style.
fn design() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(boxed_collection::BoxedCollection::new()),
        Box::new(owned_type_reference_param::OwnedTypeReferenceParam::new()),
        Box::new(nested_option::NestedOption::new()),
        Box::new(wildcard_import::WildcardImport::new()),
        Box::new(needless_return::NeedlessReturn::new()),
        Box::new(redundant_closure::RedundantClosure::new()),
        Box::new(unused_async::UnusedAsync::new()),
        Box::new(many_bool_fields::ManyBoolFields::new()),
        Box::new(task_comment::TaskComment::new()),
    ]
}

/// Size and complexity, with configurable maximums.
fn metrics() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(long_function::LongFunction::new()),
        Box::new(long_parameter_list::LongParameterList::new()),
        Box::new(deep_nesting::DeepNesting::new()),
        Box::new(high_complexity::HighComplexity::new()),
        Box::new(long_file::LongFile::new()),
        Box::new(complex_condition::ComplexCondition::new()),
        Box::new(too_many_returns::TooManyReturns::new()),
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
