//! The rules of the Go pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod across_calls;
mod address_compared_with_nil;
mod address_dereferenced;
mod always_true_inequality;
mod append_after_make_length;
mod append_nothing;
mod archive_entry_path;
mod atomic_result_assigned;
mod benchmark_ignores_n;
mod benchmark_n_assigned;
mod bidi_control_character;
mod blank_range_variable;
mod bool_literal_comparison;
mod bool_return_if;
mod break_in_select_loop;
mod buffer_conversion;
mod builtin_print;
mod busy_wait;
mod bytes_compare_for_equality;
mod cancel_not_called_on_path;
mod channel_closed_twice;
mod client_without_timeout;
mod command_from_path;
mod command_name_with_arguments;
mod comment_without_space;
mod compare_for_equality;
mod compare_new_error;
mod complex_condition;
mod cond_wait_outside_loop;
mod condition_covered_by_earlier;
mod constant_cipher_key;
mod constant_condition;
mod constant_iv;
mod constant_salt;
mod context_field;
mod context_key_basic_type;
mod context_not_first;
mod context_todo_left;
mod cookie_without_protection;
mod copied_lock;
mod copy_into_empty_slice;
mod cors_any_origin;
mod cyclomatic_complexity;
mod dead_store;
mod decimal_file_mode;
mod deep_nesting;
mod default_case_in_middle;
mod default_http_client;
mod defer_before_error_check;
mod defer_evaluates_now;
mod defer_in_loop;
mod deprecated_standard_api;
mod discarded_query_edit;
mod discarded_result;
mod dot_import;
mod double_lock;
mod double_negation;
mod duplicate_case;
mod duplicate_condition;
mod duplicate_import;
mod duration_name_with_unit;
mod duration_times_duration;
mod duration_without_unit;
mod echo_debug_mode;
mod else_after_return;
mod else_if_without_else;
mod empty_branch;
mod empty_comment;
mod empty_critical_section;
mod empty_error_check;
mod empty_function;
mod empty_interface_spelled_out;
mod error_message_style;
mod error_not_last_result;
mod error_not_wrapped;
mod error_text_comparison;
mod error_type_asserted;
mod error_variable_name;
mod error_with_success_status;
mod errorf_multiple_wrap;
mod errorf_without_arguments;
mod errors_as_target;
mod errors_is_nil;
mod errors_is_swapped;
mod errors_new_sprintf;
mod escaped_regexp_literal;
mod exit_outside_main;
mod exit_skips_defer;
mod explicit_zero_value;
mod exported_embedded_mutex;
mod exported_returns_unexported;
mod fatal_in_goroutine;
mod file_not_closed;
mod file_server_root;
mod finalizer_keeps_object;
mod find_all_count_zero;
mod fixed_temp_path;
mod for_true;
mod foreign_time_layout;
mod format_arguments;
mod fresh_context_with_parameter;
mod function_compared_with_nil;
mod getter_named_get;
mod gin_abort_without_return;
mod gob_decodes_request;
mod goroutine_dump_in_response;
mod goroutine_range_never_closed;
mod goroutine_stuck_sending;
mod goto_statement;
mod guarded_delete;
mod hardcoded_credential;
mod hardcoded_ip_address;
mod hardcoded_jwt_key;
mod hardcoded_session_key;
mod header_set_after_write;
mod host_port_sprintf;
mod http_error_without_return;
mod http_status_literal;
mod identical_arguments;
mod identical_branches;
mod identical_functions;
mod identical_operands;
mod if_init_only_in_condition;
mod ignored_error;
mod impossible_conjunction;
mod impossible_sign_check;
mod increment_by_one;
mod index_at_length;
mod index_for_contains;
mod index_into_empty_slice;
mod ineffective_recover;
mod initialism_case;
mod insecure_cipher_suite;
mod integer_division_to_zero;
mod invalid_regexp;
mod invalid_status_code;
mod invalid_strconv_size;
mod invisible_character_in_string;
mod jwt_unverified;
mod large_interface;
mod large_struct;
mod legacy_octal_literal;
mod less_with_or_equal;
mod listen_address_without_port;
mod listen_all_interfaces;
mod listen_error_ignored;
mod lock_held_on_return;
mod long_case_clause;
mod long_file;
mod long_function;
mod long_line;
mod loop_condition_unchanged;
mod loop_runs_once;
mod loop_variable_address;
mod loop_variable_captured;
mod lost_cancel;
mod lowercase_comparison;
mod malformed_test_name;
mod manual_copy_loop;
mod manual_map_clear;
mod many_results;
mod mergeable_cases;
mod misdeclared_standard_method;
mod mismatched_unlock;
mod misplaced_build_constraint;
mod missing_license_header;
mod modulo_one;
mod naked_return;
mod nan_comparison;
mod narrowing_parsed_int;
mod negated_equality;
mod negative_zero_literal;
mod nested_anonymous_struct;
mod nested_switch;
mod nesting_weighted_complexity;
mod nil_check_after_use;
mod nil_check_before_len;
mod nil_context;
mod nil_context_key;
mod nil_dereference;
mod nil_error_wrapped;
mod nil_map_write;
mod non_canonical_header_key;
mod old_tls_version;
mod omitempty_on_struct;
mod overwritten_parameter;
mod parallel_test_sets_env;
mod parenthesized_condition;
mod password_fast_hash;
mod placeholder_count_mismatch;
mod predictable_secret;
mod print_of_sprintf;
mod profiling_endpoint_import;
mod query_rows_dropped;
mod random_range_one;
mod range_over_rune_conversion;
mod range_value_field_write;
mod raw_block_encryption;
mod receiver_name_mismatch;
mod receiver_named_self;
mod recursive_string_method;
mod redirect_status_not_3xx;
mod redundant_break;
mod redundant_import_alias;
mod redundant_make_capacity;
mod redundant_return;
mod reflect_value_equality;
mod regexp_compiled_per_call;
mod regexp_in_loop;
mod removes_system_directory;
mod repeated_string_literal;
mod replace_all_spelled_out;
mod replace_count_zero;
mod replacer_odd_arguments;
mod request_chosen_member;
mod request_context_ignored;
mod request_value_in_environment;
mod request_value_in_html;
mod request_value_in_sql;
mod request_value_in_xpath;
mod request_value_parsed_as_template;
mod request_without_context;
mod resource_open_on_return;
mod response_body_not_closed;
mod result_used_with_error_dropped;
mod return_nil_error;
mod rows_error_unchecked;
mod rows_not_closed;
mod rsa_pkcs1v15_encryption;
mod run_or_flush_error_dropped;
mod scattered_imports;
mod secret_in_literal;
mod seek_arguments_swapped;
mod select_run_with_exec;
mod self_assignment;
mod semicolon_joined_statements;
mod sentinel_error_equality;
mod server_without_timeouts;
mod shadowed_assertion_else;
mod shadowed_builtin;
mod shell_command_built;
mod single_case_select;
mod single_method_interface_name;
mod sleep_without_unit;
mod slice_to_length;
mod slog_unpaired_argument;
mod small_rsa_key;
mod sort_via_wrapper_type;
mod spaced_directive;
mod split_count_zero;
mod sprintf_without_arguments;
mod sql_built_from_strings;
mod ssh_host_key_ignored;
mod stat_then_create;
mod status_written_twice;
mod stray_semicolon;
mod string_concat_in_loop;
mod string_of_int;
mod strings_index_gt_zero;
mod struct_tag;
mod stuttering_name;
mod swapped_assign_operator;
mod swapped_prefix_arguments;
mod switch_without_default;
mod tag_on_unexported_field;
mod taint_flows;
mod testmain_skips_run;
mod tick_leak;
mod time_sub_now;
mod timer_per_iteration;
mod timing_unsafe_mac_compare;
mod tls_renegotiation;
mod tls_verification_disabled;
mod todo_comment;
mod too_many_cases;
mod too_many_parameters;
mod too_many_returns;
mod transaction_not_rolled_back;
mod trim_cutset_repeats;
mod unauthenticated_cipher_mode;
mod unbounded_decompression;
mod unbounded_request_body;
mod unbuffered_signal_channel;
mod uncatchable_signal;
mod unchecked_close_write;
mod unconditional_recursion;
mod underscore_name;
mod undocumented_blank_import;
mod undocumented_exported;
mod unencrypted_request;
mod unescaped_template_content;
mod ungrouped_parameters;
mod unguarded_field;
mod unknown_goos_value;
mod unmarshal_non_pointer;
mod unreachable_code;
mod unread_error;
mod untyped_constant_in_group;
mod unused_receiver;
mod unused_type_parameter;
mod use_after_close;
mod value_receiver_field_write;
mod verb_in_errors_new;
mod waitgroup_add_in_goroutine;
mod weak_cipher;
mod weak_elliptic_curve;
mod weak_hash;
mod weak_password_hashing;
mod world_writable_file;
mod writer_not_flushed;
mod wrong_loop_direction;
mod wrong_loop_variable;
mod yoda_condition;
mod zero_time_comparison;

/// Every rule of the pack.
#[allow(clippy::too_many_lines, reason = "a list of every rule, which reads best in one piece")]
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules: Vec<Box<dyn Rule>> = vec![
        Box::new(condition_covered_by_earlier::ConditionCoveredByEarlier::new()),
        Box::new(context_todo_left::ContextTodoLeft::new()),
        Box::new(copy_into_empty_slice::CopyIntoEmptySlice::new()),
        Box::new(duration_without_unit::DurationWithoutUnit::new()),
        Box::new(echo_debug_mode::EchoDebugMode::new()),
        Box::new(gin_abort_without_return::GinAbortWithoutReturn::new()),
        Box::new(hardcoded_jwt_key::HardcodedJwtKey::new()),
        Box::new(hardcoded_session_key::HardcodedSessionKey::new()),
        Box::new(index_into_empty_slice::IndexIntoEmptySlice::new()),
        Box::new(range_value_field_write::RangeValueFieldWrite::new()),
        Box::new(result_used_with_error_dropped::ResultUsedWithErrorDropped::new()),
        Box::new(run_or_flush_error_dropped::RunOrFlushErrorDropped::new()),
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(unreachable_code::UnreachableCode::new()),
        Box::new(duplicate_condition::DuplicateCondition::new()),
        Box::new(duplicate_case::DuplicateCase::new()),
        Box::new(identical_branches::IdenticalBranches::new()),
        Box::new(mergeable_cases::MergeableCases::new()),
        Box::new(wrong_loop_direction::WrongLoopDirection::new()),
        Box::new(wrong_loop_variable::WrongLoopVariable::new()),
        Box::new(swapped_assign_operator::SwappedAssignOperator::new()),
        Box::new(compare_new_error::CompareNewError::new()),
        Box::new(replace_count_zero::ReplaceCountZero::new()),
        Box::new(sleep_without_unit::SleepWithoutUnit::new()),
        Box::new(fatal_in_goroutine::FatalInGoroutine::new()),
        Box::new(empty_error_check::EmptyErrorCheck::new()),
        Box::new(bool_literal_comparison::BoolLiteralComparison::new()),
        Box::new(redundant_break::RedundantBreak::new()),
        Box::new(format_arguments::FormatArguments::new()),
        Box::new(waitgroup_add_in_goroutine::WaitGroupAddInGoroutine::new()),
        Box::new(lost_cancel::LostCancel::new()),
        Box::new(defer_in_loop::DeferInLoop::new()),
        Box::new(defer_before_error_check::DeferBeforeErrorCheck::new()),
        Box::new(copied_lock::CopiedLock::new()),
        Box::new(struct_tag::StructTag::new()),
        Box::new(errors_new_sprintf::ErrorsNewSprintf::new()),
        Box::new(time_sub_now::TimeSubNow::new()),
        Box::new(regexp_in_loop::RegexpInLoop::new()),
        Box::new(strings_index_gt_zero::StringsIndexGtZero::new()),
        Box::new(unchecked_close_write::UncheckedCloseWrite::new()),
        Box::new(nil_dereference::NilDereference::new()),
        Box::new(discarded_result::DiscardedResult::new()),
        Box::new(error_message_style::ErrorMessageStyle::new()),
        Box::new(error_not_wrapped::ErrorNotWrapped::new()),
        Box::new(errors_as_target::ErrorsAsTarget::new()),
        Box::new(foreign_time_layout::ForeignTimeLayout::new()),
        Box::new(ignored_error::IgnoredError::new()),
        Box::new(ineffective_recover::IneffectiveRecover::new()),
        Box::new(mismatched_unlock::MismatchedUnlock::new()),
        Box::new(return_nil_error::ReturnNilError::new()),
        Box::new(sentinel_error_equality::SentinelErrorEquality::new()),
        Box::new(split_count_zero::SplitCountZero::new()),
        Box::new(trim_cutset_repeats::TrimCutsetRepeats::new()),
        Box::new(append_nothing::AppendNothing::new()),
        Box::new(atomic_result_assigned::AtomicResultAssigned::new()),
        Box::new(context_key_basic_type::ContextKeyBasicType::new()),
        Box::new(empty_critical_section::EmptyCriticalSection::new()),
        Box::new(function_compared_with_nil::FunctionComparedWithNil::new()),
        Box::new(identical_arguments::IdenticalArguments::new()),
        Box::new(impossible_sign_check::ImpossibleSignCheck::new()),
        Box::new(nil_context::NilContext::new()),
        Box::new(reflect_value_equality::ReflectValueEquality::new()),
        Box::new(unbuffered_signal_channel::UnbufferedSignalChannel::new()),
        Box::new(use_after_close::UseAfterClose::new()),
        Box::new(busy_wait::BusyWait::new()),
        Box::new(context_field::ContextField::new()),
        Box::new(context_not_first::ContextNotFirst::new()),
        Box::new(exit_skips_defer::ExitSkipsDefer::new()),
        Box::new(file_not_closed::FileNotClosed::new()),
        Box::new(fresh_context_with_parameter::FreshContextWithParameter::new()),
        Box::new(goroutine_stuck_sending::GoroutineStuckSending::new()),
        Box::new(goroutine_range_never_closed::GoroutineRangeNeverClosed::new()),
        Box::new(http_error_without_return::HttpErrorWithoutReturn::new()),
        Box::new(response_body_not_closed::ResponseBodyNotClosed::new()),
        Box::new(rows_error_unchecked::RowsErrorUnchecked::new()),
        Box::new(rows_not_closed::RowsNotClosed::new()),
        Box::new(transaction_not_rolled_back::TransactionNotRolledBack::new()),
        Box::new(writer_not_flushed::WriterNotFlushed::new()),
        Box::new(old_tls_version::OldTlsVersion::new()),
        Box::new(small_rsa_key::SmallRsaKey::new()),
        Box::new(tls_verification_disabled::TlsVerificationDisabled::new()),
        Box::new(weak_cipher::WeakCipher::new()),
        Box::new(weak_hash::WeakHash::new()),
        Box::new(archive_entry_path::ArchiveEntryPath::new()),
        Box::new(cookie_without_protection::CookieWithoutProtection::new()),
        Box::new(fixed_temp_path::FixedTempPath::new()),
        Box::new(hardcoded_credential::HardcodedCredential::new()),
        Box::new(predictable_secret::PredictableSecret::new()),
        Box::new(profiling_endpoint_import::ProfilingEndpointImport::new()),
        Box::new(server_without_timeouts::ServerWithoutTimeouts::new()),
        Box::new(shell_command_built::ShellCommandBuilt::new()),
        Box::new(sql_built_from_strings::SqlBuiltFromStrings::new()),
        Box::new(unbounded_decompression::UnboundedDecompression::new()),
        Box::new(unescaped_template_content::UnescapedTemplateContent::new()),
        Box::new(world_writable_file::WorldWritableFile::new()),
        Box::new(append_after_make_length::AppendAfterMakeLength::new()),
        Box::new(blank_range_variable::BlankRangeVariable::new()),
        Box::new(compare_for_equality::CompareForEquality::new()),
        Box::new(complex_condition::ComplexCondition::new()),
        Box::new(constant_condition::ConstantCondition::new()),
        Box::new(deep_nesting::DeepNesting::new()),
        Box::new(duplicate_import::DuplicateImport::new()),
        Box::new(else_after_return::ElseAfterReturn::new()),
        Box::new(empty_branch::EmptyBranch::new()),
        Box::new(empty_function::EmptyFunction::new()),
        Box::new(errorf_without_arguments::ErrorfWithoutArguments::new()),
        Box::new(cyclomatic_complexity::CyclomaticComplexity::new()),
        Box::new(identical_functions::IdenticalFunctions::new()),
        Box::new(index_for_contains::IndexForContains::new()),
        Box::new(too_many_cases::TooManyCases::new()),
        Box::new(legacy_octal_literal::LegacyOctalLiteral::new()),
        Box::new(long_file::LongFile::new()),
        Box::new(long_function::LongFunction::new()),
        Box::new(long_line::LongLine::new()),
        Box::new(too_many_parameters::TooManyParameters::new()),
        Box::new(loop_runs_once::LoopRunsOnce::new()),
        Box::new(negated_equality::NegatedEquality::new()),
        Box::new(nil_check_after_use::NilCheckAfterUse::new()),
        Box::new(parenthesized_condition::ParenthesizedCondition::new()),
        Box::new(receiver_name_mismatch::ReceiverNameMismatch::new()),
        Box::new(recursive_string_method::RecursiveStringMethod::new()),
        Box::new(redundant_return::RedundantReturn::new()),
        Box::new(repeated_string_literal::RepeatedStringLiteral::new()),
        Box::new(shadowed_builtin::ShadowedBuiltin::new()),
        Box::new(single_case_select::SingleCaseSelect::new()),
        Box::new(stray_semicolon::StraySemicolon::new()),
        Box::new(nested_switch::NestedSwitch::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(too_many_returns::TooManyReturns::new()),
        Box::new(unconditional_recursion::UnconditionalRecursion::new()),
        Box::new(underscore_name::UnderscoreName::new()),
        Box::new(ungrouped_parameters::UngroupedParameters::new()),
        Box::new(unread_error::UnreadError::new()),
        Box::new(loop_condition_unchanged::LoopConditionUnchanged::new()),
        Box::new(discarded_query_edit::DiscardedQueryEdit::new()),
        Box::new(benchmark_n_assigned::BenchmarkNAssigned::new()),
        Box::new(double_lock::DoubleLock::new()),
        Box::new(unguarded_field::UnguardedField::new()),
        Box::new(error_text_comparison::ErrorTextComparison::new()),
        Box::new(shadowed_assertion_else::ShadowedAssertionElse::new()),
        Box::new(spaced_directive::SpacedDirective::new()),
        Box::new(misplaced_build_constraint::MisplacedBuildConstraint::new()),
        Box::new(invalid_regexp::InvalidRegexp::new()),
        Box::new(slog_unpaired_argument::SlogUnpairedArgument::new()),
        Box::new(defer_evaluates_now::DeferEvaluatesNow::new()),
        Box::new(misdeclared_standard_method::MisdeclaredStandardMethod::new()),
        Box::new(malformed_test_name::MalformedTestName::new()),
        Box::new(unmarshal_non_pointer::UnmarshalNonPointer::new()),
        Box::new(string_of_int::StringOfInt::new()),
        Box::new(impossible_conjunction::ImpossibleConjunction::new()),
        Box::new(always_true_inequality::AlwaysTrueInequality::new()),
        Box::new(index_at_length::IndexAtLength::new()),
        Box::new(modulo_one::ModuloOne::new()),
        Box::new(negative_zero_literal::NegativeZeroLiteral::new()),
        Box::new(address_compared_with_nil::AddressComparedWithNil::new()),
        Box::new(double_negation::DoubleNegation::new()),
        Box::new(nan_comparison::NanComparison::new()),
        Box::new(random_range_one::RandomRangeOne::new()),
        Box::new(uncatchable_signal::UncatchableSignal::new()),
        Box::new(find_all_count_zero::FindAllCountZero::new()),
        Box::new(invalid_strconv_size::InvalidStrconvSize::new()),
        Box::new(decimal_file_mode::DecimalFileMode::new()),
        Box::new(request_chosen_member::RequestChosenMember::new()),
        Box::new(http_status_literal::HttpStatusLiteral::new()),
        Box::new(yoda_condition::YodaCondition::new()),
        Box::new(for_true::ForTrue::new()),
        Box::new(slice_to_length::SliceToLength::new()),
        Box::new(redundant_make_capacity::RedundantMakeCapacity::new()),
        Box::new(buffer_conversion::BufferConversion::new()),
        Box::new(print_of_sprintf::PrintOfSprintf::new()),
        Box::new(nesting_weighted_complexity::NestingWeightedComplexity::new()),
        Box::new(missing_license_header::MissingLicenseHeader::new()),
        Box::new(nested_anonymous_struct::NestedAnonymousStruct::new()),
        Box::new(single_method_interface_name::SingleMethodInterfaceName::new()),
        Box::new(if_init_only_in_condition::IfInitOnlyInCondition::new()),
        Box::new(undocumented_blank_import::UndocumentedBlankImport::new()),
        Box::new(scattered_imports::ScatteredImports::new()),
        Box::new(empty_comment::EmptyComment::new()),
        Box::new(switch_without_default::SwitchWithoutDefault::new()),
        Box::new(else_if_without_else::ElseIfWithoutElse::new()),
        Box::new(semicolon_joined_statements::SemicolonJoinedStatements::new()),
        Box::new(long_case_clause::LongCaseClause::new()),
        Box::new(tick_leak::TickLeak::new()),
        Box::new(loop_variable_address::LoopVariableAddress::new()),
        Box::new(loop_variable_captured::LoopVariableCaptured::new()),
        Box::new(overwritten_parameter::OverwrittenParameter::new()),
        Box::new(dead_store::DeadStore::new()),
        Box::new(lock_held_on_return::LockHeldOnReturn::new()),
        Box::new(cancel_not_called_on_path::CancelNotCalledOnPath::new()),
        Box::new(resource_open_on_return::ResourceOpenOnReturn::new()),
        Box::new(insecure_cipher_suite::InsecureCipherSuite::new()),
        Box::new(deprecated_standard_api::DeprecatedStandardApi::new()),
        Box::new(bidi_control_character::BidiControlCharacter::new()),
        Box::new(goroutine_dump_in_response::GoroutineDumpInResponse::new()),
        Box::new(listen_all_interfaces::ListenAllInterfaces::new()),
        Box::new(stat_then_create::StatThenCreate::new()),
        Box::new(secret_in_literal::SecretInLiteral::new()),
        Box::new(unencrypted_request::UnencryptedRequest::new()),
        Box::new(hardcoded_ip_address::HardcodedIpAddress::new()),
        Box::new(command_from_path::CommandFromPath::new()),
        Box::new(jwt_unverified::JwtUnverified::new()),
        Box::new(rsa_pkcs1v15_encryption::RsaPkcs1v15Encryption::new()),
        Box::new(password_fast_hash::PasswordFastHash::new()),
        Box::new(constant_iv::ConstantIv::new()),
        Box::new(constant_salt::ConstantSalt::new()),
        Box::new(ssh_host_key_ignored::SshHostKeyIgnored::new()),
        Box::new(request_value_in_environment::RequestValueInEnvironment::new()),
        Box::new(request_value_in_sql::RequestValueInSql::new()),
        Box::new(request_value_in_xpath::RequestValueInXpath::new()),
        Box::new(request_value_parsed_as_template::RequestValueParsedAsTemplate::new()),
        Box::new(gob_decodes_request::GobDecodesRequest::new()),
        Box::new(request_value_in_html::RequestValueInHtml::new()),
        Box::new(redirect_status_not_3xx::RedirectStatusNot3xx::new()),
        Box::new(error_with_success_status::ErrorWithSuccessStatus::new()),
        Box::new(invalid_status_code::InvalidStatusCode::new()),
        Box::new(header_set_after_write::HeaderSetAfterWrite::new()),
        Box::new(status_written_twice::StatusWrittenTwice::new()),
        Box::new(listen_address_without_port::ListenAddressWithoutPort::new()),
        Box::new(default_http_client::DefaultHttpClient::new()),
        Box::new(client_without_timeout::ClientWithoutTimeout::new()),
        Box::new(unbounded_request_body::UnboundedRequestBody::new()),
        Box::new(cors_any_origin::CorsAnyOrigin::new()),
        Box::new(file_server_root::FileServerRoot::new()),
        Box::new(host_port_sprintf::HostPortSprintf::new()),
        Box::new(request_without_context::RequestWithoutContext::new()),
        Box::new(request_context_ignored::RequestContextIgnored::new()),
        Box::new(command_name_with_arguments::CommandNameWithArguments::new()),
        Box::new(seek_arguments_swapped::SeekArgumentsSwapped::new()),
        Box::new(non_canonical_header_key::NonCanonicalHeaderKey::new()),
        Box::new(break_in_select_loop::BreakInSelectLoop::new()),
        Box::new(channel_closed_twice::ChannelClosedTwice::new()),
        Box::new(cond_wait_outside_loop::CondWaitOutsideLoop::new()),
        Box::new(duration_times_duration::DurationTimesDuration::new()),
        Box::new(error_not_last_result::ErrorNotLastResult::new()),
        Box::new(errors_is_nil::ErrorsIsNil::new()),
        Box::new(errors_is_swapped::ErrorsIsSwapped::new()),
        Box::new(finalizer_keeps_object::FinalizerKeepsObject::new()),
        Box::new(integer_division_to_zero::IntegerDivisionToZero::new()),
        Box::new(nil_context_key::NilContextKey::new()),
        Box::new(nil_error_wrapped::NilErrorWrapped::new()),
        Box::new(nil_map_write::NilMapWrite::new()),
        Box::new(removes_system_directory::RemovesSystemDirectory::new()),
        Box::new(replacer_odd_arguments::ReplacerOddArguments::new()),
        Box::new(unknown_goos_value::UnknownGoosValue::new()),
        Box::new(untyped_constant_in_group::UntypedConstantInGroup::new()),
        Box::new(value_receiver_field_write::ValueReceiverFieldWrite::new()),
        Box::new(zero_time_comparison::ZeroTimeComparison::new()),
        Box::new(raw_block_encryption::RawBlockEncryption::new()),
        Box::new(constant_cipher_key::ConstantCipherKey::new()),
        Box::new(weak_elliptic_curve::WeakEllipticCurve::new()),
        Box::new(weak_password_hashing::WeakPasswordHashing::new()),
        Box::new(timing_unsafe_mac_compare::TimingUnsafeMacCompare::new()),
        Box::new(tls_renegotiation::TlsRenegotiation::new()),
        Box::new(narrowing_parsed_int::NarrowingParsedInt::new()),
        Box::new(query_rows_dropped::QueryRowsDropped::new()),
        Box::new(select_run_with_exec::SelectRunWithExec::new()),
        Box::new(placeholder_count_mismatch::PlaceholderCountMismatch::new()),
        Box::new(testmain_skips_run::TestmainSkipsRun::new()),
        Box::new(parallel_test_sets_env::ParallelTestSetsEnv::new()),
        Box::new(benchmark_ignores_n::BenchmarkIgnoresN::new()),
        Box::new(unauthenticated_cipher_mode::UnauthenticatedCipherMode::new()),
        Box::new(lowercase_comparison::LowercaseComparison::new()),
        Box::new(range_over_rune_conversion::RangeOverRuneConversion::new()),
        Box::new(bytes_compare_for_equality::BytesCompareForEquality::new()),
        Box::new(replace_all_spelled_out::ReplaceAllSpelledOut::new()),
        Box::new(address_dereferenced::AddressDereferenced::new()),
        Box::new(builtin_print::BuiltinPrint::new()),
        Box::new(sort_via_wrapper_type::SortViaWrapperType::new()),
        Box::new(guarded_delete::GuardedDelete::new()),
        Box::new(nil_check_before_len::NilCheckBeforeLen::new()),
        Box::new(manual_copy_loop::ManualCopyLoop::new()),
        Box::new(manual_map_clear::ManualMapClear::new()),
        Box::new(sprintf_without_arguments::SprintfWithoutArguments::new()),
        Box::new(string_concat_in_loop::StringConcatInLoop::new()),
        Box::new(escaped_regexp_literal::EscapedRegexpLiteral::new()),
        Box::new(bool_return_if::BoolReturnIf::new()),
        Box::new(empty_interface_spelled_out::EmptyInterfaceSpelledOut::new()),
        Box::new(increment_by_one::IncrementByOne::new()),
        Box::new(explicit_zero_value::ExplicitZeroValue::new()),
        Box::new(redundant_import_alias::RedundantImportAlias::new()),
        Box::new(receiver_named_self::ReceiverNamedSelf::new()),
        Box::new(dot_import::DotImport::new()),
        Box::new(goto_statement::GotoStatement::new()),
        Box::new(naked_return::NakedReturn::new()),
        Box::new(comment_without_space::CommentWithoutSpace::new()),
        Box::new(initialism_case::InitialismCase::new()),
        Box::new(duration_name_with_unit::DurationNameWithUnit::new()),
        Box::new(many_results::ManyResults::new()),
        Box::new(large_interface::LargeInterface::new()),
        Box::new(large_struct::LargeStruct::new()),
        Box::new(default_case_in_middle::DefaultCaseInMiddle::new()),
        Box::new(undocumented_exported::UndocumentedExported::new()),
        Box::new(unused_receiver::UnusedReceiver::new()),
        Box::new(error_variable_name::ErrorVariableName::new()),
        Box::new(error_type_asserted::ErrorTypeAsserted::new()),
        Box::new(exit_outside_main::ExitOutsideMain::new()),
        Box::new(getter_named_get::GetterNamedGet::new()),
        Box::new(stuttering_name::StutteringName::new()),
        Box::new(invisible_character_in_string::InvisibleCharacterInString::new()),
        Box::new(unused_type_parameter::UnusedTypeParameter::new()),
        Box::new(omitempty_on_struct::OmitemptyOnStruct::new()),
        Box::new(timer_per_iteration::TimerPerIteration::new()),
        Box::new(listen_error_ignored::ListenErrorIgnored::new()),
        Box::new(exported_embedded_mutex::ExportedEmbeddedMutex::new()),
        Box::new(exported_returns_unexported::ExportedReturnsUnexported::new()),
        Box::new(errorf_multiple_wrap::ErrorfMultipleWrap::new()),
        Box::new(tag_on_unexported_field::TagOnUnexportedField::new()),
        Box::new(less_with_or_equal::LessWithOrEqual::new()),
        Box::new(regexp_compiled_per_call::RegexpCompiledPerCall::new()),
        Box::new(verb_in_errors_new::VerbInErrorsNew::new()),
        Box::new(swapped_prefix_arguments::SwappedPrefixArguments::new()),
    ];
    rules.extend(taint_flows::rules());
    rules.extend(across_calls::rules());
    rules
}

/// Metadata of a rule in the `tx0/go` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo::new("go", name, tier, level, tags, summary)
}
