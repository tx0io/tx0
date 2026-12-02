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
        $name:ident, $id:literal, $tier:ident, $level:ident, [$($tag:literal),*], $summary:literal,
        project: $project:expr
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

            fn project_file(&self) -> Option<tx0_rule::ProjectFile> {
                Some($project)
            }

            fn check(&self, cx: &mut tx0_rule::Context<'_>) {
                Self::run(cx);
            }
        }
    };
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

mod alloc_result_unchecked;
mod allocating_fallback;
mod any_equals;
mod approximate_constant;
mod arc_of_cell;
mod as_deref_by_hand;
mod assert_is_ok;
mod assert_same_arguments;
mod async_block_dropped;
mod atomic_load_store;
mod bind_all_interfaces;
mod bit_mask_impossible;
mod block_on_in_async;
mod blocking_call_in_async;
mod blocking_io_in_async;
mod bool_assert_comparison;
mod bool_literal_comparison;
mod box_default;
mod boxed_collection;
mod boxed_error_public;
mod bytes_count;
mod cast_truncates_literal;
mod char_as_u8;
mod chars_next_compared;
mod chars_nth_in_loop;
mod cleartext_url;
mod cloned_collect_vec;
mod cmp_with_ordering;
mod collapsible_if;
mod collect_then_count;
mod collect_then_is_empty;
mod compare_with_none;
mod complex_condition;
mod condvar_without_loop;
mod const_to_mut_cast;
mod constant_assertion;
mod constant_iv;
mod cookie_without_protection;
mod cors_any_origin;
mod dangling_cstring_pointer;
mod debug_assert_side_effect;
mod debug_with_secret;
mod deep_nesting;
mod deny_warnings;
mod derive_with_manual_counterpart;
mod digit_grouping;
mod digit_radix_ten;
mod discarded_error;
mod double_lock;
mod double_negation;
mod drop_of_reference;
mod duplicate_condition;
mod eager_expect_message;
mod else_after_return;
mod empty_doc_comment;
mod empty_expect;
mod empty_loop;
mod empty_string_new;
mod empty_string_println;
mod env_set_var;
mod err_question_mark;
mod error_cause_discarded;
mod excessive_float_precision;
mod exit_in_library;
mod exit_status_ignored;
mod expect_outside_tests;
mod explicit_iter_loop;
mod extend_cloned;
mod extern_crate_item;
mod filter_map_identity;
mod filter_map_next;
mod filter_some_unwrap;
mod filter_then_next;
mod find_is_some;
mod fixed_temp_path;
mod float_literal_equality;
mod float_literal_to_int;
mod fn_bool_params;
mod format_in_format;
mod from_utf8_unchecked;
mod get_is_some;
mod guard_dropped_at_once;
mod hardcoded_credential;
mod high_complexity;
mod identical_branches;
mod identical_match_arms;
mod identical_operands;
mod identity_map;
mod identity_map_err;
mod identity_operation;
mod if_let_only_checks;
mod ignored_test_reason;
mod impossible_length_check;
mod index_into_empty_vec;
mod index_loop;
mod index_one_past_end;
mod index_outside_tests;
mod infinite_iterator_consumed;
mod inherent_to_string;
mod inline_always;
mod int_plus_one;
mod invisible_character;
mod io_amount_ignored;
mod iter_count_len;
mod iter_nth_get;
mod jwt_without_validation;
mod large_stack_array;
mod lazy_adapter_dropped;
mod leading_zero_literal;
mod leftover_dbg;
mod leftover_placeholder;
mod len_without_is_empty;
mod len_zero_comparison;
mod let_and_return;
mod linked_list;
mod lock_held_across_await;
mod long_file;
mod long_function;
mod long_parameter_list;
mod loop_over_option;
mod manual_assert;
mod manual_range_contains;
mod many_bool_fields;
mod map_clone_closure;
mod map_or_bool;
mod map_then_flatten;
mod match_on_bool;
mod mem_forget;
mod midpoint_overflow;
mod mismatched_shared_cell;
mod missing_else;
mod missing_errors_doc;
mod missing_safety_doc;
mod mixed_case_hex;
mod module_inception;
mod multiply_by_minus_one;
mod mut_from_shared;
mod mutex_of_primitive;
mod nan_comparison;
mod ne_in_partial_eq;
mod needless_bool_if;
mod needless_question_mark;
mod needless_return;
mod negated_condition_with_else;
mod negated_equality;
mod nested_option;
mod new_without_default;
mod newline_in_format;
mod octal_like_escape;
mod ok_then_expect;
mod owned_type_reference_param;
mod panic_across_ffi;
mod panic_in_drop;
mod panic_in_result_fn;
mod panic_outside_tests;
mod partial_cmp_unwrap;
mod path_join_absolute;
mod pointer_to_temporary;
mod print_in_library;
mod print_literal_argument;
mod push_str_format;
mod push_str_single_char;
mod rc_string;
mod read_line_not_cleared;
mod readonly_false;
mod recursive_display;
mod redundant_binding_pattern;
mod redundant_box;
mod redundant_closure;
mod redundant_field_names;
mod regex_in_loop;
mod remainder_by_one;
mod remove_front_in_loop;
mod replace_with_default;
mod replace_with_none;
mod request_path_traversal;
mod reversed_assign_operator;
mod reversed_range;
mod secret_in_log;
mod seeded_rng;
mod self_assignment;
mod send_sync_without_bound;
mod serde_duplicate_rename;
mod serde_flatten_deny;
mod shared_pointer_in_vec_repeat;
mod shell_command_built;
mod shift_precedence;
mod single_arm_match;
mod single_char_pattern;
mod skip_next;
mod sql_built_with_format;
mod static_lifetime_in_const;
mod static_mut;
mod step_by_zero;
mod str_as_bytes;
mod suspicious_assign_operator;
mod swap_without_temp;
mod task_comment;
mod thread_handle_dropped;
mod tls_verification_disabled;
mod to_string_in_format;
mod too_many_returns;
mod transmute_call;
mod transmute_to_static;
mod trim_split_whitespace;
mod undocumented_unsafe_block;
mod undocumented_unsafe_impl;
mod uninit_vec;
mod uninitialized_memory;
mod unit_error_type;
mod unit_return_type;
mod unreadable_literal;
mod unused_async;
mod unwrap_after_check;
mod unwrap_after_failed_check;
mod unwrap_or_default_closure;
mod unwrap_or_else_panic;
mod unwrap_outside_tests;
mod upper_case_acronym;
mod useless_format;
mod weak_cipher;
mod weak_hash;
mod weak_key_size;
mod weak_rng_for_secret;
mod while_let_next;
mod while_true;
mod wildcard_import;
mod wildcard_in_or_pattern;
mod world_writable_permissions;
mod xor_as_power;
mod zero_divided_by_zero;
mod zero_index_method;
mod zip_entry_path_traversal;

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
        Box::new(cast_truncates_literal::CastTruncatesLiteral::new()),
        Box::new(char_as_u8::CharAsU8::new()),
        Box::new(zero_divided_by_zero::ZeroDividedByZero::new()),
        Box::new(octal_like_escape::OctalLikeEscape::new()),
        Box::new(suspicious_assign_operator::SuspiciousAssignOperator::new()),
        Box::new(swap_without_temp::SwapWithoutTemp::new()),
        Box::new(bit_mask_impossible::BitMaskImpossible::new()),
        Box::new(negated_equality::NegatedEquality::new()),
        Box::new(int_plus_one::IntPlusOne::new()),
        Box::new(multiply_by_minus_one::MultiplyByMinusOne::new()),
        Box::new(manual_range_contains::ManualRangeContains::new()),
        Box::new(wildcard_in_or_pattern::WildcardInOrPattern::new()),
        Box::new(redundant_binding_pattern::RedundantBindingPattern::new()),
        Box::new(excessive_float_precision::ExcessiveFloatPrecision::new()),
        Box::new(digit_grouping::DigitGrouping::new()),
        Box::new(mixed_case_hex::MixedCaseHex::new()),
        Box::new(unreadable_literal::UnreadableLiteral::new()),
        Box::new(float_literal_to_int::FloatLiteralToInt::new()),
        Box::new(cmp_with_ordering::CmpWithOrdering::new()),
        Box::new(midpoint_overflow::MidpointOverflow::new()),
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
        Box::new(panic_in_result_fn::PanicInResultFn::new()),
        Box::new(ok_then_expect::OkThenExpect::new()),
        Box::new(identity_map_err::IdentityMapErr::new()),
        Box::new(err_question_mark::ErrQuestionMark::new()),
        Box::new(empty_expect::EmptyExpect::new()),
        Box::new(boxed_error_public::BoxedErrorPublic::new()),
        Box::new(error_cause_discarded::ErrorCauseDiscarded::new()),
        Box::new(unwrap_or_else_panic::UnwrapOrElsePanic::new()),
        Box::new(assert_is_ok::AssertIsOk::new()),
        Box::new(ignored_test_reason::IgnoredTestReason::new()),
        Box::new(partial_cmp_unwrap::PartialCmpUnwrap::new()),
        Box::new(panic_across_ffi::PanicAcrossFfi::new()),
        Box::new(panic_in_drop::PanicInDrop::new()),
        Box::new(index_into_empty_vec::IndexIntoEmptyVec::new()),
        Box::new(index_one_past_end::IndexOnePastEnd::new()),
        Box::new(exit_status_ignored::ExitStatusIgnored::new()),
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
        Box::new(mut_from_shared::MutFromShared::new()),
        Box::new(mem_forget::MemForget::new()),
        Box::new(uninit_vec::UninitVec::new()),
        Box::new(pointer_to_temporary::PointerToTemporary::new()),
        Box::new(from_utf8_unchecked::FromUtf8Unchecked::new()),
        Box::new(alloc_result_unchecked::AllocResultUnchecked::new()),
        Box::new(send_sync_without_bound::SendSyncWithoutBound::new()),
        Box::new(transmute_to_static::TransmuteToStatic::new()),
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
        Box::new(invisible_character::InvisibleCharacter::new()),
        Box::new(readonly_false::ReadonlyFalse::new()),
        Box::new(seeded_rng::SeededRng::new()),
        Box::new(jwt_without_validation::JwtWithoutValidation::new()),
        Box::new(secret_in_log::SecretInLog::new()),
        Box::new(bind_all_interfaces::BindAllInterfaces::new()),
        Box::new(debug_with_secret::DebugWithSecret::new()),
        Box::new(constant_iv::ConstantIv::new()),
        Box::new(cookie_without_protection::CookieWithoutProtection::new()),
        Box::new(cors_any_origin::CorsAnyOrigin::new()),
        Box::new(weak_key_size::WeakKeySize::new()),
        Box::new(zip_entry_path_traversal::ZipEntryPathTraversal::new()),
        Box::new(weak_rng_for_secret::WeakRngForSecret::new()),
        Box::new(request_path_traversal::RequestPathTraversal::new()),
    ]
}

/// Locks, async code and shared state.
fn concurrency() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(lock_held_across_await::LockHeldAcrossAwait::new()),
        Box::new(blocking_call_in_async::BlockingCallInAsync::new()),
        Box::new(mismatched_shared_cell::MismatchedSharedCell::new()),
        Box::new(mutex_of_primitive::MutexOfPrimitive::new()),
        Box::new(arc_of_cell::ArcOfCell::new()),
        Box::new(async_block_dropped::AsyncBlockDropped::new()),
        Box::new(env_set_var::EnvSetVar::new()),
        Box::new(thread_handle_dropped::ThreadHandleDropped::new()),
        Box::new(block_on_in_async::BlockOnInAsync::new()),
        Box::new(double_lock::DoubleLock::new()),
        Box::new(condvar_without_loop::CondvarWithoutLoop::new()),
        Box::new(atomic_load_store::AtomicLoadStore::new()),
        Box::new(blocking_io_in_async::BlockingIoInAsync::new()),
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
        Box::new(lazy_adapter_dropped::LazyAdapterDropped::new()),
        Box::new(print_literal_argument::PrintLiteralArgument::new()),
        Box::new(empty_string_println::EmptyStringPrintln::new()),
        Box::new(format_in_format::FormatInFormat::new()),
        Box::new(push_str_format::PushStrFormat::new()),
        Box::new(io_amount_ignored::IoAmountIgnored::new()),
        Box::new(shared_pointer_in_vec_repeat::SharedPointerInVecRepeat::new()),
        Box::new(large_stack_array::LargeStackArray::new()),
        Box::new(serde_duplicate_rename::SerdeDuplicateRename::new()),
        Box::new(map_clone_closure::MapCloneClosure::new()),
        Box::new(filter_map_identity::FilterMapIdentity::new()),
        Box::new(map_then_flatten::MapThenFlatten::new()),
        Box::new(filter_map_next::FilterMapNext::new()),
        Box::new(find_is_some::FindIsSome::new()),
        Box::new(skip_next::SkipNext::new()),
        Box::new(chars_next_compared::CharsNextCompared::new()),
        Box::new(single_char_pattern::SingleCharPattern::new()),
        Box::new(str_as_bytes::StrAsBytes::new()),
        Box::new(unwrap_or_default_closure::UnwrapOrDefaultClosure::new()),
        Box::new(cloned_collect_vec::ClonedCollectVec::new()),
        Box::new(bytes_count::BytesCount::new()),
        Box::new(map_or_bool::MapOrBool::new()),
        Box::new(compare_with_none::CompareWithNone::new()),
        Box::new(box_default::BoxDefault::new()),
        Box::new(replace_with_none::ReplaceWithNone::new()),
        Box::new(any_equals::AnyEquals::new()),
        Box::new(if_let_only_checks::IfLetOnlyChecks::new()),
        Box::new(digit_radix_ten::DigitRadixTen::new()),
        Box::new(extend_cloned::ExtendCloned::new()),
        Box::new(as_deref_by_hand::AsDerefByHand::new()),
        Box::new(get_is_some::GetIsSome::new()),
        Box::new(iter_count_len::IterCountLen::new()),
        Box::new(trim_split_whitespace::TrimSplitWhitespace::new()),
        Box::new(filter_some_unwrap::FilterSomeUnwrap::new()),
        Box::new(serde_flatten_deny::SerdeFlattenDeny::new()),
        Box::new(path_join_absolute::PathJoinAbsolute::new()),
        Box::new(chars_nth_in_loop::CharsNthInLoop::new()),
        Box::new(collect_then_is_empty::CollectThenIsEmpty::new()),
        Box::new(push_str_single_char::PushStrSingleChar::new()),
        Box::new(iter_nth_get::IterNthGet::new()),
        Box::new(read_line_not_cleared::ReadLineNotCleared::new()),
        Box::new(remove_front_in_loop::RemoveFrontInLoop::new()),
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
        Box::new(linked_list::LinkedListUse::new()),
        Box::new(redundant_field_names::RedundantFieldNames::new()),
        Box::new(static_lifetime_in_const::StaticLifetimeInConst::new()),
        Box::new(unit_return_type::UnitReturnType::new()),
        Box::new(manual_assert::ManualAssert::new()),
        Box::new(explicit_iter_loop::ExplicitIterLoop::new()),
        Box::new(fn_bool_params::FnBoolParams::new()),
        Box::new(upper_case_acronym::UpperCaseAcronym::new()),
        Box::new(empty_string_new::EmptyStringNew::new()),
        Box::new(redundant_box::RedundantBox::new()),
        Box::new(while_let_next::WhileLetNext::new()),
        Box::new(index_loop::IndexLoop::new()),
        Box::new(inline_always::InlineAlways::new()),
        Box::new(rc_string::RcString::new()),
        Box::new(let_and_return::LetAndReturn::new()),
        Box::new(else_after_return::ElseAfterReturn::new()),
        Box::new(module_inception::ModuleInception::new()),
        Box::new(empty_doc_comment::EmptyDocComment::new()),
        Box::new(missing_errors_doc::MissingErrorsDoc::new()),
        Box::new(new_without_default::NewWithoutDefault::new()),
        Box::new(len_without_is_empty::LenWithoutIsEmpty::new()),
        Box::new(inherent_to_string::InherentToString::new()),
        Box::new(ne_in_partial_eq::NeInPartialEq::new()),
        Box::new(deny_warnings::DenyWarnings::new()),
        Box::new(extern_crate_item::ExternCrateItem::new()),
        Box::new(while_true::WhileTrue::new()),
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
    RuleInfo::new("rust", name, tier, level, tags, summary)
}
