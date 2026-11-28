//! The rules of the C# pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod abs_of_hash_code;
mod argument_exception_name;
mod array_equals_reference;
mod array_to_string;
mod async_void;
mod blocking_in_async;
mod blocking_wait_all_in_async;
mod bool_assigned_in_condition;
mod bool_literal_comparison;
mod bool_literal_operand;
mod boolean_ternary;
mod case_conversion_comparison;
mod cast_after_as;
mod catch_null_reference;
mod certificate_validation_disabled;
mod char_array_iteration;
mod char_as_builder_capacity;
mod class_name_comparison;
mod collapsible_if;
mod command_from_strings;
mod compare_to_sign;
mod complex_condition;
mod constant_condition;
mod cookie_protection_off;
mod count_instead_of_any;
mod culture_dependent_parse;
mod debug_assert_effect;
mod deep_nesting;
mod delegate_begin_invoke;
mod discarded_iterator_call;
mod disposable_not_disposed;
mod dispose_without_base_call;
mod doubled_unary;
mod dtd_processing_enabled;
mod duplicate_condition;
mod eager_boolean_operator;
mod ecb_mode;
mod empty_array_allocation;
mod empty_block;
mod empty_catch;
mod empty_finalizer;
mod empty_guid_created;
mod empty_interface;
mod equals_null;
mod event_raised_without_subscribers_check;
mod exception_not_thrown;
mod exposed_static_array;
mod few_key_iterations;
mod flags_enum_values;
mod floating_point_equality;
mod format_arguments;
mod format_without_placeholders;
mod gc_collect;
mod general_catch;
mod goto_statement;
mod hardcoded_credential;
mod high_complexity;
mod identical_branches;
mod identical_operands;
mod ignored_immutable_result;
mod ignored_linq_result;
mod ignored_pure_call;
mod ignored_read_count;
mod ignored_string_result;
mod impossible_mask_test;
mod impossible_range;
mod index_at_length;
mod index_of_above_zero;
mod insecure_deserializer;
mod int_product_widened;
mod integer_division;
mod interpolated_log_message;
mod interpolation_without_holes;
mod lambda_unsubscribe;
mod lock_on_new_object;
mod lock_on_weak_identity;
mod log_template_arguments;
mod long_file;
mod long_method;
mod long_parameter_list;
mod lookup_then_index;
mod loop_condition_unchanged;
mod loop_counter_assigned;
mod loop_steps_other_variable;
mod many_returns;
mod midpoint_rounding_default;
mod modified_while_iterating;
mod monitor_without_finally;
mod mutable_static_field;
mod nan_comparison;
mod negative_hash_index;
mod negative_size_check;
mod nested_conditional;
mod new_http_client;
mod null_check_wrong_operator;
mod null_dereferenced_when_null;
mod null_task_returned;
mod nullable_value_unchecked;
mod odd_test_with_one;
mod overwritten_before_read;
mod overwritten_increment;
mod parameter_overwritten_unread;
mod process_exit_in_library;
mod public_abstract_constructor;
mod public_field;
mod random_created_in_loop;
mod recursive_equality_operator;
mod recursive_method;
mod recursive_property;
mod reference_equals_value_type;
mod repeated_order_by;
mod reserved_exception_thrown;
mod rethrow_loses_stack;
mod returned_postfix_increment;
mod rooted_path_combined;
mod rounded_integer_division;
mod same_argument_twice;
mod self_assignment;
mod setter_ignores_value;
mod shift_range;
mod short_rsa_key;
mod sql_from_strings;
mod static_holder_class;
mod stray_semicolon_body;
mod string_concat_in_loop;
mod task_comment;
mod thread_abort;
mod thread_static_misuse;
mod throw_in_finally;
mod throwing_finalizer;
mod token_none_despite_parameter;
mod type_check_then_cast;
mod type_name_handling;
mod type_of_type;
mod unreachable_statement;
mod unsafe_type_resolver;
mod unsigned_sign_test;
mod useless_catch;
mod virtual_call_in_constructor;
mod volatile_compound;
mod weak_cipher;
mod weak_hash;
mod wrong_loop_direction;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules = Vec::new();
    rules.extend(comparisons_and_operands());
    rules.extend(exceptions());
    rules.extend(concurrency());
    rules.extend(library_contracts());
    rules.extend(security());
    rules.extend(design());
    rules.extend(metrics_and_performance());
    rules.extend(values_and_conditions());
    rules
}

/// Operands, conditions and branches that cannot be what was meant.
fn comparisons_and_operands() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(duplicate_condition::DuplicateCondition::new()),
        Box::new(identical_branches::IdenticalBranches::new()),
        Box::new(nan_comparison::NanComparison::new()),
        Box::new(wrong_loop_direction::WrongLoopDirection::new()),
        Box::new(compare_to_sign::CompareToSign::new()),
        Box::new(negative_size_check::NegativeSizeCheck::new()),
        Box::new(doubled_unary::DoubledUnary::new()),
        Box::new(overwritten_increment::OverwrittenIncrement::new()),
        Box::new(equals_null::EqualsNull::new()),
        Box::new(type_of_type::TypeOfType::new()),
        Box::new(integer_division::IntegerDivision::new()),
        Box::new(shift_range::ShiftRange::new()),
        Box::new(index_at_length::IndexAtLength::new()),
        Box::new(null_check_wrong_operator::NullCheckWrongOperator::new()),
    ]
}

/// Exceptions that are lost, misdirected or never thrown.
fn exceptions() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(rethrow_loses_stack::RethrowLosesStack::new()),
        Box::new(exception_not_thrown::ExceptionNotThrown::new()),
        Box::new(throw_in_finally::ThrowInFinally::new()),
        Box::new(empty_catch::EmptyCatch::new()),
        Box::new(useless_catch::UselessCatch::new()),
        Box::new(catch_null_reference::CatchNullReference::new()),
        Box::new(general_catch::GeneralCatch::new()),
        Box::new(reserved_exception_thrown::ReservedExceptionThrown::new()),
        Box::new(argument_exception_name::ArgumentExceptionName::new()),
        Box::new(empty_finalizer::EmptyFinalizer::new()),
        Box::new(throwing_finalizer::ThrowingFinalizer::new()),
    ]
}

/// Asynchronous code, locks and threads.
fn concurrency() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(async_void::AsyncVoid::new()),
        Box::new(blocking_in_async::BlockingInAsync::new()),
        Box::new(null_task_returned::NullTaskReturned::new()),
        Box::new(lock_on_weak_identity::LockOnWeakIdentity::new()),
        Box::new(lock_on_new_object::LockOnNewObject::new()),
        Box::new(volatile_compound::VolatileCompound::new()),
        Box::new(thread_static_misuse::ThreadStaticMisuse::new()),
        Box::new(monitor_without_finally::MonitorWithoutFinally::new()),
        Box::new(thread_abort::ThreadAbort::new()),
        Box::new(lambda_unsubscribe::LambdaUnsubscribe::new()),
        Box::new(gc_collect::GcCollect::new()),
    ]
}

/// Calls of library methods that break their contracts or drop their results.
fn library_contracts() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(format_arguments::FormatArguments::new()),
        Box::new(log_template_arguments::LogTemplateArguments::new()),
        Box::new(interpolated_log_message::InterpolatedLogMessage::new()),
        Box::new(ignored_string_result::IgnoredStringResult::new()),
        Box::new(ignored_linq_result::IgnoredLinqResult::new()),
        Box::new(ignored_read_count::IgnoredReadCount::new()),
        Box::new(repeated_order_by::RepeatedOrderBy::new()),
        Box::new(count_instead_of_any::CountInsteadOfAny::new()),
        Box::new(modified_while_iterating::ModifiedWhileIterating::new()),
        Box::new(loop_counter_assigned::LoopCounterAssigned::new()),
        Box::new(cast_after_as::CastAfterAs::new()),
        Box::new(class_name_comparison::ClassNameComparison::new()),
        Box::new(new_http_client::NewHttpClient::new()),
        Box::new(debug_assert_effect::DebugAssertEffect::new()),
        Box::new(array_to_string::ArrayToString::new()),
    ]
}

/// Cryptography, deserialization, transport security and injection.
fn security() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(weak_hash::WeakHash::new()),
        Box::new(weak_cipher::WeakCipher::new()),
        Box::new(ecb_mode::EcbMode::new()),
        Box::new(short_rsa_key::ShortRsaKey::new()),
        Box::new(insecure_deserializer::InsecureDeserializer::new()),
        Box::new(type_name_handling::TypeNameHandling::new()),
        Box::new(certificate_validation_disabled::CertificateValidationDisabled::new()),
        Box::new(sql_from_strings::SqlFromStrings::new()),
        Box::new(hardcoded_credential::HardcodedCredential::new()),
        Box::new(dtd_processing_enabled::DtdProcessingEnabled::new()),
        Box::new(cookie_protection_off::CookieProtectionOff::new()),
        Box::new(few_key_iterations::FewKeyIterations::new()),
        Box::new(unsafe_type_resolver::UnsafeTypeResolver::new()),
        Box::new(command_from_strings::CommandFromStrings::new()),
    ]
}

/// Members and types whose shape works against their purpose.
fn design() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(recursive_property::RecursiveProperty::new()),
        Box::new(recursive_method::RecursiveMethod::new()),
        Box::new(setter_ignores_value::SetterIgnoresValue::new()),
        Box::new(virtual_call_in_constructor::VirtualCallInConstructor::new()),
        Box::new(mutable_static_field::MutableStaticField::new()),
        Box::new(exposed_static_array::ExposedStaticArray::new()),
        Box::new(flags_enum_values::FlagsEnumValues::new()),
        Box::new(public_field::PublicField::new()),
        Box::new(empty_interface::EmptyInterface::new()),
        Box::new(static_holder_class::StaticHolderClass::new()),
        Box::new(public_abstract_constructor::PublicAbstractConstructor::new()),
        Box::new(empty_block::EmptyBlock::new()),
        Box::new(stray_semicolon_body::StraySemicolonBody::new()),
        Box::new(boolean_ternary::BooleanTernary::new()),
        Box::new(nested_conditional::NestedConditional::new()),
        Box::new(collapsible_if::CollapsibleIf::new()),
        Box::new(goto_statement::GotoStatement::new()),
        Box::new(task_comment::TaskComment::new()),
    ]
}

/// Size and complexity, and work that is done more often or more expensively than needed.
fn metrics_and_performance() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(long_method::LongMethod::new()),
        Box::new(long_parameter_list::LongParameterList::new()),
        Box::new(deep_nesting::DeepNesting::new()),
        Box::new(high_complexity::HighComplexity::new()),
        Box::new(complex_condition::ComplexCondition::new()),
        Box::new(long_file::LongFile::new()),
        Box::new(many_returns::ManyReturns::new()),
        Box::new(string_concat_in_loop::StringConcatInLoop::new()),
        Box::new(empty_array_allocation::EmptyArrayAllocation::new()),
        Box::new(case_conversion_comparison::CaseConversionComparison::new()),
        Box::new(interpolation_without_holes::InterpolationWithoutHoles::new()),
        Box::new(bool_literal_comparison::BoolLiteralComparison::new()),
        Box::new(lookup_then_index::LookupThenIndex::new()),
        Box::new(disposable_not_disposed::DisposableNotDisposed::new()),
        Box::new(type_check_then_cast::TypeCheckThenCast::new()),
    ]
}

/// Values, conditions and statements whose result is fixed or lost.
fn values_and_conditions() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(reference_equals_value_type::ReferenceEqualsValueType::new()),
        Box::new(bool_assigned_in_condition::BoolAssignedInCondition::new()),
        Box::new(odd_test_with_one::OddTestWithOne::new()),
        Box::new(unsigned_sign_test::UnsignedSignTest::new()),
        Box::new(int_product_widened::IntProductWidened::new()),
        Box::new(abs_of_hash_code::AbsOfHashCode::new()),
        Box::new(rounded_integer_division::RoundedIntegerDivision::new()),
        Box::new(impossible_mask_test::ImpossibleMaskTest::new()),
        Box::new(impossible_range::ImpossibleRange::new()),
        Box::new(bool_literal_operand::BoolLiteralOperand::new()),
        Box::new(constant_condition::ConstantCondition::new()),
        Box::new(index_of_above_zero::IndexOfAboveZero::new()),
        Box::new(char_as_builder_capacity::CharAsBuilderCapacity::new()),
        Box::new(array_equals_reference::ArrayEqualsReference::new()),
        Box::new(ignored_immutable_result::IgnoredImmutableResult::new()),
        Box::new(ignored_pure_call::IgnoredPureCall::new()),
        Box::new(empty_guid_created::EmptyGuidCreated::new()),
        Box::new(returned_postfix_increment::ReturnedPostfixIncrement::new()),
        Box::new(overwritten_before_read::OverwrittenBeforeRead::new()),
        Box::new(parameter_overwritten_unread::ParameterOverwrittenUnread::new()),
        Box::new(null_dereferenced_when_null::NullDereferencedWhenNull::new()),
        Box::new(loop_steps_other_variable::LoopStepsOtherVariable::new()),
        Box::new(loop_condition_unchanged::LoopConditionUnchanged::new()),
        Box::new(negative_hash_index::NegativeHashIndex::new()),
        Box::new(eager_boolean_operator::EagerBooleanOperator::new()),
        Box::new(unreachable_statement::UnreachableStatement::new()),
        Box::new(discarded_iterator_call::DiscardedIteratorCall::new()),
        Box::new(same_argument_twice::SameArgumentTwice::new()),
        Box::new(event_raised_without_subscribers_check::EventRaisedWithoutSubscribersCheck::new()),
        Box::new(nullable_value_unchecked::NullableValueUnchecked::new()),
        Box::new(culture_dependent_parse::CultureDependentParse::new()),
        Box::new(dispose_without_base_call::DisposeWithoutBaseCall::new()),
        Box::new(floating_point_equality::FloatingPointEquality::new()),
        Box::new(random_created_in_loop::RandomCreatedInLoop::new()),
        Box::new(char_array_iteration::CharArrayIteration::new()),
        Box::new(process_exit_in_library::ProcessExitInLibrary::new()),
        Box::new(format_without_placeholders::FormatWithoutPlaceholders::new()),
        Box::new(blocking_wait_all_in_async::BlockingWaitAllInAsync::new()),
        Box::new(recursive_equality_operator::RecursiveEqualityOperator::new()),
        Box::new(token_none_despite_parameter::TokenNoneDespiteParameter::new()),
        Box::new(rooted_path_combined::RootedPathCombined::new()),
        Box::new(midpoint_rounding_default::MidpointRoundingDefault::new()),
        Box::new(delegate_begin_invoke::DelegateBeginInvoke::new()),
    ]
}

/// Metadata of a rule in the `tx0/csharp` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/csharp:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
    }
}
