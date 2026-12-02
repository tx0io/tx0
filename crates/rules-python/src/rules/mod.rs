//! The rules of the Python pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::Rule;

mod admin_port_open_to_world;
mod ambiguous_name;
mod any_annotation;
mod api_gateway_without_auth;
mod array_from_generator;
mod assert_always_true;
mod assert_false_in_test;
mod assert_joined_conditions;
mod assert_none_on_comparison;
mod assert_true_with_expected;
mod assert_tuple;
mod assertion_after_raising_call;
mod assertion_in_try_caught;
mod assertion_literal_type_mismatch;
mod assignment_contradicts_annotation;
mod async_client_call_not_awaited;
mod async_lambda_handler;
mod async_timeout_parameter;
mod async_without_await;
mod autouse_fixture_with_params;
mod bare_except;
mod bare_generic_annotation;
mod bare_pytest_helper_names;
mod bare_raise_in_finally;
mod bare_raise_outside_handler;
mod blocking_call_in_async;
mod bool_literal_comparison;
mod boolean_return_if;
mod bs4_class_string_with_spaces;
mod bs4_find_unchecked;
mod bs4_legacy_method;
mod bs4_without_parser;
mod busday_weekmask_invalid;
mod cached_method;
mod call_arguments_mismatch;
mod callback_arity_mismatch;
mod cancel_scope_without_await;
mod cancellation_swallowed;
mod case_only_name_clash;
mod catch_all_error_thrown;
mod cdk_bucket_open_to_public_grants;
mod cdk_public_network_access;
mod cdk_storage_unencrypted;
mod check_before_remove;
mod class_attribute_naming;
mod class_attribute_redefined;
mod class_naming;
mod class_skips_exception_base;
mod client_created_in_handler;
mod cloudwatch_reserved_namespace;
mod collapsible_if;
mod command_string_without_shell;
mod commented_out_code;
mod comparison_or_literal;
mod complex_class;
mod complex_condition;
mod comprehension_key_never_varies;
mod condition_covered_by_earlier;
mod condition_short_circuited;
mod conditional_inside_conditional;
mod conditional_max_min;
mod consecutive_appends;
mod consecutive_set_adds;
mod constant_dict_comprehension;
mod constant_iv;
mod constant_salt;
mod constructor_around_generator;
mod cookie_without_flags;
mod copying_comprehension;
mod coroutine_not_awaited;
mod cors_any_origin;
mod cors_middleware_not_last;
mod csrf_check_off;
mod cyclomatic_complexity;
mod dataclass_field_unannotated;
mod dataclass_mutable_default;
mod dataframe_values;
mod dataloader_without_workers;
mod datetime_out_of_range;
mod dead_private_class;
mod debugger_call;
mod decimal_file_mode;
mod decorator_order;
mod deep_nesting;
mod default_fixture_scope;
mod defaultdict_factory_keyword;
mod dependency_without_annotated;
mod deprecated_logger_warn;
mod dict_unpacked_as_pairs;
mod digest_compared_with_equals;
mod discarded_result;
mod django_debug_setting;
mod django_field_mutable_default;
mod django_form_all_fields;
mod django_locals_context;
mod django_model_without_str;
mod django_nullable_text_field;
mod django_pickle_sessions;
mod double_negation;
mod dunder_all_entry;
mod duplicate_base_class;
mod duplicate_condition;
mod duplicate_import;
mod duplicate_key;
mod duplicate_parametrize_case;
mod duplicate_set_item;
mod eager_log_formatting;
mod einops_expression_malformed;
mod else_after_return;
mod empty_block;
mod empty_collection_call;
mod empty_database_password;
mod empty_function;
mod empty_membership;
mod enum_with_generated_methods;
mod enumerate_index_lookup;
mod environ_changed_in_test;
mod environ_copy_still_live;
mod eq_without_hash;
mod equality_chain_to_membership;
mod error_log_without_traceback;
mod error_page_sent_as_ok;
mod estimator_init_sets_fitted_attribute;
mod eval_exec;
mod exact_type_test;
mod except_joined_types;
mod except_shadowed;
mod exception_name_suffix;
mod exit_reraises_exception;
mod explicit_super_arguments;
mod fastapi_debug;
mod file_io_in_async;
mod file_not_closed;
mod file_used_after_with;
mod finally_jump;
mod first_parameter_name;
mod fixed_truth_condition;
mod fixture_addfinalizer;
mod fixture_parentheses_mixed;
mod fixture_positional_options;
mod fixture_yields_twice;
mod flask_debug;
mod float_literal_equality;
mod format_arguments;
mod format_call_mismatch;
mod fromkeys_shared_value;
mod fstring_in_fstring;
mod fstring_without_placeholders;
mod function_naming;
mod generator_fixture_without_cleanup;
mod generic_base_class;
mod get_default_mutated;
mod get_with_none_default;
mod getfixturevalue_literal;
mod global_statement;
mod graphiql_explorer_on;
mod groupby_group_stored;
mod hardcoded_aws_key;
mod hardcoded_aws_region;
mod hardcoded_credential;
mod hardcoded_flask_secret;
mod hardcoded_ip_address;
mod hardcoded_jwt_secret;
mod identical_branches;
mod identical_functions;
mod identical_operands;
mod image_size_limit_off;
mod implicit_concatenation;
mod incompatible_literal_operands;
mod incomplete_ordering;
mod inconsistent_base_order;
mod inconsistent_return;
mod invalid_escape;
mod invalid_regex;
mod is_literal;
mod isclose_without_abs_tol;
mod isinstance_bad_class;
mod isinstance_calls_mergeable;
mod isinstance_joined_types;
mod items_part_unused;
mod iter_method_returns_collection;
mod iterating_non_iterable;
mod join_non_strings;
mod json_response_non_dict;
mod jump_at_block_end;
mod jump_out_of_task_group;
mod jwt_none_algorithm;
mod key_loop_lookup;
mod keys_call_in_loop;
mod lambda_assignment;
mod lambda_reserved_environment;
mod late_module_import;
mod ldap_anonymous_bind;
mod legacy_typing_generic;
mod legacy_union_syntax;
mod length_sign_test;
mod length_test_against_zero;
mod list_call_without_pagination;
mod listen_on_any_address;
mod literal_misuse;
mod literal_wrapped_in_constructor;
mod logging_format_mismatch;
mod long_file;
mod long_function;
mod long_line;
mod long_sleep_instead_of_forever;
mod loop_copies_items;
mod loop_else_without_break;
mod loop_runs_once;
mod loop_variable_closure;
mod loop_yield_delegation;
mod lxml_entity_expansion;
mod main_guard_misspelled;
mod map_with_lambda;
mod mark_on_fixture;
mod mark_safe_formatted;
mod member_named_after_class;
mod merge_without_validate;
mod mergeable_comparison_chain;
mod method_could_be_static;
mod method_naming;
mod method_tested_as_value;
mod method_without_self;
mod missing_final_newline;
mod missing_parameter_annotation;
mod missing_return_annotation;
mod mock_check_without_assert;
mod modified_while_iterating;
mod module_init_without_super;
mod module_naming;
mod multiple_imports_per_line;
mod multiple_statements_per_line;
mod mutable_default_argument;
mod naive_aware_datetime_mixed;
mod naive_datetime_now;
mod naive_utc_datetime;
mod nan_equality;
mod needless_pass;
mod negated_comparison;
mod nested_event_loop;
mod nested_loop_reuses_variable;
mod nesting_weighted_complexity;
mod no_content_with_body;
mod non_string_environ_value;
mod none_comparison;
mod none_dereference_across_calls;
mod none_result_used;
mod not_an_exception;
mod not_implemented_truth;
mod numpy_legacy_random;
mod object_base_class;
mod old_typevar_in_alias;
mod open_mode;
mod open_without_encoding;
mod operator_raises_not_implemented;
mod optional_field_without_default;
mod order_discarded;
mod os_system;
mod overwritten_item;
mod pandas_inplace;
mod parameter_naming;
mod parameter_overwritten;
mod parametrize_argument_repeated;
mod parametrize_without_cases;
mod parenthesized_condition;
mod password_hashed_with_digest;
mod patch_with_constant_lambda;
mod patch_without_spec;
mod pipeline_without_memory;
mod plugins_outside_conftest;
mod policy_allows_everything;
mod predictable_secret;
mod preprocess_result_ignored;
mod print_in_tf_function;
mod print_redirect;
mod property_accessor_arity;
mod public_temp_path;
mod pydantic_mangled_attribute;
mod pytest_yield_fixture;
mod pytz_timezone_used;
mod pytz_tzinfo_argument;
mod query_args_in_post_route;
mod raise_not_implemented;
mod raises_broad_exception;
mod raises_context_unused;
mod range_len_loop;
mod read_csv_without_dtype;
mod readlines_in_loop;
mod recursive_tf_function;
mod redefined_function;
mod reduction_without_axis;
mod redundant_nested_conversion;
mod redundant_response_model;
mod redundant_return_none;
mod regex_anchor_binds_one_alternative;
mod regex_backtracking;
mod regex_case_range_gap;
mod regex_char_alternation;
mod regex_class_shorthand;
mod regex_combining_mark_in_class;
mod regex_duplicate_alternative;
mod regex_duplicate_class_member;
mod regex_empty_alternative;
mod regex_empty_group;
mod regex_flag_as_count;
mod regex_hard_to_read;
mod regex_lazy_dot_before_char;
mod regex_lazy_quantifier_at_end;
mod regex_named_group_unused;
mod regex_needless_group;
mod regex_nested_repetition;
mod regex_octal_escape;
mod regex_plain_substitution;
mod regex_repeated_empty;
mod regex_repeated_spaces;
mod regex_single_char_class;
mod regex_unmatchable_anchor;
mod regex_verbose_quantifier;
mod removed_compression_import;
mod removed_numpy_alias;
mod removed_stdlib_api;
mod removed_unittest_alias;
mod repeated_branch_body;
mod repeated_prefix_test;
mod repeated_string_literal;
mod repeated_unary_sign;
mod request_header_subscript;
mod request_without_timeout;
mod return_contradicts_annotation;
mod return_in_init;
mod returned_tuple_lengths_differ;
mod reversed_sorted;
mod reversed_unordered;
mod route_decorator_not_outermost;
mod route_mixes_safe_and_unsafe_methods;
mod route_parameter_not_taken;
mod router_included_before_routes;
mod router_prefix_at_include;
mod s3_bucket_without_ssl;
mod s3_bucket_without_versioning;
mod s3_call_without_bucket_owner;
mod s3_object_public_acl;
mod s3_public_acl;
mod same_literal_every_return;
mod security_group_open_egress;
mod self_assignment;
mod self_comparing_assertion;
mod send_file_without_name;
mod sentinel_compared_by_value;
mod several_calls_in_raises_block;
mod shadowed_builtin;
mod silent_exception_handler;
mod single_task_group;
mod skip_without_reason;
mod sleep_polling_in_async;
mod sleep_zero_checkpoint;
mod slice_prefix_comparison;
mod slots_conflict;
mod special_method_arity;
mod special_method_wrong_literal;
mod sql_built_from_strings;
mod sql_formatted_before_execution;
mod ssh_unknown_host_accepted;
mod standalone_assignment_expression;
mod star_handler_group_type;
mod state_loaded_without_mode;
mod statement_without_effect;
mod stop_iteration_in_generator;
mod strftime_hour_marker_mismatch;
mod strip_with_word;
mod subprocess_run_unchecked;
mod subprocess_shell;
mod swap_through_temporary;
mod swapped_augmented_operator;
mod sync_with_async_manager;
mod tab_indentation;
mod taint_flows;
mod tar_extract_without_filter;
mod task_reference_dropped;
mod temp_factory_in_test;
mod tempfile_mktemp;
mod template_autoescape_off;
mod test_class_collects_nothing;
mod test_parameter_default;
mod test_passes_by_returning;
mod testclient_data_for_body;
mod tf_gather_validate_indices;
mod tls_verify_disabled;
mod todo_comment;
mod token_expiry_ignored;
mod token_signature_ignored;
mod token_without_expiry;
mod too_many_fields;
mod too_many_locals;
mod too_many_parameters;
mod too_many_returns;
mod torch_autograd_variable;
mod torch_load_unrestricted;
mod try_fail_instead_of_raises;
mod tstring_plus_str;
mod tstring_printed_raw;
mod type_alias_annotation;
mod type_variable_name_mismatch;
mod typevar_function_signature;
mod typevar_two_variances;
mod uncalled_private_method;
mod unchecked_field_constraints;
mod unconditional_recursion;
mod undefined_name;
mod undocumented_class;
mod undocumented_function;
mod undocumented_module;
mod unencrypted_connection;
mod unhashable_literal;
mod unlisted_star_import;
mod unparsable_number_literal;
mod unraised_exception;
mod unreachable_code;
mod unsafe_deserialization;
mod unseeded_randomness;
mod unused_import;
mod unused_local_definition;
mod unused_parameter;
mod unused_variable;
mod useless_reraise;
mod uvicorn_reload_app_object;
mod vague_test_assertion;
mod validator_input_type_after;
mod validator_returns_nothing;
mod variable_in_tf_function;
mod variable_naming;
mod warns_broad_warning;
mod wasteful_idiom;
mod weak_cipher;
mod weak_hash;
mod weak_key_size;
mod weak_password_hasher;
mod weak_tls_version;
mod where_without_choices;
mod whitespace_at_line_end;
mod with_inside_with;
mod world_writable_mode;
mod write_only_private_field;
mod yaml_unsafe_load;
mod yield_without_finally;
mod zip_without_strict;

/// Every rule of the pack.
#[must_use]
#[allow(clippy::too_many_lines, reason = "a list with one line per rule")]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules: Vec<Box<dyn Rule>> = vec![
        Box::new(admin_port_open_to_world::AdminPortOpenToWorld::new()),
        Box::new(ambiguous_name::AmbiguousName::new()),
        Box::new(any_annotation::AnyAnnotation::new()),
        Box::new(api_gateway_without_auth::ApiGatewayWithoutAuth::new()),
        Box::new(array_from_generator::ArrayFromGenerator::new()),
        Box::new(assert_always_true::AssertAlwaysTrue::new()),
        Box::new(assert_false_in_test::AssertFalseInTest::new()),
        Box::new(assert_joined_conditions::AssertJoinedConditions::new()),
        Box::new(assert_none_on_comparison::AssertNoneOnComparison::new()),
        Box::new(assert_true_with_expected::AssertTrueWithExpected::new()),
        Box::new(assert_tuple::AssertTuple::new()),
        Box::new(assertion_after_raising_call::AssertionAfterRaisingCall::new()),
        Box::new(assertion_in_try_caught::AssertionInTryCaught::new()),
        Box::new(assertion_literal_type_mismatch::AssertionLiteralTypeMismatch::new()),
        Box::new(assignment_contradicts_annotation::AssignmentContradictsAnnotation::new()),
        Box::new(async_client_call_not_awaited::AsyncClientCallNotAwaited::new()),
        Box::new(async_lambda_handler::AsyncLambdaHandler::new()),
        Box::new(async_timeout_parameter::AsyncTimeoutParameter::new()),
        Box::new(async_without_await::AsyncWithoutAwait::new()),
        Box::new(autouse_fixture_with_params::AutouseFixtureWithParams::new()),
        Box::new(bare_except::BareExcept::new()),
        Box::new(bare_generic_annotation::BareGenericAnnotation::new()),
        Box::new(bare_pytest_helper_names::BarePytestHelperNames::new()),
        Box::new(bare_raise_in_finally::BareRaiseInFinally::new()),
        Box::new(bare_raise_outside_handler::BareRaiseOutsideHandler::new()),
        Box::new(blocking_call_in_async::BlockingCallInAsync::new()),
        Box::new(bool_literal_comparison::BoolLiteralComparison::new()),
        Box::new(comparison_or_literal::ComparisonOrLiteral::new()),
        Box::new(complex_condition::ComplexCondition::new()),
        Box::new(bs4_class_string_with_spaces::Bs4ClassStringWithSpaces::new()),
        Box::new(bs4_find_unchecked::Bs4FindUnchecked::new()),
        Box::new(bs4_legacy_method::Bs4LegacyMethod::new()),
        Box::new(bs4_without_parser::Bs4WithoutParser::new()),
        Box::new(busday_weekmask_invalid::BusdayWeekmaskInvalid::new()),
        Box::new(cached_method::CachedMethod::new()),
        Box::new(call_arguments_mismatch::CallArgumentsMismatch::new()),
        Box::new(callback_arity_mismatch::CallbackArityMismatch::new()),
        Box::new(cancel_scope_without_await::CancelScopeWithoutAwait::new()),
        Box::new(cancellation_swallowed::CancellationSwallowed::new()),
        Box::new(case_only_name_clash::CaseOnlyNameClash::new()),
        Box::new(catch_all_error_thrown::CatchAllErrorThrown::new()),
        Box::new(class_attribute_naming::ClassAttributeNaming::new()),
        Box::new(cdk_bucket_open_to_public_grants::CdkBucketOpenToPublicGrants::new()),
        Box::new(cdk_public_network_access::CdkPublicNetworkAccess::new()),
        Box::new(cdk_storage_unencrypted::CdkStorageUnencrypted::new()),
        Box::new(check_before_remove::CheckBeforeRemove::new()),
        Box::new(class_attribute_redefined::ClassAttributeRedefined::new()),
        Box::new(class_naming::ClassNaming::new()),
        Box::new(class_skips_exception_base::ClassSkipsExceptionBase::new()),
        Box::new(client_created_in_handler::ClientCreatedInHandler::new()),
        Box::new(cloudwatch_reserved_namespace::CloudwatchReservedNamespace::new()),
        Box::new(collapsible_if::CollapsibleIf::new()),
        Box::new(command_string_without_shell::CommandStringWithoutShell::new()),
        Box::new(complex_class::ComplexClass::new()),
        Box::new(comprehension_key_never_varies::ComprehensionKeyNeverVaries::new()),
        Box::new(condition_covered_by_earlier::ConditionCoveredByEarlier::new()),
        Box::new(condition_short_circuited::ConditionShortCircuited::new()),
        Box::new(conditional_inside_conditional::ConditionalInsideConditional::new()),
        Box::new(conditional_max_min::ConditionalMaxMin::new()),
        Box::new(consecutive_appends::ConsecutiveAppends::new()),
        Box::new(consecutive_set_adds::ConsecutiveSetAdds::new()),
        Box::new(constant_dict_comprehension::ConstantDictComprehension::new()),
        Box::new(constant_iv::ConstantIv::new()),
        Box::new(constant_salt::ConstantSalt::new()),
        Box::new(constructor_around_generator::ConstructorAroundGenerator::new()),
        Box::new(cookie_without_flags::CookieWithoutFlags::new()),
        Box::new(copying_comprehension::CopyingComprehension::new()),
        Box::new(coroutine_not_awaited::CoroutineNotAwaited::new()),
        Box::new(cors_any_origin::CorsAnyOrigin::new()),
        Box::new(cors_middleware_not_last::CorsMiddlewareNotLast::new()),
        Box::new(csrf_check_off::CsrfCheckOff::new()),
        Box::new(cyclomatic_complexity::CyclomaticComplexity::new()),
        Box::new(dataclass_field_unannotated::DataclassFieldUnannotated::new()),
        Box::new(dataclass_mutable_default::DataclassMutableDefault::new()),
        Box::new(dataframe_values::DataframeValues::new()),
        Box::new(dataloader_without_workers::DataloaderWithoutWorkers::new()),
        Box::new(datetime_out_of_range::DatetimeOutOfRange::new()),
        Box::new(dead_private_class::DeadPrivateClass::new()),
        Box::new(debugger_call::DebuggerCall::new()),
        Box::new(decimal_file_mode::DecimalFileMode::new()),
        Box::new(decorator_order::DecoratorOrder::new()),
        Box::new(default_fixture_scope::DefaultFixtureScope::new()),
        Box::new(defaultdict_factory_keyword::DefaultdictFactoryKeyword::new()),
        Box::new(dependency_without_annotated::DependencyWithoutAnnotated::new()),
        Box::new(deprecated_logger_warn::DeprecatedLoggerWarn::new()),
        Box::new(commented_out_code::CommentedOutCode::new()),
        Box::new(dict_unpacked_as_pairs::DictUnpackedAsPairs::new()),
        Box::new(discarded_result::DiscardedResult::new()),
        Box::new(django_debug_setting::DjangoDebugSetting::new()),
        Box::new(django_field_mutable_default::DjangoFieldMutableDefault::new()),
        Box::new(django_form_all_fields::DjangoFormAllFields::new()),
        Box::new(django_locals_context::DjangoLocalsContext::new()),
        Box::new(django_model_without_str::DjangoModelWithoutStr::new()),
        Box::new(django_nullable_text_field::DjangoNullableTextField::new()),
        Box::new(django_pickle_sessions::DjangoPickleSessions::new()),
        Box::new(double_negation::DoubleNegation::new()),
        Box::new(dunder_all_entry::DunderAllEntry::new()),
        Box::new(duplicate_base_class::DuplicateBaseClass::new()),
        Box::new(duplicate_condition::DuplicateCondition::new()),
        Box::new(duplicate_key::DuplicateKey::new()),
        Box::new(file_used_after_with::FileUsedAfterWith::new()),
        Box::new(get_default_mutated::GetDefaultMutated::new()),
        Box::new(identical_functions::IdenticalFunctions::new()),
        Box::new(duplicate_import::DuplicateImport::new()),
        Box::new(duplicate_parametrize_case::DuplicateParametrizeCase::new()),
        Box::new(duplicate_set_item::DuplicateSetItem::new()),
        Box::new(image_size_limit_off::ImageSizeLimitOff::new()),
        Box::new(isinstance_joined_types::IsinstanceJoinedTypes::new()),
        Box::new(jwt_none_algorithm::JwtNoneAlgorithm::new()),
        Box::new(main_guard_misspelled::MainGuardMisspelled::new()),
        Box::new(method_tested_as_value::MethodTestedAsValue::new()),
        Box::new(parametrize_argument_repeated::ParametrizeArgumentRepeated::new()),
        Box::new(repeated_string_literal::RepeatedStringLiteral::new()),
        Box::new(eager_log_formatting::EagerLogFormatting::new()),
        Box::new(s3_object_public_acl::S3ObjectPublicAcl::new()),
        Box::new(test_passes_by_returning::TestPassesByReturning::new()),
        Box::new(einops_expression_malformed::EinopsExpressionMalformed::new()),
        Box::new(else_after_return::ElseAfterReturn::new()),
        Box::new(empty_block::EmptyBlock::new()),
        Box::new(empty_collection_call::EmptyCollectionCall::new()),
        Box::new(empty_database_password::EmptyDatabasePassword::new()),
        Box::new(empty_function::EmptyFunction::new()),
        Box::new(empty_membership::EmptyMembership::new()),
        Box::new(enum_with_generated_methods::EnumWithGeneratedMethods::new()),
        Box::new(enumerate_index_lookup::EnumerateIndexLookup::new()),
        Box::new(environ_changed_in_test::EnvironChangedInTest::new()),
        Box::new(environ_copy_still_live::EnvironCopyStillLive::new()),
        Box::new(eq_without_hash::EqWithoutHash::new()),
        Box::new(equality_chain_to_membership::EqualityChainToMembership::new()),
        Box::new(error_log_without_traceback::ErrorLogWithoutTraceback::new()),
        Box::new(error_page_sent_as_ok::ErrorPageSentAsOk::new()),
        Box::new(estimator_init_sets_fitted_attribute::EstimatorInitSetsFittedAttribute::new()),
        Box::new(eval_exec::EvalExec::new()),
        Box::new(exact_type_test::ExactTypeTest::new()),
        Box::new(except_joined_types::ExceptJoinedTypes::new()),
        Box::new(except_shadowed::ExceptShadowed::new()),
        Box::new(exception_name_suffix::ExceptionNameSuffix::new()),
        Box::new(exit_reraises_exception::ExitReraisesException::new()),
        Box::new(explicit_super_arguments::ExplicitSuperArguments::new()),
        Box::new(long_file::LongFile::new()),
        Box::new(file_io_in_async::FileIoInAsync::new()),
        Box::new(file_not_closed::FileNotClosed::new()),
        Box::new(finally_jump::FinallyJump::new()),
        Box::new(first_parameter_name::FirstParameterName::new()),
        Box::new(fixed_truth_condition::FixedTruthCondition::new()),
        Box::new(fixture_addfinalizer::FixtureAddfinalizer::new()),
        Box::new(fixture_parentheses_mixed::FixtureParenthesesMixed::new()),
        Box::new(fixture_positional_options::FixturePositionalOptions::new()),
        Box::new(fixture_yields_twice::FixtureYieldsTwice::new()),
        Box::new(flask_debug::FlaskDebug::new()),
        Box::new(float_literal_equality::FloatLiteralEquality::new()),
        Box::new(format_call_mismatch::FormatCallMismatch::new()),
        Box::new(fromkeys_shared_value::FromkeysSharedValue::new()),
        Box::new(fstring_in_fstring::FstringInFstring::new()),
        Box::new(fstring_without_placeholders::FstringWithoutPlaceholders::new()),
        Box::new(long_function::LongFunction::new()),
        Box::new(function_naming::FunctionNaming::new()),
        Box::new(generator_fixture_without_cleanup::GeneratorFixtureWithoutCleanup::new()),
        Box::new(generic_base_class::GenericBaseClass::new()),
        Box::new(get_with_none_default::GetWithNoneDefault::new()),
        Box::new(getfixturevalue_literal::GetfixturevalueLiteral::new()),
        Box::new(global_statement::GlobalStatement::new()),
        Box::new(graphiql_explorer_on::GraphiqlExplorerOn::new()),
        Box::new(groupby_group_stored::GroupbyGroupStored::new()),
        Box::new(hardcoded_aws_key::HardcodedAwsKey::new()),
        Box::new(hardcoded_aws_region::HardcodedAwsRegion::new()),
        Box::new(hardcoded_flask_secret::HardcodedFlaskSecret::new()),
        Box::new(hardcoded_ip_address::HardcodedIpAddress::new()),
        Box::new(hardcoded_credential::HardcodedCredential::new()),
        Box::new(hardcoded_jwt_secret::HardcodedJwtSecret::new()),
        Box::new(identical_branches::IdenticalBranches::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(boolean_return_if::BooleanReturnIf::new()),
        Box::new(implicit_concatenation::ImplicitConcatenation::new()),
        Box::new(incompatible_literal_operands::IncompatibleLiteralOperands::new()),
        Box::new(incomplete_ordering::IncompleteOrdering::new()),
        Box::new(inconsistent_base_order::InconsistentBaseOrder::new()),
        Box::new(inconsistent_return::InconsistentReturn::new()),
        Box::new(predictable_secret::PredictableSecret::new()),
        Box::new(invalid_escape::InvalidEscape::new()),
        Box::new(invalid_regex::InvalidRegex::new()),
        Box::new(is_literal::IsLiteral::new()),
        Box::new(isclose_without_abs_tol::IscloseWithoutAbsTol::new()),
        Box::new(isinstance_bad_class::IsinstanceBadClass::new()),
        Box::new(isinstance_calls_mergeable::IsinstanceCallsMergeable::new()),
        Box::new(items_part_unused::ItemsPartUnused::new()),
        Box::new(iter_method_returns_collection::IterMethodReturnsCollection::new()),
        Box::new(iterating_non_iterable::IteratingNonIterable::new()),
        Box::new(join_non_strings::JoinNonStrings::new()),
        Box::new(json_response_non_dict::JsonResponseNonDict::new()),
        Box::new(jump_at_block_end::JumpAtBlockEnd::new()),
        Box::new(jump_out_of_task_group::JumpOutOfTaskGroup::new()),
        Box::new(key_loop_lookup::KeyLoopLookup::new()),
        Box::new(keys_call_in_loop::KeysCallInLoop::new()),
        Box::new(lambda_assignment::LambdaAssignment::new()),
        Box::new(lambda_reserved_environment::LambdaReservedEnvironment::new()),
        Box::new(late_module_import::LateModuleImport::new()),
        Box::new(ldap_anonymous_bind::LdapAnonymousBind::new()),
        Box::new(legacy_typing_generic::LegacyTypingGeneric::new()),
        Box::new(legacy_union_syntax::LegacyUnionSyntax::new()),
        Box::new(length_sign_test::LengthSignTest::new()),
        Box::new(length_test_against_zero::LengthTestAgainstZero::new()),
        Box::new(list_call_without_pagination::ListCallWithoutPagination::new()),
        Box::new(listen_on_any_address::ListenOnAnyAddress::new()),
        Box::new(literal_misuse::LiteralMisuse::new()),
        Box::new(literal_wrapped_in_constructor::LiteralWrappedInConstructor::new()),
        Box::new(logging_format_mismatch::LoggingFormatMismatch::new()),
        Box::new(long_line::LongLine::new()),
        Box::new(long_sleep_instead_of_forever::LongSleepInsteadOfForever::new()),
        Box::new(loop_copies_items::LoopCopiesItems::new()),
        Box::new(loop_else_without_break::LoopElseWithoutBreak::new()),
        Box::new(loop_runs_once::LoopRunsOnce::new()),
        Box::new(loop_variable_closure::LoopVariableClosure::new()),
        Box::new(loop_yield_delegation::LoopYieldDelegation::new()),
        Box::new(lxml_entity_expansion::LxmlEntityExpansion::new()),
        Box::new(too_many_fields::TooManyFields::new()),
        Box::new(map_with_lambda::MapWithLambda::new()),
        Box::new(mark_on_fixture::MarkOnFixture::new()),
        Box::new(mark_safe_formatted::MarkSafeFormatted::new()),
        Box::new(member_named_after_class::MemberNamedAfterClass::new()),
        Box::new(merge_without_validate::MergeWithoutValidate::new()),
        Box::new(mergeable_comparison_chain::MergeableComparisonChain::new()),
        Box::new(method_could_be_static::MethodCouldBeStatic::new()),
        Box::new(method_naming::MethodNaming::new()),
        Box::new(method_without_self::MethodWithoutSelf::new()),
        Box::new(missing_final_newline::MissingFinalNewline::new()),
        Box::new(missing_parameter_annotation::MissingParameterAnnotation::new()),
        Box::new(missing_return_annotation::MissingReturnAnnotation::new()),
        Box::new(mock_check_without_assert::MockCheckWithoutAssert::new()),
        Box::new(modified_while_iterating::ModifiedWhileIterating::new()),
        Box::new(module_naming::ModuleNaming::new()),
        Box::new(module_init_without_super::ModuleInitWithoutSuper::new()),
        Box::new(multiple_imports_per_line::MultipleImportsPerLine::new()),
        Box::new(multiple_statements_per_line::MultipleStatementsPerLine::new()),
        Box::new(mutable_default_argument::MutableDefaultArgument::new()),
        Box::new(naive_datetime_now::NaiveDatetimeNow::new()),
        Box::new(naive_utc_datetime::NaiveUtcDatetime::new()),
        Box::new(nan_equality::NanEquality::new()),
        Box::new(needless_pass::NeedlessPass::new()),
        Box::new(negated_comparison::NegatedComparison::new()),
        Box::new(nested_event_loop::NestedEventLoop::new()),
        Box::new(nested_loop_reuses_variable::NestedLoopReusesVariable::new()),
        Box::new(deep_nesting::DeepNesting::new()),
        Box::new(no_content_with_body::NoContentWithBody::new()),
        Box::new(non_string_environ_value::NonStringEnvironValue::new()),
        Box::new(none_comparison::NoneComparison::new()),
        Box::new(none_result_used::NoneResultUsed::new()),
        Box::new(not_an_exception::NotAnException::new()),
        Box::new(not_implemented_truth::NotImplementedTruth::new()),
        Box::new(numpy_legacy_random::NumpyLegacyRandom::new()),
        Box::new(object_base_class::ObjectBaseClass::new()),
        Box::new(old_typevar_in_alias::OldTypevarInAlias::new()),
        Box::new(open_mode::OpenMode::new()),
        Box::new(open_without_encoding::OpenWithoutEncoding::new()),
        Box::new(operator_raises_not_implemented::OperatorRaisesNotImplemented::new()),
        Box::new(optional_field_without_default::OptionalFieldWithoutDefault::new()),
        Box::new(order_discarded::OrderDiscarded::new()),
        Box::new(os_system::OsSystem::new()),
        Box::new(parameter_naming::ParameterNaming::new()),
        Box::new(overwritten_item::OverwrittenItem::new()),
        Box::new(pandas_inplace::PandasInplace::new()),
        Box::new(parameter_overwritten::ParameterOverwritten::new()),
        Box::new(parametrize_without_cases::ParametrizeWithoutCases::new()),
        Box::new(parenthesized_condition::ParenthesizedCondition::new()),
        Box::new(format_arguments::FormatArguments::new()),
        Box::new(patch_with_constant_lambda::PatchWithConstantLambda::new()),
        Box::new(patch_without_spec::PatchWithoutSpec::new()),
        Box::new(pipeline_without_memory::PipelineWithoutMemory::new()),
        Box::new(plugins_outside_conftest::PluginsOutsideConftest::new()),
        Box::new(policy_allows_everything::PolicyAllowsEverything::new()),
        Box::new(preprocess_result_ignored::PreprocessResultIgnored::new()),
        Box::new(print_in_tf_function::PrintInTfFunction::new()),
        Box::new(print_redirect::PrintRedirect::new()),
        Box::new(property_accessor_arity::PropertyAccessorArity::new()),
        Box::new(public_temp_path::PublicTempPath::new()),
        Box::new(pydantic_mangled_attribute::PydanticMangledAttribute::new()),
        Box::new(pytest_yield_fixture::PytestYieldFixture::new()),
        Box::new(pytz_timezone_used::PytzTimezoneUsed::new()),
        Box::new(pytz_tzinfo_argument::PytzTzinfoArgument::new()),
        Box::new(query_args_in_post_route::QueryArgsInPostRoute::new()),
        Box::new(raise_not_implemented::RaiseNotImplemented::new()),
        Box::new(raises_broad_exception::RaisesBroadException::new()),
        Box::new(raises_context_unused::RaisesContextUnused::new()),
        Box::new(range_len_loop::RangeLenLoop::new()),
        Box::new(read_csv_without_dtype::ReadCsvWithoutDtype::new()),
        Box::new(readlines_in_loop::ReadlinesInLoop::new()),
        Box::new(recursive_tf_function::RecursiveTfFunction::new()),
        Box::new(redefined_function::RedefinedFunction::new()),
        Box::new(reduction_without_axis::ReductionWithoutAxis::new()),
        Box::new(redundant_nested_conversion::RedundantNestedConversion::new()),
        Box::new(redundant_response_model::RedundantResponseModel::new()),
        Box::new(redundant_return_none::RedundantReturnNone::new()),
        Box::new(regex_anchor_binds_one_alternative::RegexAnchorBindsOneAlternative::new()),
        Box::new(regex_case_range_gap::RegexCaseRangeGap::new()),
        Box::new(regex_char_alternation::RegexCharAlternation::new()),
        Box::new(regex_class_shorthand::RegexClassShorthand::new()),
        Box::new(regex_combining_mark_in_class::RegexCombiningMarkInClass::new()),
        Box::new(regex_duplicate_alternative::RegexDuplicateAlternative::new()),
        Box::new(regex_duplicate_class_member::RegexDuplicateClassMember::new()),
        Box::new(regex_empty_alternative::RegexEmptyAlternative::new()),
        Box::new(regex_empty_group::RegexEmptyGroup::new()),
        Box::new(regex_flag_as_count::RegexFlagAsCount::new()),
        Box::new(regex_hard_to_read::RegexHardToRead::new()),
        Box::new(regex_lazy_dot_before_char::RegexLazyDotBeforeChar::new()),
        Box::new(regex_lazy_quantifier_at_end::RegexLazyQuantifierAtEnd::new()),
        Box::new(regex_named_group_unused::RegexNamedGroupUnused::new()),
        Box::new(regex_needless_group::RegexNeedlessGroup::new()),
        Box::new(regex_nested_repetition::RegexNestedRepetition::new()),
        Box::new(regex_backtracking::RegexExponentialBacktracking::new()),
        Box::new(regex_backtracking::RegexPolynomialBacktracking::new()),
        Box::new(regex_backtracking::RegexBacktrackingOnInput::new()),
        Box::new(regex_octal_escape::RegexOctalEscape::new()),
        Box::new(regex_plain_substitution::RegexPlainSubstitution::new()),
        Box::new(regex_repeated_empty::RegexRepeatedEmpty::new()),
        Box::new(regex_repeated_spaces::RegexRepeatedSpaces::new()),
        Box::new(regex_single_char_class::RegexSingleCharClass::new()),
        Box::new(regex_unmatchable_anchor::RegexUnmatchableAnchor::new()),
        Box::new(regex_verbose_quantifier::RegexVerboseQuantifier::new()),
        Box::new(removed_compression_import::RemovedCompressionImport::new()),
        Box::new(removed_numpy_alias::RemovedNumpyAlias::new()),
        Box::new(removed_stdlib_api::RemovedStdlibApi::new()),
        Box::new(removed_unittest_alias::RemovedUnittestAlias::new()),
        Box::new(repeated_branch_body::RepeatedBranchBody::new()),
        Box::new(repeated_prefix_test::RepeatedPrefixTest::new()),
        Box::new(repeated_unary_sign::RepeatedUnarySign::new()),
        Box::new(request_header_subscript::RequestHeaderSubscript::new()),
        Box::new(request_without_timeout::RequestWithoutTimeout::new()),
        Box::new(return_contradicts_annotation::ReturnContradictsAnnotation::new()),
        Box::new(return_in_init::ReturnInInit::new()),
        Box::new(returned_tuple_lengths_differ::ReturnedTupleLengthsDiffer::new()),
        Box::new(reversed_sorted::ReversedSorted::new()),
        Box::new(reversed_unordered::ReversedUnordered::new()),
        Box::new(route_decorator_not_outermost::RouteDecoratorNotOutermost::new()),
        Box::new(route_mixes_safe_and_unsafe_methods::RouteMixesSafeAndUnsafeMethods::new()),
        Box::new(route_parameter_not_taken::RouteParameterNotTaken::new()),
        Box::new(router_included_before_routes::RouterIncludedBeforeRoutes::new()),
        Box::new(router_prefix_at_include::RouterPrefixAtInclude::new()),
        Box::new(s3_bucket_without_ssl::S3BucketWithoutSsl::new()),
        Box::new(s3_bucket_without_versioning::S3BucketWithoutVersioning::new()),
        Box::new(s3_call_without_bucket_owner::S3CallWithoutBucketOwner::new()),
        Box::new(s3_public_acl::S3PublicAcl::new()),
        Box::new(same_literal_every_return::SameLiteralEveryReturn::new()),
        Box::new(security_group_open_egress::SecurityGroupOpenEgress::new()),
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(self_comparing_assertion::SelfComparingAssertion::new()),
        Box::new(send_file_without_name::SendFileWithoutName::new()),
        Box::new(sentinel_compared_by_value::SentinelComparedByValue::new()),
        Box::new(several_calls_in_raises_block::SeveralCallsInRaisesBlock::new()),
        Box::new(shadowed_builtin::ShadowedBuiltin::new()),
        Box::new(silent_exception_handler::SilentExceptionHandler::new()),
        Box::new(single_task_group::SingleTaskGroup::new()),
        Box::new(skip_without_reason::SkipWithoutReason::new()),
        Box::new(sleep_polling_in_async::SleepPollingInAsync::new()),
        Box::new(sleep_zero_checkpoint::SleepZeroCheckpoint::new()),
        Box::new(slice_prefix_comparison::SlicePrefixComparison::new()),
        Box::new(slots_conflict::SlotsConflict::new()),
        Box::new(special_method_arity::SpecialMethodArity::new()),
        Box::new(sql_built_from_strings::SqlBuiltFromStrings::new()),
        Box::new(special_method_wrong_literal::SpecialMethodWrongLiteral::new()),
        Box::new(ssh_unknown_host_accepted::SshUnknownHostAccepted::new()),
        Box::new(standalone_assignment_expression::StandaloneAssignmentExpression::new()),
        Box::new(star_handler_group_type::StarHandlerGroupType::new()),
        Box::new(state_loaded_without_mode::StateLoadedWithoutMode::new()),
        Box::new(statement_without_effect::StatementWithoutEffect::new()),
        Box::new(stop_iteration_in_generator::StopIterationInGenerator::new()),
        Box::new(strftime_hour_marker_mismatch::StrftimeHourMarkerMismatch::new()),
        Box::new(strip_with_word::StripWithWord::new()),
        Box::new(subprocess_run_unchecked::SubprocessRunUnchecked::new()),
        Box::new(subprocess_shell::SubprocessShell::new()),
        Box::new(swap_through_temporary::SwapThroughTemporary::new()),
        Box::new(swapped_augmented_operator::SwappedAugmentedOperator::new()),
        Box::new(sync_with_async_manager::SyncWithAsyncManager::new()),
        Box::new(tab_indentation::TabIndentation::new()),
        Box::new(nesting_weighted_complexity::NestingWeightedComplexity::new()),
        Box::new(tar_extract_without_filter::TarExtractWithoutFilter::new()),
        Box::new(task_reference_dropped::TaskReferenceDropped::new()),
        Box::new(temp_factory_in_test::TempFactoryInTest::new()),
        Box::new(tempfile_mktemp::TempfileMktemp::new()),
        Box::new(template_autoescape_off::TemplateAutoescapeOff::new()),
        Box::new(test_class_collects_nothing::TestClassCollectsNothing::new()),
        Box::new(test_parameter_default::TestParameterDefault::new()),
        Box::new(testclient_data_for_body::TestclientDataForBody::new()),
        Box::new(tf_gather_validate_indices::TfGatherValidateIndices::new()),
        Box::new(tls_verify_disabled::TlsVerifyDisabled::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(token_signature_ignored::TokenSignatureIgnored::new()),
        Box::new(too_many_locals::TooManyLocals::new()),
        Box::new(too_many_parameters::TooManyParameters::new()),
        Box::new(too_many_returns::TooManyReturns::new()),
        Box::new(torch_autograd_variable::TorchAutogradVariable::new()),
        Box::new(torch_load_unrestricted::TorchLoadUnrestricted::new()),
        Box::new(try_fail_instead_of_raises::TryFailInsteadOfRaises::new()),
        Box::new(tstring_plus_str::TstringPlusStr::new()),
        Box::new(tstring_printed_raw::TstringPrintedRaw::new()),
        Box::new(type_alias_annotation::TypeAliasAnnotation::new()),
        Box::new(type_variable_name_mismatch::TypeVariableNameMismatch::new()),
        Box::new(typevar_function_signature::TypevarFunctionSignature::new()),
        Box::new(typevar_two_variances::TypevarTwoVariances::new()),
        Box::new(uncalled_private_method::UncalledPrivateMethod::new()),
        Box::new(unchecked_field_constraints::UncheckedFieldConstraints::new()),
        Box::new(unconditional_recursion::UnconditionalRecursion::new()),
        Box::new(undefined_name::UndefinedName::new()),
        Box::new(undocumented_class::UndocumentedClass::new()),
        Box::new(undocumented_function::UndocumentedFunction::new()),
        Box::new(undocumented_module::UndocumentedModule::new()),
        Box::new(unencrypted_connection::UnencryptedConnection::new()),
        Box::new(unhashable_literal::UnhashableLiteral::new()),
        Box::new(unlisted_star_import::UnlistedStarImport::new()),
        Box::new(unparsable_number_literal::UnparsableNumberLiteral::new()),
        Box::new(unraised_exception::UnraisedException::new()),
        Box::new(unreachable_code::UnreachableCode::new()),
        Box::new(unsafe_deserialization::UnsafeDeserialization::new()),
        Box::new(unseeded_randomness::UnseededRandomness::new()),
        Box::new(unused_import::UnusedImport::new()),
        Box::new(unused_local_definition::UnusedLocalDefinition::new()),
        Box::new(unused_parameter::UnusedParameter::new()),
        Box::new(unused_variable::UnusedVariable::new()),
        Box::new(useless_reraise::UselessReraise::new()),
        Box::new(uvicorn_reload_app_object::UvicornReloadAppObject::new()),
        Box::new(vague_test_assertion::VagueTestAssertion::new()),
        Box::new(variable_naming::VariableNaming::new()),
        Box::new(validator_input_type_after::ValidatorInputTypeAfter::new()),
        Box::new(validator_returns_nothing::ValidatorReturnsNothing::new()),
        Box::new(variable_in_tf_function::VariableInTfFunction::new()),
        Box::new(warns_broad_warning::WarnsBroadWarning::new()),
        Box::new(wasteful_idiom::WastefulIdiom::new()),
        Box::new(weak_cipher::WeakCipher::new()),
        Box::new(weak_hash::WeakHash::new()),
        Box::new(weak_key_size::WeakKeySize::new()),
        Box::new(weak_password_hasher::WeakPasswordHasher::new()),
        Box::new(weak_tls_version::WeakTlsVersion::new()),
        Box::new(where_without_choices::WhereWithoutChoices::new()),
        Box::new(whitespace_at_line_end::WhitespaceAtLineEnd::new()),
        Box::new(with_inside_with::WithInsideWith::new()),
        Box::new(world_writable_mode::WorldWritableMode::new()),
        Box::new(write_only_private_field::WriteOnlyPrivateField::new()),
        Box::new(yaml_unsafe_load::YamlUnsafeLoad::new()),
        Box::new(yield_without_finally::YieldWithoutFinally::new()),
        Box::new(zip_without_strict::ZipWithoutStrict::new()),
        Box::new(none_dereference_across_calls::NoneDereferenceAcrossCalls::new()),
        Box::new(sql_formatted_before_execution::SqlFormattedBeforeExecution::new()),
        Box::new(password_hashed_with_digest::PasswordHashedWithDigest::new()),
        Box::new(naive_aware_datetime_mixed::NaiveAwareDatetimeMixed::new()),
        Box::new(fastapi_debug::FastapiDebug::new()),
        Box::new(digest_compared_with_equals::DigestComparedWithEquals::new()),
        Box::new(token_without_expiry::TokenWithoutExpiry::new()),
        Box::new(token_expiry_ignored::TokenExpiryIgnored::new()),
    ];
    rules.extend(taint_flows::rules());
    rules
}

/// Metadata of a rule with one integer parameter, the limit a measure may reach.
fn limited(name: &str, tier: Tier, summary: &str, param: &str, default: i64, description: &str) -> RuleInfo {
    info_with(
        name,
        tier,
        Level::Warning,
        &["maintainability"],
        summary,
        &[(param, ParamValue::Integer(default), description)],
    )
}
/// Metadata of a rule in the `tx0/python` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo::new("python", name, tier, level, tags, summary)
}

/// Metadata of a rule with parameters, each given as name, default and description.
fn info_with(
    name: &str,
    tier: Tier,
    level: Level,
    tags: &[&str],
    summary: &str,
    params: &[(&str, ParamValue, &str)],
) -> RuleInfo {
    info(name, tier, level, tags, summary)
        .with_params(params.iter().map(|(name, default, description)| (*name, default.clone(), *description)))
}
