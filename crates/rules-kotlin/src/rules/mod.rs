//! The rules of the Kotlin pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod abs_of_random;
mod abstract_without_abstract;
mod array_equality;
mod array_in_annotation;
mod array_to_string;
mod assert_arguments_swapped;
mod assert_boolean_literal;
mod assert_in_production;
mod assert_same_arguments;
mod assert_true_equality;
mod async_await_at_once;
mod async_task;
mod atomic_read_then_write;
mod biometric_without_crypto;
mod blocking_in_coroutine;
mod boolean_complexity;
mod boolean_literal_branches;
mod boxed_array;
mod broadcast_without_permission;
mod case_insensitive_compare;
mod catch_after_supertype;
mod catch_generic_exception;
mod catch_programming_error;
mod catch_throwable;
mod char_to_code;
mod class_naming;
mod cleartext_url;
mod cognitive_complexity;
mod collapsible_if;
mod command_from_strings;
mod commented_out_code;
mod compare_to_sign;
mod concurrent_map_check_then_act;
mod console_output;
mod constant_condition;
mod constant_equals;
mod constant_function;
mod constant_hash_code;
mod constant_iv;
mod constant_naming;
mod constant_salt;
mod cookie_not_secure;
mod cookie_script_readable;
mod cors_any_origin;
mod could_be_const;
mod csrf_disabled;
mod cyclomatic_complexity;
mod data_class_array;
mod date_format_locale;
mod debuggable_release_build;
mod decimal_equality;
mod dedicated_thread_context;
mod deprecated_case_conversion;
mod deprecated_coroutine_test;
mod deprecated_lifecycle_launch;
mod deprecated_without_replacement;
mod discarded_comparison;
mod discarded_unary;
mod division_by_zero;
mod draw_allocation;
mod dropped_deferred;
mod duplicate_collection_key;
mod duplicate_if_condition;
mod duplicate_when_body;
mod duplicate_when_condition;
mod duplicated_string;
mod dynamic_dependency_version;
mod else_after_jump;
mod elvis_empty;
mod elvis_null;
mod emit_from_other_context;
mod empty_block;
mod empty_catch;
mod empty_class_body;
mod empty_function_body;
mod empty_primary_constructor;
mod empty_range;
mod enum_entry_naming;
mod enum_values_call;
mod equals_hashcode;
mod equals_null_call;
mod equals_overload;
mod equals_unchecked_cast;
mod exception_class_naming;
mod exception_not_thrown;
mod exception_without_message;
mod executor_not_shut_down;
mod exit_process;
mod explicit_element_access;
mod explicit_gc;
mod explicit_it;
mod exposed_mutable_collection;
mod exposed_mutable_state;
mod external_storage;
mod file_length;
mod file_name_mismatch;
mod filter_then_size;
mod filter_then_terminal;
mod float_equality;
mod flow_without_lifecycle;
mod for_each_on_range;
mod format_arguments;
mod format_without_locale;
mod fragment_lifecycle_owner;
mod function_length;
mod function_naming;
mod generic_exception_thrown;
mod geolocation_granted;
mod global_scope_coroutine;
mod handler_without_looper;
mod hardcoded_credential;
mod hardcoded_dispatcher;
mod hardcoded_ip;
mod hardcoded_key;
mod has_next_calls_next;
mod identical_if_branches;
mod identical_operands;
mod identity_let;
mod identity_on_literal;
mod ignored_without_reason;
mod impossible_literal_cast;
mod increment_assigned_back;
mod inexact_bigdecimal;
mod inflate_without_parent;
mod inline_without_lambda;
mod insecure_repository;
mod insecure_temp_file;
mod intent_url_in_webview;
mod interrupt_status_lost;
mod javascript_interface;
mod jdbc_index_zero;
mod job_in_builder;
mod jump_in_finally;
mod kdoc_unknown_param;
mod keys_contains;
mod large_class;
mod lateinit_never_assigned;
mod lateinit_null_check;
mod legacy_date_api;
mod local_variable_naming;
mod lock_without_finally;
mod long_lambda;
mod long_line;
mod loop_exits_first_pass;
mod lost_exception_cause;
mod map_get_asserted;
mod map_then_filter_not_null;
mod map_then_flatten;
mod misleading_indentation;
mod modified_while_iterating;
mod mutable_collection_in_var;
mod mutable_data_class;
mod mutable_object_state;
mod mutable_pending_intent;
mod name_shadowing;
mod nan_comparison;
mod negated_is_empty;
mod negated_type_check;
mod negative_size_check;
mod nesting_depth;
mod not_null_assertion;
mod notify_data_set_changed;
mod npe_thrown;
mod null_check_in_require;
mod null_check_same_value;
mod null_dereference_across_calls;
mod null_or_empty_check;
mod object_deserialization;
mod object_for_fun_interface;
mod odd_remainder;
mod package_naming;
mod parameter_count;
mod parameter_naming;
mod permissive_hostname_verifier;
mod predictable_seed;
mod preferences_commit;
mod prefs_edit_not_applied;
mod print_stack_trace;
mod property_naming;
mod protected_in_final;
mod query_from_strings;
mod random_for_secret;
mod random_per_call;
mod range_past_last_index;
mod receiver_without_export_flag;
mod recursive_accessor;
mod redundant_not_null_assertion;
mod redundant_safe_call;
mod redundant_semicolon;
mod redundant_template_braces;
mod redundant_tostring_template;
mod redundant_unit_return;
mod regex;
mod regex_in_loop;
mod regex_patterns;
mod repeated_conversion;
mod request;
mod request_flows;
mod rethrow_only_catch;
mod return_count;
mod return_in_for_each;
mod reversed_compound_assignment;
mod rsa_without_oaep;
mod run_blocking_on_main;
mod run_catching_in_coroutine;
mod safe_call_then_assert;
mod safe_cast_asserted;
mod secret_in_log;
mod secret_in_preferences;
mod self_assignment;
mod self_bulk_operation;
mod self_recursive_member;
mod sequence_then_list;
mod sha1prng_random;
mod shadowed_it;
mod shared_date_format;
mod single_branch_when;
mod size_zero_check;
mod sleep_in_coroutine;
mod sleep_in_test;
mod small_rsa_key;
mod sort_for_extreme;
mod ssl_error_proceeds;
mod static_context;
mod string_concat_in_loop;
mod suspend_returns_flow;
mod suspend_scope_extension;
mod suspend_without_suspension;
mod swallowed_cancellation;
mod synchronized_on_literal;
mod synchronized_suspend;
mod thread_never_started;
mod thread_run_call;
mod throw_could_be_error;
mod throw_in_finally;
mod throw_in_object_contract;
mod throw_instead_of_require;
mod toast_not_shown;
mod todo_call;
mod todo_comment;
mod transaction_not_committed;
mod truncating_literal_division;
mod trust_all_certificates;
mod type_check_in_catch;
mod typed_array_not_recycled;
mod unclosed_stream_in_chain;
mod unconditional_self_call;
mod unconfined_dispatcher;
mod undocumented_public_api;
mod unnecessary_let;
mod unreachable_code;
mod unscoped_coroutine_scope;
mod unused_import;
mod unused_index;
mod unused_parameter;
mod unused_private_member;
mod unused_variable;
mod useless_arithmetic;
mod useless_override;
mod var_could_be_val;
mod volatile_compound_update;
mod wake_lock_timeout;
mod weak_cipher;
mod weak_hash;
mod weak_key_derivation;
mod weak_tls;
mod webview_debugging;
mod webview_file_access;
mod webview_javascript;
mod webview_mixed_content;
mod wildcard_import;
mod world_accessible_file;
mod xml_external_entities;
mod zip_entry_traversal;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules = Vec::new();
    rules.extend(coroutines());
    rules.extend(nulls_and_values());
    rules.extend(control_flow());
    rules.extend(exceptions_and_contracts());
    rules.extend(security());
    rules.extend(android());
    rules.extend(design());
    rules.extend(metrics());
    rules.extend(tests());
    rules
}

/// Coroutines, threads and shared state.
fn coroutines() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(global_scope_coroutine::GlobalScopeCoroutine::new()),
        Box::new(blocking_in_coroutine::BlockingInCoroutine::new()),
        Box::new(sleep_in_coroutine::SleepInCoroutine::new()),
        Box::new(suspend_returns_flow::SuspendReturnsFlow::new()),
        Box::new(suspend_scope_extension::SuspendScopeExtension::new()),
        Box::new(job_in_builder::JobInBuilder::new()),
        Box::new(swallowed_cancellation::SwallowedCancellation::new()),
        Box::new(emit_from_other_context::EmitFromOtherContext::new()),
        Box::new(unscoped_coroutine_scope::UnscopedCoroutineScope::new()),
        Box::new(dropped_deferred::DroppedDeferred::new()),
        Box::new(hardcoded_dispatcher::HardcodedDispatcher::new()),
        Box::new(deprecated_lifecycle_launch::DeprecatedLifecycleLaunch::new()),
        Box::new(volatile_compound_update::VolatileCompoundUpdate::new()),
        Box::new(thread_never_started::ThreadNeverStarted::new()),
        Box::new(thread_run_call::ThreadRunCall::new()),
        Box::new(synchronized_suspend::SynchronizedSuspend::new()),
        Box::new(async_await_at_once::AsyncAwaitAtOnce::new()),
        Box::new(run_catching_in_coroutine::RunCatchingInCoroutine::new()),
        Box::new(unconfined_dispatcher::UnconfinedDispatcher::new()),
        Box::new(dedicated_thread_context::DedicatedThreadContext::new()),
        Box::new(deprecated_coroutine_test::DeprecatedCoroutineTest::new()),
        Box::new(lock_without_finally::LockWithoutFinally::new()),
        Box::new(atomic_read_then_write::AtomicReadThenWrite::new()),
        Box::new(exposed_mutable_state::ExposedMutableState::new()),
        Box::new(suspend_without_suspension::SuspendWithoutSuspension::new()),
        Box::new(synchronized_on_literal::SynchronizedOnLiteral::new()),
        Box::new(interrupt_status_lost::InterruptStatusLost::new()),
        Box::new(executor_not_shut_down::ExecutorNotShutDown::new()),
        Box::new(concurrent_map_check_then_act::ConcurrentMapCheckThenAct::new()),
        Box::new(shared_date_format::SharedDateFormat::new()),
        Box::new(null_dereference_across_calls::NullDereferenceAcrossCalls::new()),
        Box::new(run_blocking_on_main::RunBlockingOnMain::new()),
        Box::new(flow_without_lifecycle::FlowWithoutLifecycle::new()),
    ]
}

/// Null safety, comparisons, operands and values.
fn nulls_and_values() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(not_null_assertion::NotNullAssertion::new()),
        Box::new(redundant_not_null_assertion::RedundantNotNullAssertion::new()),
        Box::new(safe_call_then_assert::SafeCallThenAssert::new()),
        Box::new(redundant_safe_call::RedundantSafeCall::new()),
        Box::new(elvis_null::ElvisNull::new()),
        Box::new(null_check_same_value::NullCheckSameValue::new()),
        Box::new(equals_null_call::EqualsNullCall::new()),
        Box::new(nan_comparison::NanComparison::new()),
        Box::new(float_equality::FloatEquality::new()),
        Box::new(identity_on_literal::IdentityOnLiteral::new()),
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(abs_of_random::AbsOfRandom::new()),
        Box::new(odd_remainder::OddRemainder::new()),
        Box::new(inexact_bigdecimal::InexactBigDecimal::new()),
        Box::new(format_arguments::FormatArguments::new()),
        Box::new(compare_to_sign::CompareToSign::new()),
        Box::new(division_by_zero::DivisionByZero::new()),
        Box::new(discarded_comparison::DiscardedComparison::new()),
        Box::new(discarded_unary::DiscardedUnary::new()),
        Box::new(negated_type_check::NegatedTypeCheck::new()),
        Box::new(impossible_literal_cast::ImpossibleLiteralCast::new()),
        Box::new(char_to_code::CharToCode::new()),
        Box::new(sort_for_extreme::SortForExtreme::new()),
        Box::new(keys_contains::KeysContains::new()),
        Box::new(map_then_flatten::MapThenFlatten::new()),
        Box::new(repeated_conversion::RepeatedConversion::new()),
        Box::new(elvis_empty::ElvisEmpty::new()),
        Box::new(null_or_empty_check::NullOrEmptyCheck::new()),
        Box::new(case_insensitive_compare::CaseInsensitiveCompare::new()),
        Box::new(decimal_equality::DecimalEquality::new()),
        Box::new(useless_arithmetic::UselessArithmetic::new()),
        Box::new(truncating_literal_division::TruncatingLiteralDivision::new()),
        Box::new(random_per_call::RandomPerCall::new()),
        Box::new(increment_assigned_back::IncrementAssignedBack::new()),
        Box::new(filter_then_size::FilterThenSize::new()),
        Box::new(negated_is_empty::NegatedIsEmpty::new()),
        Box::new(safe_cast_asserted::SafeCastAsserted::new()),
        Box::new(map_get_asserted::MapGetAsserted::new()),
        Box::new(duplicate_collection_key::DuplicateCollectionKey::new()),
        Box::new(negative_size_check::NegativeSizeCheck::new()),
        Box::new(self_bulk_operation::SelfBulkOperation::new()),
        Box::new(jdbc_index_zero::JdbcIndexZero::new()),
        Box::new(lateinit_never_assigned::LateinitNeverAssigned::new()),
        Box::new(lateinit_null_check::LateinitNullCheck::new()),
        Box::new(reversed_compound_assignment::ReversedCompoundAssignment::new()),
    ]
}

/// Conditions, loops, branches and code that cannot run.
fn control_flow() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(duplicate_if_condition::DuplicateIfCondition::new()),
        Box::new(duplicate_when_condition::DuplicateWhenCondition::new()),
        Box::new(identical_if_branches::IdenticalIfBranches::new()),
        Box::new(constant_condition::ConstantCondition::new()),
        Box::new(empty_range::EmptyRange::new()),
        Box::new(range_past_last_index::RangePastLastIndex::new()),
        Box::new(unreachable_code::UnreachableCode::new()),
        Box::new(jump_in_finally::JumpInFinally::new()),
        Box::new(throw_in_finally::ThrowInFinally::new()),
        Box::new(single_branch_when::SingleBranchWhen::new()),
        Box::new(collapsible_if::CollapsibleIf::new()),
        Box::new(boolean_literal_branches::BooleanLiteralBranches::new()),
        Box::new(modified_while_iterating::ModifiedWhileIterating::new()),
        Box::new(return_in_for_each::ReturnInForEach::new()),
        Box::new(loop_exits_first_pass::LoopExitsFirstPass::new()),
        Box::new(duplicate_when_body::DuplicateWhenBody::new()),
        Box::new(else_after_jump::ElseAfterJump::new()),
        Box::new(misleading_indentation::MisleadingIndentation::new()),
        Box::new(unconditional_self_call::UnconditionalSelfCall::new()),
        Box::new(regex_patterns::InvalidRegex::new()),
        Box::new(regex_patterns::RegexDuplicateAlternative::new()),
        Box::new(regex_patterns::RegexEmptyRepeat::new()),
        Box::new(regex_patterns::RegexUnmatchedBackreference::new()),
        Box::new(regex_patterns::RegexImpossibleLookahead::new()),
        Box::new(regex_patterns::RegexUnmatchableAnchor::new()),
        Box::new(regex_patterns::RegexAnchorBindsOneAlternative::new()),
        Box::new(regex_patterns::RegexPossessiveStarves::new()),
    ]
}

/// Exceptions, and the contracts of `equals`, `hashCode` and `toString`.
fn exceptions_and_contracts() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(empty_catch::EmptyCatch::new()),
        Box::new(catch_throwable::CatchThrowable::new()),
        Box::new(catch_generic_exception::CatchGenericException::new()),
        Box::new(catch_programming_error::CatchProgrammingError::new()),
        Box::new(generic_exception_thrown::GenericExceptionThrown::new()),
        Box::new(rethrow_only_catch::RethrowOnlyCatch::new()),
        Box::new(lost_exception_cause::LostExceptionCause::new()),
        Box::new(print_stack_trace::PrintStackTrace::new()),
        Box::new(exception_not_thrown::ExceptionNotThrown::new()),
        Box::new(todo_call::TodoCall::new()),
        Box::new(exit_process::ExitProcess::new()),
        Box::new(explicit_gc::ExplicitGc::new()),
        Box::new(equals_hashcode::EqualsHashcode::new()),
        Box::new(equals_overload::EqualsOverload::new()),
        Box::new(self_recursive_member::SelfRecursiveMember::new()),
        Box::new(recursive_accessor::RecursiveAccessor::new()),
        Box::new(has_next_calls_next::HasNextCallsNext::new()),
        Box::new(data_class_array::DataClassArray::new()),
        Box::new(array_to_string::ArrayToString::new()),
        Box::new(array_equality::ArrayEquality::new()),
        Box::new(throw_in_object_contract::ThrowInObjectContract::new()),
        Box::new(npe_thrown::NpeThrown::new()),
        Box::new(null_check_in_require::NullCheckInRequire::new()),
        Box::new(exception_without_message::ExceptionWithoutMessage::new()),
        Box::new(type_check_in_catch::TypeCheckInCatch::new()),
        Box::new(throw_could_be_error::ThrowCouldBeError::new()),
        Box::new(assert_in_production::AssertInProduction::new()),
        Box::new(catch_after_supertype::CatchAfterSupertype::new()),
        Box::new(constant_hash_code::ConstantHashCode::new()),
        Box::new(constant_equals::ConstantEquals::new()),
        Box::new(equals_unchecked_cast::EqualsUncheckedCast::new()),
    ]
}

/// Security patterns: cryptography, certificates, injection and permissions.
fn security() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(weak_hash::WeakHash::new()),
        Box::new(weak_cipher::WeakCipher::new()),
        Box::new(constant_iv::ConstantIv::new()),
        Box::new(hardcoded_key::HardcodedKey::new()),
        Box::new(trust_all_certificates::TrustAllCertificates::new()),
        Box::new(permissive_hostname_verifier::PermissiveHostnameVerifier::new()),
        Box::new(weak_tls::WeakTls::new()),
        Box::new(command_from_strings::CommandFromStrings::new()),
        Box::new(query_from_strings::QueryFromStrings::new()),
        Box::new(hardcoded_credential::HardcodedCredential::new()),
        Box::new(predictable_seed::PredictableSeed::new()),
        Box::new(small_rsa_key::SmallRsaKey::new()),
        Box::new(world_accessible_file::WorldAccessibleFile::new()),
        Box::new(webview_javascript::WebviewJavascript::new()),
        Box::new(webview_file_access::WebviewFileAccess::new()),
        Box::new(webview_debugging::WebviewDebugging::new()),
        Box::new(debuggable_release_build::DebuggableReleaseBuild::new()),
        Box::new(intent_url_in_webview::IntentUrlInWebview::new()),
        Box::new(javascript_interface::JavascriptInterface::new()),
        Box::new(mutable_pending_intent::MutablePendingIntent::new()),
        Box::new(object_deserialization::ObjectDeserialization::new()),
        Box::new(cleartext_url::CleartextUrl::new()),
        Box::new(xml_external_entities::XmlExternalEntities::new()),
        Box::new(external_storage::ExternalStorage::new()),
        Box::new(cookie_not_secure::CookieNotSecure::new()),
        Box::new(cookie_script_readable::CookieScriptReadable::new()),
        Box::new(cors_any_origin::CorsAnyOrigin::new()),
        Box::new(weak_key_derivation::WeakKeyDerivation::new()),
        Box::new(constant_salt::ConstantSalt::new()),
        Box::new(zip_entry_traversal::ZipEntryTraversal::new()),
        Box::new(secret_in_log::SecretInLog::new()),
        Box::new(webview_mixed_content::WebviewMixedContent::new()),
        Box::new(ssl_error_proceeds::SslErrorProceeds::new()),
        Box::new(geolocation_granted::GeolocationGranted::new()),
        Box::new(insecure_temp_file::InsecureTempFile::new()),
        Box::new(sha1prng_random::Sha1prngRandom::new()),
        Box::new(rsa_without_oaep::RsaWithoutOaep::new()),
        Box::new(random_for_secret::RandomForSecret::new()),
        Box::new(hardcoded_ip::HardcodedIp::new()),
        Box::new(biometric_without_crypto::BiometricWithoutCrypto::new()),
        Box::new(broadcast_without_permission::BroadcastWithoutPermission::new()),
        Box::new(csrf_disabled::CsrfDisabled::new()),
        Box::new(insecure_repository::InsecureRepository::new()),
        Box::new(regex_patterns::RegexExponentialBacktracking::new()),
        Box::new(request_flows::RequestPathInFileAccess::new()),
        Box::new(request_flows::OpenRedirect::new()),
        Box::new(request_flows::RequestUrlFetched::new()),
        Box::new(secret_in_preferences::SecretInPreferences::new()),
    ]
}

/// Android APIs used in ways the platform documents as wrong.
fn android() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(toast_not_shown::ToastNotShown::new()),
        Box::new(prefs_edit_not_applied::PrefsEditNotApplied::new()),
        Box::new(transaction_not_committed::TransactionNotCommitted::new()),
        Box::new(static_context::StaticContext::new()),
        Box::new(handler_without_looper::HandlerWithoutLooper::new()),
        Box::new(async_task::AsyncTaskUse::new()),
        Box::new(date_format_locale::DateFormatLocale::new()),
        Box::new(notify_data_set_changed::NotifyDataSetChanged::new()),
        Box::new(wake_lock_timeout::WakeLockTimeout::new()),
        Box::new(fragment_lifecycle_owner::FragmentLifecycleOwner::new()),
        Box::new(receiver_without_export_flag::ReceiverWithoutExportFlag::new()),
        Box::new(draw_allocation::DrawAllocation::new()),
        Box::new(typed_array_not_recycled::TypedArrayNotRecycled::new()),
        Box::new(inflate_without_parent::InflateWithoutParent::new()),
        Box::new(preferences_commit::PreferencesCommit::new()),
    ]
}

/// Unused code, declarations and idioms.
fn design() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(unused_variable::UnusedVariable::new()),
        Box::new(unused_private_member::UnusedPrivateMember::new()),
        Box::new(unused_import::UnusedImport::new()),
        Box::new(var_could_be_val::VarCouldBeVal::new()),
        Box::new(unused_parameter::UnusedParameter::new()),
        Box::new(redundant_unit_return::RedundantUnitReturn::new()),
        Box::new(empty_primary_constructor::EmptyPrimaryConstructor::new()),
        Box::new(redundant_semicolon::RedundantSemicolon::new()),
        Box::new(deprecated_case_conversion::DeprecatedCaseConversion::new()),
        Box::new(redundant_tostring_template::RedundantTostringTemplate::new()),
        Box::new(redundant_template_braces::RedundantTemplateBraces::new()),
        Box::new(explicit_it::ExplicitIt::new()),
        Box::new(size_zero_check::SizeZeroCheck::new()),
        Box::new(filter_then_terminal::FilterThenTerminal::new()),
        Box::new(map_then_filter_not_null::MapThenFilterNotNull::new()),
        Box::new(boxed_array::BoxedArray::new()),
        Box::new(inline_without_lambda::InlineWithoutLambda::new()),
        Box::new(protected_in_final::ProtectedInFinal::new()),
        Box::new(mutable_data_class::MutableDataClass::new()),
        Box::new(mutable_object_state::MutableObjectState::new()),
        Box::new(class_naming::ClassNaming::new()),
        Box::new(function_naming::FunctionNaming::new()),
        Box::new(constant_naming::ConstantNaming::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(empty_block::EmptyBlock::new()),
        Box::new(duplicated_string::DuplicatedString::new()),
        Box::new(throw_instead_of_require::ThrowInsteadOfRequire::new()),
        Box::new(unnecessary_let::UnnecessaryLet::new()),
        Box::new(exception_class_naming::ExceptionClassNaming::new()),
        Box::new(parameter_naming::ParameterNaming::new()),
        Box::new(local_variable_naming::LocalVariableNaming::new()),
        Box::new(property_naming::PropertyNaming::new()),
        Box::new(enum_entry_naming::EnumEntryNaming::new()),
        Box::new(package_naming::PackageNaming::new()),
        Box::new(file_name_mismatch::FileNameMismatch::new()),
        Box::new(wildcard_import::WildcardImport::new()),
        Box::new(abstract_without_abstract::AbstractWithoutAbstract::new()),
        Box::new(empty_class_body::EmptyClassBody::new()),
        Box::new(useless_override::UselessOverride::new()),
        Box::new(constant_function::ConstantFunction::new()),
        Box::new(could_be_const::CouldBeConst::new()),
        Box::new(explicit_element_access::ExplicitElementAccess::new()),
        Box::new(array_in_annotation::ArrayInAnnotation::new()),
        Box::new(undocumented_public_api::UndocumentedPublicApi::new()),
        Box::new(kdoc_unknown_param::KdocUnknownParam::new()),
        Box::new(deprecated_without_replacement::DeprecatedWithoutReplacement::new()),
        Box::new(string_concat_in_loop::StringConcatInLoop::new()),
        Box::new(regex_in_loop::RegexInLoop::new()),
        Box::new(console_output::ConsoleOutput::new()),
        Box::new(commented_out_code::CommentedOutCode::new()),
        Box::new(identity_let::IdentityLet::new()),
        Box::new(shadowed_it::ShadowedIt::new()),
        Box::new(name_shadowing::NameShadowing::new()),
        Box::new(empty_function_body::EmptyFunctionBody::new()),
        Box::new(exposed_mutable_collection::ExposedMutableCollection::new()),
        Box::new(mutable_collection_in_var::MutableCollectionInVar::new()),
        Box::new(object_for_fun_interface::ObjectForFunInterface::new()),
        Box::new(for_each_on_range::ForEachOnRange::new()),
        Box::new(sequence_then_list::SequenceThenList::new()),
        Box::new(unused_index::UnusedIndex::new()),
        Box::new(legacy_date_api::LegacyDateApi::new()),
        Box::new(enum_values_call::EnumValuesCall::new()),
        Box::new(format_without_locale::FormatWithoutLocale::new()),
        Box::new(dynamic_dependency_version::DynamicDependencyVersion::new()),
        Box::new(unclosed_stream_in_chain::UnclosedStreamInChain::new()),
    ]
}

/// Size and complexity, with configurable limits.
fn metrics() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(function_length::FunctionLength::new()),
        Box::new(parameter_count::ParameterCount::new()),
        Box::new(nesting_depth::NestingDepth::new()),
        Box::new(cyclomatic_complexity::CyclomaticComplexity::new()),
        Box::new(boolean_complexity::BooleanComplexity::new()),
        Box::new(file_length::FileLength::new()),
        Box::new(return_count::ReturnCount::new()),
        Box::new(large_class::LargeClass::new()),
        Box::new(cognitive_complexity::CognitiveComplexity::new()),
        Box::new(long_lambda::LongLambda::new()),
        Box::new(long_line::LongLine::new()),
    ]
}

/// Assertions and the shape of tests.
fn tests() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(assert_arguments_swapped::AssertArgumentsSwapped::new()),
        Box::new(assert_boolean_literal::AssertBooleanLiteral::new()),
        Box::new(assert_same_arguments::AssertSameArguments::new()),
        Box::new(assert_true_equality::AssertTrueEquality::new()),
        Box::new(ignored_without_reason::IgnoredWithoutReason::new()),
        Box::new(sleep_in_test::SleepInTest::new()),
    ]
}

/// Metadata of a rule in the `tx0/kotlin` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo::new("kotlin", name, tier, level, tags, summary)
}

/// Metadata of a rule with integer parameters, given as name, default and description.
#[allow(dead_code)]
fn info_with(name: &str, tier: Tier, tags: &[&str], summary: &str, params: &[(&str, i64, &str)]) -> RuleInfo {
    info(name, tier, Level::Warning, tags, summary).with_params(
        params.iter().map(|&(name, default, description)| {
            (name, tx0_config::ParamValue::Integer(default), description)
        }),
    )
}
