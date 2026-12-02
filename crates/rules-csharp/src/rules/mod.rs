//! The rules of the C# pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod abs_of_hash_code;
mod accessor_wrong_field;
mod antiforgery_disabled;
mod append_of_concatenation;
mod append_of_to_string;
mod archive_entry_path_traversal;
mod argument_exception_name;
mod array_equals_reference;
mod array_property;
mod array_to_string;
mod assembly_loaded_from_path;
mod async_lambda_as_action;
mod async_suffix_on_sync_method;
mod async_void;
mod async_without_await;
mod await_without_configure;
mod base_only_override;
mod blocking_in_async;
mod blocking_wait_all_in_async;
mod body_on_get_action;
mod bool_assigned_in_condition;
mod bool_literal_comparison;
mod bool_literal_operand;
mod boolean_assert_of_comparison;
mod boolean_ternary;
mod caller_info_parameter_not_last;
mod case_conversion_comparison;
mod cast_after_as;
mod catch_null_reference;
mod cause_dropped_in_catch;
mod certificate_validation_disabled;
mod char_array_iteration;
mod char_as_builder_capacity;
mod check_then_add;
mod class_name_comparison;
mod collapsible_if;
mod command_from_strings;
mod commented_out_code;
mod compare_to_sign;
mod complex_condition;
mod component_parameter_not_public;
mod component_parameter_with_logic;
mod concrete_list_in_public_api;
mod conditional_null_fallback;
mod constant_aead_nonce;
mod constant_array_argument;
mod constant_assertion;
mod constant_condition;
mod constant_initialization_vector;
mod constant_password_salt;
mod cookie_protection_off;
mod cors_any_origin;
mod count_asserted_zero;
mod count_instead_of_any;
mod count_method_on_collection;
mod culture_dependent_parse;
mod culture_sensitive_comparison;
mod debug_assert_effect;
mod deep_nesting;
mod default_value_initializer;
mod delegate_begin_invoke;
mod discarded_iterator_call;
mod disposable_field_not_disposed;
mod disposable_not_disposed;
mod disposable_owner_not_disposable;
mod dispose_without_base_call;
mod disposed_object_returned;
mod double_checked_lock_not_volatile;
mod doubled_unary;
mod dropped_delay;
mod dsa_signature;
mod dtd_processing_enabled;
mod duplicate_condition;
mod duplicate_test_data;
mod duplicated_string_literal;
mod eager_boolean_operator;
mod ecb_mode;
mod else_after_return;
mod empty_array_allocation;
mod empty_block;
mod empty_catch;
mod empty_database_password;
mod empty_finalizer;
mod empty_finally;
mod empty_guid_created;
mod empty_interface;
mod empty_string_comparison;
mod enum_type_suffix;
mod equality_assert_of_null_or_bool;
mod equality_operator_without_equals;
mod equals_casts_unchecked;
mod equals_null;
mod equals_without_get_hash_code;
mod equatable_without_object_equality;
mod event_raised_without_subscribers_check;
mod exception_details_in_response;
mod exception_name_suffix;
mod exception_not_thrown;
mod exception_without_standard_constructors;
mod expected_exception_attribute;
mod expected_value_second;
mod exposed_static_array;
mod fact_with_parameters;
mod few_key_iterations;
mod field_could_be_readonly;
mod filter_after_materializing;
mod filter_before_terminal;
mod finalizer_not_suppressed;
mod flags_enum_values;
mod flags_enum_without_zero;
mod floating_point_equality;
mod format_arguments;
mod format_without_placeholders;
mod forwarded_headers_from_any_proxy;
mod gc_collect;
mod general_catch;
mod goto_statement;
mod hardcoded_credential;
mod hash_code_of_mutable_field;
mod header_added_twice_throws;
mod high_complexity;
mod https_metadata_not_required;
mod identical_branches;
mod identical_operands;
mod identity_select;
mod if_return_bool;
mod ignored_immutable_result;
mod ignored_linq_result;
mod ignored_pure_call;
mod ignored_read_count;
mod ignored_string_result;
mod implicit_access_modifier;
mod impossible_mask_test;
mod impossible_range;
mod include_by_string;
mod index_at_length;
mod index_of_above_zero;
mod insecure_deserializer;
mod int_product_widened;
mod integer_division;
mod interface_without_i_prefix;
mod interpolated_log_message;
mod interpolation_without_holes;
mod js_invokable_not_public;
mod key_derivation_default_hash;
mod keys_contains;
mod lambda_unsubscribe;
mod last_error_without_set_last_error;
mod ldap_anonymous_bind;
mod ldap_filter_from_strings;
mod linq_on_indexable;
mod literal_crypto_key;
mod local_clock_read;
mod local_name_casing;
mod local_shadows_field;
mod lock_on_mutable_field;
mod lock_on_new_object;
mod lock_on_weak_identity;
mod log_template_arguments;
mod long_file;
mod long_lambda;
mod long_method;
mod long_parameter_list;
mod lookup_then_index;
mod loop_condition_unchanged;
mod loop_counter_assigned;
mod loop_runs_once;
mod loop_steps_other_variable;
mod many_methods;
mod many_returns;
mod many_type_parameters;
mod materialized_to_count;
mod method_name_casing;
mod midpoint_rounding_default;
mod misleading_indentation;
mod mismatched_unlock;
mod modified_while_iterating;
mod monitor_without_finally;
mod mutable_static_field;
mod nan_comparison;
mod native_charset_mismatch;
mod negated_comparison;
mod negative_hash_index;
mod negative_size_check;
mod nested_conditional;
mod new_http_client;
mod not_implemented_thrown;
mod null_check_wrong_operator;
mod null_dereference_across_calls;
mod null_dereferenced_when_null;
mod null_or_empty_written_out;
mod null_task_returned;
mod nullable_value_unchecked;
mod object_identity_in_value_equality;
mod obsolete_tls_version;
mod obsolete_without_message;
mod odd_test_with_one;
mod one_way_operation_returns_value;
mod out_parameter;
mod overwritten_before_read;
mod overwritten_entry;
mod overwritten_increment;
mod parallel_loop_shared_collection;
mod parameter_overwritten_unread;
mod permissive_content_security_policy;
mod predictable_random_secret;
mod predictable_temp_file;
mod process_exit_in_library;
mod public_abstract_constructor;
mod public_field;
mod public_nested_type;
mod query_enumerated_twice;
mod random_created_in_loop;
mod raw_html_from_value;
mod readonly_static_literal;
mod recursive_equality_operator;
mod recursive_method;
mod recursive_property;
mod redundant_empty_constructor;
mod redundant_to_string;
mod reference_equals_value_type;
mod regex_backtracking;
mod regex_built_in_loop;
mod regex_without_timeout;
mod region_directive;
mod repeated_order_by;
mod request_size_unlimited;
mod request_validation_disabled;
mod reserved_exception_thrown;
mod rethrow_loses_stack;
mod return_of_fresh_local;
mod returned_postfix_increment;
mod reversed_assign_operator;
mod revocation_check_disabled;
mod rooted_path_combined;
mod rounded_integer_division;
mod rsa_pkcs1_encryption;
mod same_argument_twice;
mod save_changes_in_async;
mod save_changes_in_loop;
mod sealed_type_protected_member;
mod second_service_provider;
mod self_assignment;
mod self_bulk_operation;
mod serialization_callback_signature;
mod settable_collection_property;
mod setter_ignores_value;
mod several_declarators;
mod several_types_in_file;
mod several_unmatched_value_parameters;
mod shift_range;
mod short_rsa_key;
mod single_character_string_argument;
mod singleton_db_context;
mod skipped_test_without_reason;
mod sleep_in_test;
mod small_switch;
mod sort_then_reverse;
mod sql_from_strings;
mod sta_thread_missing;
mod start_new_async_lambda;
mod static_field_read_before_initialized;
mod static_field_set_by_instance;
mod static_holder_class;
mod static_member_of_generic_type;
mod stray_semicolon_body;
mod string_concat_in_loop;
mod suppress_finalize_other_object;
mod swapped_argument_exception_arguments;
mod swapped_arguments;
mod switch_without_default;
mod sync_over_async;
mod taint_flows;
mod task_comment;
mod task_method_without_async_suffix;
mod task_returned_from_using;
mod task_without_scheduler;
mod test_class_not_public;
mod test_data_arity;
mod test_method_not_public;
mod test_setup_wrong_signature;
mod test_without_assertion;
mod theory_without_data;
mod thread_abort;
mod thread_static_misuse;
mod throw_in_finally;
mod throw_in_getter;
mod throw_in_identity_member;
mod throwing_finalizer;
mod to_string_returns_null;
mod token_none_despite_parameter;
mod token_validation_disabled;
mod transfer_without_tls;
mod type_check_then_cast;
mod type_filter_then_cast;
mod type_name_casing;
mod type_name_differs_from_file;
mod type_name_handling;
mod type_of_type;
mod type_parameter_without_t_prefix;
mod type_tested_in_catch;
mod unawaited_async_call;
mod unawaited_throws_assertion;
mod unguarded_developer_exception_page;
mod unity_empty_message;
mod unity_lookup_every_frame;
mod unity_message_wrong_case;
mod unity_method_by_name;
mod unity_object_created_with_new;
mod unity_object_null_propagation;
mod unity_tag_compared_as_string;
mod unprotected_semaphore_release;
mod unreachable_statement;
mod unsafe_type_resolver;
mod unsigned_sign_test;
mod unused_cancellation_token;
mod unused_local;
mod unused_parameter;
mod unused_private_field;
mod unused_private_method;
mod useless_catch;
mod using_variable_disposed;
mod value_task_consumed_twice;
mod virtual_call_in_constructor;
mod volatile_compound;
mod weak_cipher;
mod weak_cookie_policy;
mod weak_hash;
mod world_writable_file_mode;
mod write_only_property;
mod wrong_loop_direction;
mod xml_resolver_enabled;
mod xpath_from_strings;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules = Vec::new();
    rules.extend(comparisons_and_operands());
    rules.extend(exceptions());
    rules.extend(taint_flows::rules());
    rules.extend(concurrency());
    rules.extend(library_contracts());
    rules.extend(security());
    rules.extend(design());
    rules.extend(metrics_and_performance());
    rules.extend(values_and_conditions());
    rules.extend(async_and_threads());
    rules.extend(exceptions_and_disposal());
    rules.extend(api_design());
    rules.extend(readability());
    rules.extend(security_settings());
    rules.extend(frameworks());
    rules.extend(unit_tests());
    rules.extend(collections_and_strings());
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
        Box::new(null_dereference_across_calls::NullDereferenceAcrossCalls::new()),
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
        Box::new(mismatched_unlock::MismatchedUnlock::new()),
        Box::new(sta_thread_missing::StaThreadMissing::new()),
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
        Box::new(caller_info_parameter_not_last::CallerInfoParameterNotLast::new()),
        Box::new(one_way_operation_returns_value::OneWayOperationReturnsValue::new()),
        Box::new(serialization_callback_signature::SerializationCallbackSignature::new()),
        Box::new(last_error_without_set_last_error::LastErrorWithoutSetLastError::new()),
        Box::new(native_charset_mismatch::NativeCharsetMismatch::new()),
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
        Box::new(equatable_without_object_equality::EquatableWithoutObjectEquality::new()),
        Box::new(object_identity_in_value_equality::ObjectIdentityInValueEquality::new()),
        Box::new(hash_code_of_mutable_field::HashCodeOfMutableField::new()),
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
        Box::new(loop_runs_once::LoopRunsOnce::new()),
        Box::new(reversed_assign_operator::ReversedAssignOperator::new()),
        Box::new(misleading_indentation::MisleadingIndentation::new()),
        Box::new(overwritten_entry::OverwrittenEntry::new()),
        Box::new(self_bulk_operation::SelfBulkOperation::new()),
        Box::new(swapped_arguments::SwappedArguments::new()),
        Box::new(static_field_read_before_initialized::StaticFieldReadBeforeInitialized::new()),
        Box::new(accessor_wrong_field::AccessorWrongField::new()),
    ]
}

/// Tasks that are dropped or blocked on, and state shared between threads.
fn async_and_threads() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(dropped_delay::DroppedDelay::new()),
        Box::new(unawaited_async_call::UnawaitedAsyncCall::new()),
        Box::new(async_lambda_as_action::AsyncLambdaAsAction::new()),
        Box::new(async_without_await::AsyncWithoutAwait::new()),
        Box::new(async_suffix_on_sync_method::AsyncSuffixOnSyncMethod::new()),
        Box::new(task_method_without_async_suffix::TaskMethodWithoutAsyncSuffix::new()),
        Box::new(sync_over_async::SyncOverAsync::new()),
        Box::new(await_without_configure::AwaitWithoutConfigure::new()),
        Box::new(task_without_scheduler::TaskWithoutScheduler::new()),
        Box::new(start_new_async_lambda::StartNewAsyncLambda::new()),
        Box::new(lock_on_mutable_field::LockOnMutableField::new()),
        Box::new(double_checked_lock_not_volatile::DoubleCheckedLockNotVolatile::new()),
        Box::new(static_field_set_by_instance::StaticFieldSetByInstance::new()),
        Box::new(unprotected_semaphore_release::UnprotectedSemaphoreRelease::new()),
        Box::new(task_returned_from_using::TaskReturnedFromUsing::new()),
        Box::new(parallel_loop_shared_collection::ParallelLoopSharedCollection::new()),
        Box::new(unused_cancellation_token::UnusedCancellationToken::new()),
    ]
}

/// Exceptions that lose information or appear where callers do not expect them, and resources that are disposed wrongly.
fn exceptions_and_disposal() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(throw_in_getter::ThrowInGetter::new()),
        Box::new(throw_in_identity_member::ThrowInIdentityMember::new()),
        Box::new(cause_dropped_in_catch::CauseDroppedInCatch::new()),
        Box::new(swapped_argument_exception_arguments::SwappedArgumentExceptionArguments::new()),
        Box::new(exception_name_suffix::ExceptionNameSuffix::new()),
        Box::new(exception_without_standard_constructors::ExceptionWithoutStandardConstructors::new()),
        Box::new(not_implemented_thrown::NotImplementedThrown::new()),
        Box::new(type_tested_in_catch::TypeTestedInCatch::new()),
        Box::new(empty_finally::EmptyFinally::new()),
        Box::new(finalizer_not_suppressed::FinalizerNotSuppressed::new()),
        Box::new(suppress_finalize_other_object::SuppressFinalizeOtherObject::new()),
        Box::new(disposed_object_returned::DisposedObjectReturned::new()),
        Box::new(using_variable_disposed::UsingVariableDisposed::new()),
        Box::new(disposable_owner_not_disposable::DisposableOwnerNotDisposable::new()),
        Box::new(disposable_field_not_disposed::DisposableFieldNotDisposed::new()),
        Box::new(equals_without_get_hash_code::EqualsWithoutGetHashCode::new()),
        Box::new(equality_operator_without_equals::EqualityOperatorWithoutEquals::new()),
        Box::new(to_string_returns_null::ToStringReturnsNull::new()),
        Box::new(equals_casts_unchecked::EqualsCastsUnchecked::new()),
    ]
}

/// The shape of public types and members, as the .NET design guidelines describe it.
fn api_design() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(array_property::ArrayProperty::new()),
        Box::new(write_only_property::WriteOnlyProperty::new()),
        Box::new(public_nested_type::PublicNestedType::new()),
        Box::new(static_member_of_generic_type::StaticMemberOfGenericType::new()),
        Box::new(settable_collection_property::SettableCollectionProperty::new()),
        Box::new(concrete_list_in_public_api::ConcreteListInPublicApi::new()),
        Box::new(out_parameter::OutParameter::new()),
        Box::new(many_type_parameters::ManyTypeParameters::new()),
        Box::new(readonly_static_literal::ReadonlyStaticLiteral::new()),
        Box::new(default_value_initializer::DefaultValueInitializer::new()),
        Box::new(redundant_empty_constructor::RedundantEmptyConstructor::new()),
        Box::new(base_only_override::BaseOnlyOverride::new()),
        Box::new(obsolete_without_message::ObsoleteWithoutMessage::new()),
        Box::new(flags_enum_without_zero::FlagsEnumWithoutZero::new()),
        Box::new(enum_type_suffix::EnumTypeSuffix::new()),
        Box::new(interface_without_i_prefix::InterfaceWithoutIPrefix::new()),
        Box::new(type_parameter_without_t_prefix::TypeParameterWithoutTPrefix::new()),
        Box::new(type_name_casing::TypeNameCasing::new()),
        Box::new(method_name_casing::MethodNameCasing::new()),
        Box::new(local_name_casing::LocalNameCasing::new()),
        Box::new(several_types_in_file::SeveralTypesInFile::new()),
        Box::new(type_name_differs_from_file::TypeNameDiffersFromFile::new()),
        Box::new(implicit_access_modifier::ImplicitAccessModifier::new()),
        Box::new(several_declarators::SeveralDeclarators::new()),
        Box::new(field_could_be_readonly::FieldCouldBeReadonly::new()),
        Box::new(unused_private_field::UnusedPrivateField::new()),
        Box::new(unused_private_method::UnusedPrivateMethod::new()),
        Box::new(unused_parameter::UnusedParameter::new()),
        Box::new(unused_local::UnusedLocal::new()),
    ]
}

/// Code that can say the same thing more directly.
fn readability() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(if_return_bool::IfReturnBool::new()),
        Box::new(conditional_null_fallback::ConditionalNullFallback::new()),
        Box::new(redundant_to_string::RedundantToString::new()),
        Box::new(return_of_fresh_local::ReturnOfFreshLocal::new()),
        Box::new(switch_without_default::SwitchWithoutDefault::new()),
        Box::new(small_switch::SmallSwitch::new()),
        Box::new(region_directive::RegionDirective::new()),
        Box::new(commented_out_code::CommentedOutCode::new()),
        Box::new(duplicated_string_literal::DuplicatedStringLiteral::new()),
        Box::new(long_lambda::LongLambda::new()),
        Box::new(many_methods::ManyMethods::new()),
        Box::new(null_or_empty_written_out::NullOrEmptyWrittenOut::new()),
        Box::new(negated_comparison::NegatedComparison::new()),
        Box::new(else_after_return::ElseAfterReturn::new()),
        Box::new(local_shadows_field::LocalShadowsField::new()),
        Box::new(sealed_type_protected_member::SealedTypeProtectedMember::new()),
    ]
}

/// Cryptography, transport and web settings that weaken protection, and injection built in one method.
fn security_settings() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(obsolete_tls_version::ObsoleteTlsVersion::new()),
        Box::new(predictable_random_secret::PredictableRandomSecret::new()),
        Box::new(xml_resolver_enabled::XmlResolverEnabled::new()),
        Box::new(xpath_from_strings::XpathFromStrings::new()),
        Box::new(ldap_filter_from_strings::LdapFilterFromStrings::new()),
        Box::new(regex_without_timeout::RegexWithoutTimeout::new()),
        Box::new(regex_backtracking::RegexExponentialBacktracking::new()),
        Box::new(regex_backtracking::RegexPolynomialBacktracking::new()),
        Box::new(regex_backtracking::RegexBacktrackingOnInput::new()),
        Box::new(cors_any_origin::CorsAnyOrigin::new()),
        Box::new(antiforgery_disabled::AntiforgeryDisabled::new()),
        Box::new(request_validation_disabled::RequestValidationDisabled::new()),
        Box::new(raw_html_from_value::RawHtmlFromValue::new()),
        Box::new(token_validation_disabled::TokenValidationDisabled::new()),
        Box::new(predictable_temp_file::PredictableTempFile::new()),
        Box::new(assembly_loaded_from_path::AssemblyLoadedFromPath::new()),
        Box::new(rsa_pkcs1_encryption::RsaPkcs1Encryption::new()),
        Box::new(constant_initialization_vector::ConstantInitializationVector::new()),
        Box::new(literal_crypto_key::LiteralCryptoKey::new()),
        Box::new(unguarded_developer_exception_page::UnguardedDeveloperExceptionPage::new()),
        Box::new(exception_details_in_response::ExceptionDetailsInResponse::new()),
        Box::new(request_size_unlimited::RequestSizeUnlimited::new()),
        Box::new(weak_cookie_policy::WeakCookiePolicy::new()),
        Box::new(archive_entry_path_traversal::ArchiveEntryPathTraversal::new()),
        Box::new(key_derivation_default_hash::KeyDerivationDefaultHash::new()),
        Box::new(dsa_signature::DsaSignature::new()),
        Box::new(revocation_check_disabled::RevocationCheckDisabled::new()),
        Box::new(world_writable_file_mode::WorldWritableFileMode::new()),
        Box::new(constant_password_salt::ConstantPasswordSalt::new()),
        Box::new(empty_database_password::EmptyDatabasePassword::new()),
        Box::new(ldap_anonymous_bind::LdapAnonymousBind::new()),
        Box::new(transfer_without_tls::TransferWithoutTls::new()),
        Box::new(permissive_content_security_policy::PermissiveContentSecurityPolicy::new()),
        Box::new(constant_aead_nonce::ConstantAeadNonce::new()),
        Box::new(forwarded_headers_from_any_proxy::ForwardedHeadersFromAnyProxy::new()),
        Box::new(https_metadata_not_required::HttpsMetadataNotRequired::new()),
    ]
}

/// Misuse of ASP.NET Core, Entity Framework Core, Blazor and Unity, where the file shows the framework.
fn frameworks() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(second_service_provider::SecondServiceProvider::new()),
        Box::new(singleton_db_context::SingletonDbContext::new()),
        Box::new(body_on_get_action::BodyOnGetAction::new()),
        Box::new(header_added_twice_throws::HeaderAddedTwiceThrows::new()),
        Box::new(save_changes_in_async::SaveChangesInAsync::new()),
        Box::new(save_changes_in_loop::SaveChangesInLoop::new()),
        Box::new(filter_after_materializing::FilterAfterMaterializing::new()),
        Box::new(include_by_string::IncludeByString::new()),
        Box::new(component_parameter_not_public::ComponentParameterNotPublic::new()),
        Box::new(component_parameter_with_logic::ComponentParameterWithLogic::new()),
        Box::new(several_unmatched_value_parameters::SeveralUnmatchedValueParameters::new()),
        Box::new(unity_lookup_every_frame::UnityLookupEveryFrame::new()),
        Box::new(unity_empty_message::UnityEmptyMessage::new()),
        Box::new(unity_message_wrong_case::UnityMessageWrongCase::new()),
        Box::new(unity_tag_compared_as_string::UnityTagComparedAsString::new()),
        Box::new(unity_object_null_propagation::UnityObjectNullPropagation::new()),
        Box::new(unity_object_created_with_new::UnityObjectCreatedWithNew::new()),
        Box::new(unity_method_by_name::UnityMethodByName::new()),
        Box::new(js_invokable_not_public::JsInvokableNotPublic::new()),
    ]
}

/// Tests that never run, never check anything, or check the wrong way round, in xUnit, `NUnit` and `MSTest`.
fn unit_tests() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(test_method_not_public::TestMethodNotPublic::new()),
        Box::new(test_class_not_public::TestClassNotPublic::new()),
        Box::new(theory_without_data::TheoryWithoutData::new()),
        Box::new(fact_with_parameters::FactWithParameters::new()),
        Box::new(test_data_arity::TestDataArity::new()),
        Box::new(duplicate_test_data::DuplicateTestData::new()),
        Box::new(test_without_assertion::TestWithoutAssertion::new()),
        Box::new(unawaited_throws_assertion::UnawaitedThrowsAssertion::new()),
        Box::new(expected_value_second::ExpectedValueSecond::new()),
        Box::new(boolean_assert_of_comparison::BooleanAssertOfComparison::new()),
        Box::new(equality_assert_of_null_or_bool::EqualityAssertOfNullOrBool::new()),
        Box::new(constant_assertion::ConstantAssertion::new()),
        Box::new(sleep_in_test::SleepInTest::new()),
        Box::new(expected_exception_attribute::ExpectedExceptionAttribute::new()),
        Box::new(skipped_test_without_reason::SkippedTestWithoutReason::new()),
        Box::new(count_asserted_zero::CountAssertedZero::new()),
        Box::new(test_setup_wrong_signature::TestSetupWrongSignature::new()),
    ]
}

/// Collections, LINQ and strings used in a slower or roundabout way.
fn collections_and_strings() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(filter_before_terminal::FilterBeforeTerminal::new()),
        Box::new(count_method_on_collection::CountMethodOnCollection::new()),
        Box::new(linq_on_indexable::LinqOnIndexable::new()),
        Box::new(identity_select::IdentitySelect::new()),
        Box::new(type_filter_then_cast::TypeFilterThenCast::new()),
        Box::new(sort_then_reverse::SortThenReverse::new()),
        Box::new(materialized_to_count::MaterializedToCount::new()),
        Box::new(check_then_add::CheckThenAdd::new()),
        Box::new(keys_contains::KeysContains::new()),
        Box::new(single_character_string_argument::SingleCharacterStringArgument::new()),
        Box::new(append_of_to_string::AppendOfToString::new()),
        Box::new(append_of_concatenation::AppendOfConcatenation::new()),
        Box::new(regex_built_in_loop::RegexBuiltInLoop::new()),
        Box::new(empty_string_comparison::EmptyStringComparison::new()),
        Box::new(culture_sensitive_comparison::CultureSensitiveComparison::new()),
        Box::new(local_clock_read::LocalClockRead::new()),
        Box::new(constant_array_argument::ConstantArrayArgument::new()),
        Box::new(query_enumerated_twice::QueryEnumeratedTwice::new()),
        Box::new(value_task_consumed_twice::ValueTaskConsumedTwice::new()),
    ]
}

/// Metadata of a rule in the `tx0/csharp` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo::new("csharp", name, tier, level, tags, summary)
}
