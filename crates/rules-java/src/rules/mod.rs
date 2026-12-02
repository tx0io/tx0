//! The rules of the Java pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod abs_of_hash;
mod abstract_class_naming;
mod abstract_class_shape;
mod accessibility_override;
mod accessor_before_assignment;
mod accessor_wrong_field;
mod across_calls;
mod actuator_open_to_all;
mod always_granting_decision;
mod ambiguous_inherited_call;
mod anonymous_functional_class;
mod any_http_method_mapping;
mod any_origin_allowed;
mod append_object_stream;
mod approximate_math_constant;
mod arithmetic_comparator;
mod array_equals;
mod array_for_varargs;
mod array_to_string;
mod arrow_case_block;
mod assert_on_parameter;
mod assert_side_effect;
mod assert_statement_in_test;
mod assertion_caught_as_error;
mod assertion_in_thread;
mod assertion_type_mismatch;
mod assertion_without_message;
mod assertj_dedicated_assertion;
mod assignment_as_condition;
mod atomic_equals;
mod aws_client_without_credentials;
mod aws_client_without_region;
mod bare_block;
mod bare_thrown_by;
mod basic_auth_header;
mod bean_method_called_directly;
mod bean_without_usable_constructor;
mod biometric_without_crypto;
mod bool_literal_comparison;
mod boolean_return_if;
mod boolean_selector_parameter;
mod boolean_ternary;
mod boxed_boolean_condition;
mod boxed_identity;
mod boxing_constructor;
mod brace_position;
mod brain_method;
mod broad_throw;
mod broadcast_without_permission;
mod broken_method_source;
mod c_style_array;
mod cache_put_and_cacheable;
mod capacity_from_key;
mod case_folded_comparison;
mod catch_null_pointer;
mod catch_rethrow;
mod catch_throwable;
mod caught_monitor_state;
mod char_as_capacity;
mod charset_by_name;
mod checked_exception_commits;
mod class_fan_out;
mod class_in_interface;
mod class_literal_is_instance;
mod class_name_comparison;
mod class_named_like_supertype;
mod class_of_new_instance;
mod cleartext_url;
mod client_built_per_invocation;
mod clock_in_test;
mod clone_override;
mod clone_without_cloneable;
mod clone_without_super;
mod cloneable_without_clone;
mod close_in_resource_block;
mod closing_brace_after_code;
mod collapsible_if;
mod collect_to_list;
mod collections_sort;
mod command_from_strings;
mod command_path_lookup;
mod commented_out_code;
mod commons_date_truncate;
mod compare_min_value;
mod compare_subtraction;
mod compare_to_constant;
mod compare_to_overload;
mod compare_to_without_equals;
mod compared_with_nan;
mod competing_test_annotations;
mod complex_regex;
mod concat_in_append;
mod concatenated_lines;
mod condition_already_decided;
mod conditional_common_call;
mod conditional_operator;
mod console_output;
mod console_reader_boilerplate;
mod constant_condition;
mod constant_interface;
mod constant_iv;
mod constant_naming;
mod constant_overflow;
mod constant_salt;
mod consumer_without_assertion;
mod continue_statement;
mod cookie_protection_off;
mod csrf_disabled;
mod custom_crypto_algorithm;
mod cyclomatic_complexity;
mod dangling_else;
mod data_class_as_record;
mod dead_store;
mod deep_inheritance;
mod deep_nesting;
mod default_annotation_argument;
mod default_charset;
mod default_package;
mod default_password_encoder_user;
mod default_typing_enabled;
mod default_value_initializer;
mod delete_on_exit;
mod deprecated_declaration;
mod deprecated_member_call;
mod deprecated_without_details;
mod deprecation_without_doc_tag;
mod dereference_of_null;
mod description_after_assertion;
mod diamond;
mod digest_in_field;
mod disabled_test_without_reason;
mod discarded_scoped_binding;
mod double_brace_initialization;
mod doubled_unary;
mod duplicate_bean_name;
mod duplicate_condition;
mod duplicate_data_provider;
mod duplicate_factory_element;
mod duplicate_lifecycle_method;
mod duration_unit_mismatch;
mod eager_collection_fetch;
mod eager_log_message;
mod early_thread_start;
mod else_if_without_else;
mod empty_block;
mod empty_catch;
mod empty_class;
mod empty_database_password;
mod empty_method;
mod empty_source_file;
mod empty_string_conversion;
mod end_of_line_comment;
mod entity_as_request_body;
mod entity_without_no_arg_constructor;
mod enum_compared_with_equals;
mod enumeration_implementation;
mod equals_crossed_fields;
mod equals_null;
mod equals_overload;
mod equals_unchecked_cast;
mod equals_unrelated_type;
mod equals_without_hashcode;
mod equals_without_hashcode_in_hierarchy;
mod error_subclass;
mod escaped_printable_char;
mod exact_alarm;
mod exception_name_mismatch;
mod expected_exception_attribute;
mod expected_exception_mixed;
mod explicit_array_initializer;
mod explicit_default_gatherer_part;
mod explicit_gc;
mod exposed_static_state;
mod extensible_without_public_constructor;
mod external_storage;
mod externalizable_without_no_arg;
mod facts;
mod field_hides_inherited_field;
mod field_injection;
mod field_named_like_class;
mod field_naming;
mod fields_without_constructor;
mod file_delete_status;
mod file_existence_check;
mod final_proxied_class;
mod final_type_bound;
mod finalize_call;
mod finalize_clears_fields;
mod finalize_overload;
mod finalize_override;
mod finalize_without_super;
mod finalizer_attack_surface;
mod finalizers_on_exit;
mod finally_jump;
mod float_assertion_without_delta;
mod float_compare_by_operators;
mod float_counter;
mod float_equality;
mod float_literal_cast;
mod float_math_into_double;
mod flow;
mod for_as_while;
mod for_each_add;
mod format_arguments;
mod format_conversion_mismatch;
mod format_newline_escape;
mod format_passed_to_formatter;
mod format_without_arguments;
mod fresh_get_instance;
mod generated_id_equality;
mod generic_assertion_for_specific;
mod generic_throws;
mod grapheme_in_regex_class;
mod gyroscope_sensor;
mod hardcoded_credential;
mod hardcoded_database_key;
mod hardcoded_ip;
mod hardcoded_path;
mod hardcoded_region_name;
mod has_next_calls_next;
mod hash_capacity_from_size;
mod hash_field_not_in_equals;
mod hashcode_without_equals;
mod hashed_enum_collection;
mod hashed_key_without_hash_code;
mod hex_byte_without_padding;
mod high_frame_rate;
mod high_priority_bluetooth;
mod identical_branches;
mod identical_operands;
mod identity_map_value_key;
mod if_after_closing_brace;
mod if_chain_as_switch;
mod ignored_read_count;
mod ignored_record_serialization_member;
mod ignored_result;
mod ignored_serial_version;
mod ignored_serialization_hook;
mod ignored_status_result;
mod immutable_collection_mutation;
mod implementation_type_in_signature;
mod implicit_member_visibility;
mod implied;
mod import_kind_order;
mod impossible_mask;
mod incomplete_copy_constructor;
mod inconsistent_indentation;
mod increment_in_expression;
mod index_of_positive;
mod inexact_bigdecimal_literal;
mod inferable_local_type;
mod injected_field_in_constructor;
mod inner_class_could_be_static;
mod insecure_xml_signature;
mod instance_constant_field;
mod instance_initializer;
mod instance_state_under_static_lock;
mod instanceof_on_caught;
mod instanceof_then_cast;
mod instantiable_utility_class;
mod int_bits_to_double;
mod int_product_widened;
mod integer_division;
mod interface_repeated_from_supertype;
mod internal_api_import;
mod invalid_data_provider_type;
mod invalid_regex;
mod inverted_clamp;
mod invisible_annotation_lookup;
mod invisible_char_in_literal;
mod irregular_digit_groups;
mod iterator_next_without_end;
mod javadoc_test_tag;
mod javascript_interface;
mod jdbc_driver_load;
mod jdbc_index_zero;
mod junit4_test_import;
mod jwt_secret_in_code;
mod jwt_without_verification;
mod key_set_lookup;
mod keystore_key_without_authentication;
mod keyword_after_brace;
mod keyword_as_name;
mod label_in_switch;
mod labeled_statement;
mod lambda_as_method_ref;
mod lambda_param_parens;
mod lambda_return_block;
mod layout;
mod lazy_field_published_early;
mod ldap_unsafe_options;
mod legacy_assertions_in_jupiter;
mod legacy_date_api;
mod legacy_synchronized_class;
mod library_type_with_jdk_equivalent;
mod lifecycle_method_shape;
mod lifecycle_of_other_junit;
mod linear_collection_access;
mod literal_in_assertion;
mod literal_last_in_equals;
mod local_hides_field;
mod local_time_duration;
mod local_types;
mod locale_free_case_change;
mod lock_held_on_return;
mod lock_on_get_class;
mod lock_on_lock_object;
mod lock_on_value;
mod lock_order_inversion;
mod log_and_rethrow;
mod logger_declaration;
mod logger_of_other_class;
mod logic_before_super_call;
mod lone_if_in_pattern_case;
mod lone_synchronized_write_object;
mod long_anonymous_class;
mod long_case_clause;
mod long_condition;
mod long_file;
mod long_function;
mod long_inner_class;
mod long_lambda;
mod long_line;
mod long_number_without_separators;
mod long_term_aws_credentials;
mod lookup_of_unrelated_type;
mod loop_as_replace_all;
mod loop_as_stream;
mod loop_condition_never_changes;
mod loop_exits;
mod loop_inequality;
mod loop_never_entered;
mod loop_value_never_read;
mod loop_variable_wider_than_elements;
mod lost_exception_cause;
mod lowercase_literal_suffix;
mod magic_number;
mod main_throws;
mod manual_array_copy;
mod manual_clamp;
mod many_assertions_in_test;
mod many_autowired_constructors;
mod many_static_imports;
mod map_check_then_put;
mod markdown_doc_with_html;
mod mask_with_zero;
mod member_names_differ_by_case;
mod member_order;
mod mergeable_catches;
mod method_body_builder;
mod method_named_like_class;
mod method_naming;
mod method_returns_constant;
mod metrics;
mod misleading_indentation;
mod mismatched_lookup_type;
mod missing_braces;
mod missing_final_newline;
mod missing_license_header;
mod missing_override_annotation;
mod missing_serial_version;
mod misspelled_object_method;
mod mixed_argument_matchers;
mod mixed_box_conditional;
mod mixed_operator_precedence;
mod mixed_persistence_access;
mod mixed_text_block_indent;
mod mock_field_without_annotation;
mod mock_inside_stubbing;
mod modified_while_iterating;
mod modifier_order;
mod monitor_call_on_condition;
mod monitor_on_thread;
mod monitor_without_lock;
mod month_as_number;
mod multiple_declarators;
mod mutable_enum_field;
mod mutable_exception_field;
mod nan_check;
mod narrowing_compound_assignment;
mod native_deserialization;
mod near_miss_override;
mod needless_boxing;
mod needless_import;
mod needless_qualified_this;
mod needless_text_block_escape;
mod negated_equality;
mod negated_ternary_condition;
mod negative_size_check;
mod nested_assignment;
mod nested_conditional;
mod nested_field_hides_outer;
mod nested_switch;
mod nested_test_class_unmarked;
mod nested_try;
mod no_op_arithmetic;
mod non_short_circuit_logic;
mod notify_one;
mod now_without_zone;
mod null_check_after_dereference;
mod null_check_before_instanceof;
mod null_flow;
mod null_from_compute;
mod null_from_to_string;
mod null_into_non_null;
mod null_safe_equals_by_hand;
mod null_varargs_argument;
mod null_where_empty_expected;
mod nullability_on_primitive;
mod nullable_dereference;
mod octal_escape_before_digit;
mod octal_literal;
mod odd_remainder;
mod optional_null_comparison;
mod optional_of_collection;
mod optional_parameter;
mod optional_primitive_parameter;
mod out_of_range_comparison;
mod out_of_range_date_field;
mod overridable_call_in_constructor;
mod override_drops_synchronized;
mod override_weaker_access;
mod override_without_supermethod;
mod overwritten_entry;
mod overwritten_increment;
mod package_naming;
mod package_path_mismatch;
mod parameter_overwritten;
mod pass_through_override;
mod pattern;
mod persistent_device_identifier;
mod posix_class_without_unicode;
mod predictable_secret;
mod predictable_string_operation;
mod primitive_array_as_list;
mod print_stack_trace;
mod private_method_for_inner_class;
mod private_read_resolve;
mod process_exit;
mod prompt_then_readln;
mod protected_in_final_class;
mod protocol_violation;
mod public_abstract_constructor;
mod public_finalize;
mod public_instance_field;
mod public_jupiter_test;
mod public_temp_path;
mod quadratic_string_building;
mod qualified_mockito_call;
mod qualified_type_name;
mod query_in_loop;
mod random_double_to_int;
mod random_test_data;
mod raw_empty_collection;
mod raw_location_updates;
mod raw_type;
mod reassigned_lock_field;
mod receiver_without_permission;
mod record_array_component;
mod record_field_reflection;
mod record_pattern_candidate;
mod record_serial_version;
mod redundant_abstract_method;
mod redundant_cast;
mod redundant_collector;
mod redundant_eq_matchers;
mod redundant_jump;
mod redundant_modifier;
mod redundant_parentheses;
mod redundant_range_check;
mod redundant_record_member;
mod redundant_subclass_catch;
mod redundant_supertype;
mod redundant_throws;
mod reference_comparison;
mod reflective_class_load;
mod regex;
mod regex_anchor_binds_one_alternative;
mod regex_backtracking;
mod regex_char_alternation;
mod regex_compiled_in_loop;
mod regex_contradictory_lookahead;
mod regex_control_escape_range;
mod regex_duplicate_alternative;
mod regex_duplicate_class_member;
mod regex_empty_group;
mod regex_empty_repeat;
mod regex_lazy_at_end;
mod regex_nested_quantifier;
mod regex_possessive_starves;
mod regex_redundant_group;
mod regex_redundant_quantifier;
mod regex_repeated_spaces;
mod regex_replace_literal;
mod regex_single_member_class;
mod regex_unicode_case_missing;
mod regex_unmatchable_anchor;
mod regex_unmatched_backreference;
mod regex_verbose_construct;
mod regex_without_canonical_equivalence;
mod reinvented_functional_interface;
mod reluctant_any_before_delimiter;
mod removal_member_call;
mod remove_in_ascending_loop;
mod remove_takes_index;
mod repeated_alternation_overflow;
mod repeated_loop_over_collection;
mod repeated_string;
mod repeated_test_shape;
mod request_parameters_populate_bean;
mod requested_session_id;
mod resource_open_on_return;
mod result_set_is_last;
mod return_fresh_local;
mod reused_stream;
mod reverse_index_loop;
mod reversed_copy;
mod roundabout_current_time;
mod same_value_assertion;
mod scale_sensitive_equals;
mod scheduled_pool_max_size;
mod security_debug_enabled;
mod seeded_secure_random;
mod self_assignment;
mod self_bulk_operation;
mod self_call_skips_proxy;
mod sensor_without_unregister;
mod serial_version_without_serializable;
mod serializable_field_not_serializable;
mod serializable_inner_class;
mod serializable_parent_without_no_arg;
mod servlet_instance_field;
mod session_attributes_never_cleared;
mod session_fixation_off;
mod setup_without_super;
mod several_calls_in_throws_check;
mod several_checked_exceptions;
mod several_loggers;
mod several_main_methods;
mod several_top_level_types;
mod shadowed_request_matcher;
mod shared_iterator_state;
mod shared_temp_file;
mod shared_unsafe_instance;
mod shift_range;
mod short_crypto_key;
mod sign_extended_byte;
mod signed_byte_read;
mod single_byte_stream_override;
mod single_line_text_block;
mod single_pass_loop;
mod single_use_random;
mod singleton_class;
mod size_compared_for_emptiness;
mod skipped_junit_test;
mod slash_run_comment;
mod sleep_in_test;
mod sleep_while_locked;
mod sorted_collection_of_incomparable;
mod split_assertion_chain;
mod split_metacharacter;
mod spring_app_default_package;
mod spring_handler_signature;
mod sql_built_from_strings;
mod stacked_case_labels;
mod statement_prepared_in_loop;
mod statements_on_one_line;
mod static_access_via_instance;
mod static_call_via_subclass;
mod static_member_annotation;
mod static_method_hides;
mod static_written_from_instance;
mod stray_semicolon;
mod stray_semicolon_body;
mod stream_chain_shortcut;
mod stream_for_each;
mod stream_of_primitive_array;
mod stream_peek;
mod string_copy_constructor;
mod string_identity;
mod string_to_string;
mod subclass_equals_ignores_fields;
mod substring_then_search;
pub(crate) mod support;
mod suppressed_warnings;
mod swallowed_interrupt;
mod swapped_arguments;
mod swapped_assign_operator;
mod swapped_expected_actual;
mod switch_as_expression;
mod switch_fallthrough;
mod switch_group_local_scope;
mod switch_shape;
mod synchronized_in_virtual_thread;
mod synchronized_read_object;
mod synchronous_lambda_invoke;
mod tab_indentation;
mod taint_flows;
mod template_escaping_off;
mod test_assertion_in_production;
mod test_class_without_tests;
mod test_code;
mod test_without_assertion;
mod text_block_in_expression;
mod this_escapes_constructor;
mod thread_as_runnable;
mod thread_group_use;
mod thread_in_enterprise_bean;
mod thread_local_subclass;
mod thread_run;
mod thread_without_task;
mod throw_in_finally;
mod todo_comment;
mod too_many_fields;
mod too_many_methods;
mod too_many_parameters;
mod too_many_returns;
mod transient_without_serialization;
mod truncated_random;
mod trust_all_certificates;
mod trust_all_packages;
mod try_fail_catch;
mod type_naming;
mod type_parameter_hides_outer;
mod type_parameter_naming;
mod typed_unnamed_variable;
mod unannotated_setup;
mod unbounded_archive_entries;
mod unchecked_optional_get;
mod unchecked_read_cast;
mod unclosed_jdbc_resource;
mod unclosed_resource;
mod unclosed_stream_in_chain;
mod unconditional_self_call;
mod undeclared_method_call;
mod undocumented_public_api;
mod unfinished_test_check;
mod unhardened_xml_parser;
mod unimplemented_abstract_method;
mod uninitialized_mocks;
mod unknown_group_name;
mod unknown_path_variable;
mod unknown_time_zone_id;
mod unlaunchable_main;
mod unlimited_upload_size;
mod unlock_outside_finally;
mod unordered_sorted_collection;
mod unproxied_annotation;
mod unsafe_lazy_init;
mod unsigned_jwt;
mod unstored_scoped_value;
mod unsupported_temporal_unit;
mod unsynchronized_getter;
mod unthrown_exception;
mod untyped_to_array_cast;
mod unused_catch_parameter;
mod unused_import;
mod unused_label;
mod unused_local;
mod unused_parameter;
mod unused_pattern_component;
mod unused_private_field;
mod unused_private_method;
mod unused_private_type;
mod unused_stream;
mod unused_test_rule;
mod unused_type_parameter;
mod upload_without_limits;
mod url_equality;
mod user_not_found_revealed;
mod utility_class_instance;
mod vacuous_element_assertion;
mod value_based_identity;
mod value_of_in_concatenation;
mod value_without_placeholder;
mod varargs_method;
mod variable_naming;
mod version_header;
mod virtual_thread_setting;
mod volatile_array_element_write;
mod volatile_compound;
mod wait_holding_two_locks;
mod wait_outside_loop;
mod weak_crypto_algorithm;
mod weak_password_encoder;
mod webview_file_access;
mod webview_javascript_enabled;
mod week_year_pattern;
mod weighted_complexity;
mod wildcard_import;
mod world_writable_file;
mod wrapped_repeated_annotation;
mod write_object_not_serializable;
mod wrong_loop_direction;
mod xml_comments_kept;
mod xml_rpc_extensions;
mod zero_core_threads;
mod zero_divisor;
mod zip_entry_path_traversal;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules = Vec::new();
    rules.extend(basics());
    rules.extend(exceptions_and_contracts());
    rules.extend(concurrency());
    rules.extend(collections_and_numbers());
    rules.extend(security());
    rules.extend(design());
    rules.extend(api_misuse());
    rules.extend(smells_and_conventions());
    rules.extend(idioms_and_smells());
    rules.extend(security_patterns());
    rules.extend(frameworks_and_tests());
    rules.extend(regular_expressions());
    rules.extend(local_bugs());
    rules.extend(data_flow());
    rules.extend(hierarchies());
    rules.extend(layout_and_files());
    rules.extend(modern_language());
    rules.extend(expressions_and_apis());
    rules.extend(declarations_and_contracts());
    rules.extend(class_structure());
    rules.extend(test_code_rules());
    rules.extend(platform_rules());
    rules.extend(time_regex_and_more());
    rules.extend(taint_flows::rules());
    rules.extend(across_calls::rules());
    rules.extend(typed());
    rules
}

/// The first rules of the pack: operands, conditions and common API mistakes.
fn basics() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(duplicate_condition::DuplicateCondition::new()),
        Box::new(identical_branches::IdenticalBranches::new()),
        Box::new(wrong_loop_direction::WrongLoopDirection::new()),
        Box::new(unthrown_exception::UnthrownException::new()),
        Box::new(swapped_assign_operator::SwappedAssignOperator::new()),
        Box::new(equals_unrelated_type::EqualsUnrelatedType::new()),
        Box::new(negative_size_check::NegativeSizeCheck::new()),
        Box::new(optional_null_comparison::OptionalNullComparison::new()),
        Box::new(equals_null::EqualsNull::new()),
        Box::new(array_equals::ArrayEquals::new()),
        Box::new(ignored_result::IgnoredResult::new()),
        Box::new(thread_run::ThreadRun::new()),
        Box::new(inexact_bigdecimal_literal::InexactBigdecimalLiteral::new()),
        Box::new(abs_of_hash::AbsOfHash::new()),
        Box::new(shift_range::ShiftRange::new()),
        Box::new(constant_overflow::ConstantOverflow::new()),
        Box::new(finally_jump::FinallyJump::new()),
        Box::new(format_arguments::FormatArguments::new()),
        Box::new(split_metacharacter::SplitMetacharacter::new()),
        Box::new(boxed_identity::BoxedIdentity::new()),
        Box::new(string_identity::StringIdentity::new()),
        Box::new(equals_without_hashcode::EqualsWithoutHashcode::new()),
        Box::new(swallowed_interrupt::SwallowedInterrupt::new()),
        Box::new(integer_division::IntegerDivision::new()),
        Box::new(array_to_string::ArrayToString::new()),
        Box::new(compare_to_constant::CompareToConstant::new()),
        Box::new(boxing_constructor::BoxingConstructor::new()),
        Box::new(nan_check::NanCheck::new()),
        Box::new(bool_literal_comparison::BoolLiteralComparison::new()),
        Box::new(diamond::Diamond::new()),
        Box::new(unclosed_resource::UnclosedResource::new()),
        Box::new(ignored_read_count::IgnoredReadCount::new()),
        Box::new(shared_iterator_state::SharedIteratorState::new()),
        Box::new(overwritten_entry::OverwrittenEntry::new()),
        Box::new(mismatched_lookup_type::MismatchedLookupType::new()),
        Box::new(record_array_component::RecordArrayComponent::new()),
        Box::new(null_from_compute::NullFromCompute::new()),
        Box::new(signed_byte_read::SignedByteRead::new()),
        Box::new(unchecked_read_cast::UncheckedReadCast::new()),
        Box::new(monitor_call_on_condition::MonitorCallOnCondition::new()),
        Box::new(unchecked_optional_get::UncheckedOptionalGet::new()),
        Box::new(equals_unchecked_cast::EqualsUncheckedCast::new()),
        Box::new(accessor_wrong_field::AccessorWrongField::new()),
        Box::new(octal_literal::OctalLiteral::new()),
        Box::new(early_thread_start::EarlyThreadStart::new()),
    ]
}

/// Smells, metrics, names, conventions and security patterns.
fn smells_and_conventions() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(csrf_disabled::CsrfDisabled::new()),
        Box::new(ldap_unsafe_options::LdapUnsafeOptions::new()),
        Box::new(shared_temp_file::SharedTempFile::new()),
        Box::new(cleartext_url::CleartextUrl::new()),
        Box::new(long_function::LongFunction::new()),
        Box::new(too_many_parameters::TooManyParameters::new()),
        Box::new(deep_nesting::DeepNesting::new()),
        Box::new(cyclomatic_complexity::CyclomaticComplexity::new()),
        Box::new(weighted_complexity::WeightedComplexity::new()),
        Box::new(long_condition::LongCondition::new()),
        Box::new(too_many_returns::TooManyReturns::new()),
        Box::new(long_file::LongFile::new()),
        Box::new(too_many_fields::TooManyFields::new()),
        Box::new(too_many_methods::TooManyMethods::new()),
        Box::new(long_lambda::LongLambda::new()),
        Box::new(long_anonymous_class::LongAnonymousClass::new()),
        Box::new(long_case_clause::LongCaseClause::new()),
        Box::new(class_fan_out::ClassFanOut::new()),
        Box::new(long_line::LongLine::new()),
        Box::new(nested_switch::NestedSwitch::new()),
        Box::new(nested_try::NestedTry::new()),
        Box::new(loop_exits::LoopExits::new()),
        Box::new(method_naming::MethodNaming::new()),
        Box::new(type_naming::TypeNaming::new()),
        Box::new(constant_naming::ConstantNaming::new()),
        Box::new(field_naming::FieldNaming::new()),
        Box::new(variable_naming::VariableNaming::new()),
        Box::new(type_parameter_naming::TypeParameterNaming::new()),
        Box::new(package_naming::PackageNaming::new()),
        Box::new(member_names_differ_by_case::MemberNamesDifferByCase::new()),
        Box::new(keyword_as_name::KeywordAsName::new()),
        Box::new(exception_name_mismatch::ExceptionNameMismatch::new()),
        Box::new(modifier_order::ModifierOrder::new()),
        Box::new(redundant_modifier::RedundantModifier::new()),
        Box::new(unused_import::UnusedImport::new()),
        Box::new(needless_import::NeedlessImport::new()),
        Box::new(wildcard_import::WildcardImport::new()),
        Box::new(internal_api_import::InternalApiImport::new()),
        Box::new(unused_private_field::UnusedPrivateField::new()),
        Box::new(unused_private_method::UnusedPrivateMethod::new()),
        Box::new(unused_private_type::UnusedPrivateType::new()),
        Box::new(unused_local::UnusedLocal::new()),
        Box::new(unused_parameter::UnusedParameter::new()),
        Box::new(unused_label::UnusedLabel::new()),
        Box::new(empty_method::EmptyMethod::new()),
        Box::new(stray_semicolon::StraySemicolon::new()),
        Box::new(bare_block::BareBlock::new()),
        Box::new(missing_braces::MissingBraces::new()),
        Box::new(negated_equality::NegatedEquality::new()),
        Box::new(boolean_return_if::BooleanReturnIf::new()),
        Box::new(return_fresh_local::ReturnFreshLocal::new()),
        Box::new(string_to_string::StringToString::new()),
        Box::new(concat_in_append::ConcatInAppend::new()),
        Box::new(legacy_synchronized_class::LegacySynchronizedClass::new()),
        Box::new(process_exit::ProcessExit::new()),
        Box::new(explicit_gc::ExplicitGc::new()),
        Box::new(console_output::ConsoleOutput::new()),
        Box::new(magic_number::MagicNumber::new()),
        Box::new(repeated_string::RepeatedString::new()),
        Box::new(hardcoded_ip::HardcodedIp::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(commented_out_code::CommentedOutCode::new()),
        Box::new(float_counter::FloatCounter::new()),
        Box::new(loop_inequality::LoopInequality::new()),
        Box::new(for_as_while::ForAsWhile::new()),
        Box::new(lambda_return_block::LambdaReturnBlock::new()),
        Box::new(lambda_param_parens::LambdaParamParens::new()),
        Box::new(class_literal_is_instance::ClassLiteralIsInstance::new()),
        Box::new(null_check_before_instanceof::NullCheckBeforeInstanceof::new()),
        Box::new(regex_replace_literal::RegexReplaceLiteral::new()),
        Box::new(raw_type::RawType::new()),
        Box::new(optional_parameter::OptionalParameter::new()),
        Box::new(constant_interface::ConstantInterface::new()),
        Box::new(raw_empty_collection::RawEmptyCollection::new()),
        Box::new(default_value_initializer::DefaultValueInitializer::new()),
    ]
}
/// Exceptions and the contracts of `Object` methods.
fn exceptions_and_contracts() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(catch_throwable::CatchThrowable::new()),
        Box::new(empty_catch::EmptyCatch::new()),
        Box::new(catch_null_pointer::CatchNullPointer::new()),
        Box::new(lost_exception_cause::LostExceptionCause::new()),
        Box::new(throw_in_finally::ThrowInFinally::new()),
        Box::new(print_stack_trace::PrintStackTrace::new()),
        Box::new(broad_throw::BroadThrow::new()),
        Box::new(generic_throws::GenericThrows::new()),
        Box::new(catch_rethrow::CatchRethrow::new()),
        Box::new(equals_overload::EqualsOverload::new()),
        Box::new(hashcode_without_equals::HashcodeWithoutEquals::new()),
        Box::new(misspelled_object_method::MisspelledObjectMethod::new()),
        Box::new(finalize_override::FinalizeOverride::new()),
        Box::new(finalize_without_super::FinalizeWithoutSuper::new()),
        Box::new(finalize_call::FinalizeCall::new()),
        Box::new(clone_without_super::CloneWithoutSuper::new()),
        Box::new(null_from_to_string::NullFromToString::new()),
        Box::new(has_next_calls_next::HasNextCallsNext::new()),
        Box::new(char_as_capacity::CharAsCapacity::new()),
    ]
}
/// Locks, monitors and threads.
fn concurrency() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(lock_on_value::LockOnValue::new()),
        Box::new(lock_on_get_class::LockOnGetClass::new()),
        Box::new(lock_on_lock_object::LockOnLockObject::new()),
        Box::new(unsafe_lazy_init::UnsafeLazyInit::new()),
        Box::new(wait_outside_loop::WaitOutsideLoop::new()),
        Box::new(monitor_without_lock::MonitorWithoutLock::new()),
        Box::new(notify_one::NotifyOne::new()),
        Box::new(sleep_while_locked::SleepWhileLocked::new()),
        Box::new(volatile_compound::VolatileCompound::new()),
        Box::new(monitor_on_thread::MonitorOnThread::new()),
        Box::new(shared_unsafe_instance::SharedUnsafeInstance::new()),
        Box::new(unlock_outside_finally::UnlockOutsideFinally::new()),
        Box::new(thread_without_task::ThreadWithoutTask::new()),
        Box::new(zero_core_threads::ZeroCoreThreads::new()),
        Box::new(atomic_equals::AtomicEquals::new()),
        Box::new(lazy_field_published_early::LazyFieldPublishedEarly::new()),
        Box::new(volatile_array_element_write::VolatileArrayElementWrite::new()),
    ]
}
/// Collections, numbers, streams and loops.
fn collections_and_numbers() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(self_bulk_operation::SelfBulkOperation::new()),
        Box::new(untyped_to_array_cast::UntypedToArrayCast::new()),
        Box::new(primitive_array_as_list::PrimitiveArrayAsList::new()),
        Box::new(modified_while_iterating::ModifiedWhileIterating::new()),
        Box::new(truncated_random::TruncatedRandom::new()),
        Box::new(single_use_random::SingleUseRandom::new()),
        Box::new(float_equality::FloatEquality::new()),
        Box::new(odd_remainder::OddRemainder::new()),
        Box::new(week_year_pattern::WeekYearPattern::new()),
        Box::new(compare_min_value::CompareMinValue::new()),
        Box::new(compare_subtraction::CompareSubtraction::new()),
        Box::new(scale_sensitive_equals::ScaleSensitiveEquals::new()),
        Box::new(inverted_clamp::InvertedClamp::new()),
        Box::new(int_bits_to_double::IntBitsToDouble::new()),
        Box::new(overwritten_increment::OverwrittenIncrement::new()),
        Box::new(doubled_unary::DoubledUnary::new()),
        Box::new(assert_side_effect::AssertSideEffect::new()),
        Box::new(unused_stream::UnusedStream::new()),
        Box::new(single_pass_loop::SinglePassLoop::new()),
        Box::new(impossible_mask::ImpossibleMask::new()),
        Box::new(duplicate_factory_element::DuplicateFactoryElement::new()),
        Box::new(null_where_empty_expected::NullWhereEmptyExpected::new()),
        Box::new(class_name_comparison::ClassNameComparison::new()),
        Box::new(quadratic_string_building::QuadraticStringBuilding::new()),
        Box::new(key_set_lookup::KeySetLookup::new()),
    ]
}
/// Security patterns: injection, cryptography, certificates and permissions.
fn security() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(command_from_strings::CommandFromStrings::new()),
        Box::new(sql_built_from_strings::SqlBuiltFromStrings::new()),
        Box::new(weak_crypto_algorithm::WeakCryptoAlgorithm::new()),
        Box::new(predictable_secret::PredictableSecret::new()),
        Box::new(hardcoded_credential::HardcodedCredential::new()),
        Box::new(unhardened_xml_parser::UnhardenedXmlParser::new()),
        Box::new(trust_all_certificates::TrustAllCertificates::new()),
        Box::new(constant_iv::ConstantIv::new()),
        Box::new(short_crypto_key::ShortCryptoKey::new()),
        Box::new(world_writable_file::WorldWritableFile::new()),
        Box::new(any_origin_allowed::AnyOriginAllowed::new()),
        Box::new(seeded_secure_random::SeededSecureRandom::new()),
        Box::new(default_typing_enabled::DefaultTypingEnabled::new()),
        Box::new(native_deserialization::NativeDeserialization::new()),
        Box::new(reflective_class_load::ReflectiveClassLoad::new()),
        Box::new(accessibility_override::AccessibilityOverride::new()),
        Box::new(cookie_protection_off::CookieProtectionOff::new()),
    ]
}
/// Class design, serialization, `switch` and control flow.
fn design() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(ignored_serial_version::IgnoredSerialVersion::new()),
        Box::new(missing_serial_version::MissingSerialVersion::new()),
        Box::new(ignored_serialization_hook::IgnoredSerializationHook::new()),
        Box::new(externalizable_without_no_arg::ExternalizableWithoutNoArg::new()),
        Box::new(exposed_static_state::ExposedStaticState::new()),
        Box::new(instantiable_utility_class::InstantiableUtilityClass::new()),
        Box::new(overridable_call_in_constructor::OverridableCallInConstructor::new()),
        Box::new(mutable_enum_field::MutableEnumField::new()),
        Box::new(method_named_like_class::MethodNamedLikeClass::new()),
        Box::new(switch_fallthrough::SwitchFallthrough::new()),
        Box::new(switch_shape::SwitchShape::new()),
        Box::new(stray_semicolon_body::StraySemicolonBody::new()),
        Box::new(assignment_as_condition::AssignmentAsCondition::new()),
        Box::new(boolean_ternary::BooleanTernary::new()),
        Box::new(nested_conditional::NestedConditional::new()),
        Box::new(collapsible_if::CollapsibleIf::new()),
        Box::new(empty_block::EmptyBlock::new()),
    ]
}

/// Misused APIs, leaked resources and broken accessors.
fn api_misuse() -> Vec<Box<dyn Rule>> {
    vec![]
}

/// Bugs that show in one file: values out of range, loops, collections, streams, nulls and contracts.
fn local_bugs() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(zero_divisor::ZeroDivisor::new()),
        Box::new(unconditional_self_call::UnconditionalSelfCall::new()),
        Box::new(loop_condition_never_changes::LoopConditionNeverChanges::new()),
        Box::new(loop_never_entered::LoopNeverEntered::new()),
        Box::new(jdbc_index_zero::JdbcIndexZero::new()),
        Box::new(out_of_range_date_field::OutOfRangeDateField::new()),
        Box::new(unsupported_temporal_unit::UnsupportedTemporalUnit::new()),
        Box::new(duration_unit_mismatch::DurationUnitMismatch::new()),
        Box::new(arithmetic_comparator::ArithmeticComparator::new()),
        Box::new(identity_map_value_key::IdentityMapValueKey::new()),
        Box::new(mask_with_zero::MaskWithZero::new()),
        Box::new(equals_crossed_fields::EqualsCrossedFields::new()),
        Box::new(hash_field_not_in_equals::HashFieldNotInEquals::new()),
        Box::new(incomplete_copy_constructor::IncompleteCopyConstructor::new()),
        Box::new(unproxied_annotation::UnproxiedAnnotation::new()),
        Box::new(unknown_path_variable::UnknownPathVariable::new()),
        Box::new(append_object_stream::AppendObjectStream::new()),
        Box::new(out_of_range_comparison::OutOfRangeComparison::new()),
        Box::new(sign_extended_byte::SignExtendedByte::new()),
        Box::new(mixed_box_conditional::MixedBoxConditional::new()),
        Box::new(remove_in_ascending_loop::RemoveInAscendingLoop::new()),
        Box::new(immutable_collection_mutation::ImmutableCollectionMutation::new()),
        Box::new(reused_stream::ReusedStream::new()),
        Box::new(dereference_of_null::DereferenceOfNull::new()),
        Box::new(invisible_annotation_lookup::InvisibleAnnotationLookup::new()),
        Box::new(reassigned_lock_field::ReassignedLockField::new()),
        Box::new(protocol_violation::ProtocolViolation::new()),
        Box::new(lock_order_inversion::LockOrderInversion::new()),
    ]
}

/// Regular expressions: patterns that do not compile, never match, take exponential time or say things the long way.
fn regular_expressions() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(invalid_regex::InvalidRegex::new()),
        Box::new(regex_unmatched_backreference::RegexUnmatchedBackreference::new()),
        Box::new(regex_duplicate_alternative::RegexDuplicateAlternative::new()),
        Box::new(regex_anchor_binds_one_alternative::RegexAnchorBindsOneAlternative::new()),
        Box::new(regex_unmatchable_anchor::RegexUnmatchableAnchor::new()),
        Box::new(regex_possessive_starves::RegexPossessiveStarves::new()),
        Box::new(regex_contradictory_lookahead::RegexContradictoryLookahead::new()),
        Box::new(regex_nested_quantifier::RegexNestedQuantifier::new()),
        Box::new(regex_backtracking::RegexExponentialBacktracking::new()),
        Box::new(regex_backtracking::RegexPolynomialBacktracking::new()),
        Box::new(regex_backtracking::RegexBacktrackingOnInput::new()),
        Box::new(regex_empty_repeat::RegexEmptyRepeat::new()),
        Box::new(regex_duplicate_class_member::RegexDuplicateClassMember::new()),
        Box::new(regex_single_member_class::RegexSingleMemberClass::new()),
        Box::new(regex_empty_group::RegexEmptyGroup::new()),
        Box::new(regex_repeated_spaces::RegexRepeatedSpaces::new()),
        Box::new(regex_redundant_quantifier::RegexRedundantQuantifier::new()),
        Box::new(regex_char_alternation::RegexCharAlternation::new()),
        Box::new(regex_redundant_group::RegexRedundantGroup::new()),
        Box::new(regex_lazy_at_end::RegexLazyAtEnd::new()),
        Box::new(regex_unicode_case_missing::RegexUnicodeCaseMissing::new()),
    ]
}

/// Framework and test code: Spring, JPA and `JUnit` annotations, concurrency contracts and API results.
fn frameworks_and_tests() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(spring_handler_signature::SpringHandlerSignature::new()),
        Box::new(cache_put_and_cacheable::CachePutAndCacheable::new()),
        Box::new(static_member_annotation::StaticMemberAnnotation::new()),
        Box::new(final_proxied_class::FinalProxiedClass::new()),
        Box::new(same_value_assertion::SameValueAssertion::new()),
        Box::new(unfinished_test_check::UnfinishedTestCheck::new()),
        Box::new(assertion_type_mismatch::AssertionTypeMismatch::new()),
        Box::new(ignored_status_result::IgnoredStatusResult::new()),
        Box::new(iterator_next_without_end::IteratorNextWithoutEnd::new()),
        Box::new(servlet_instance_field::ServletInstanceField::new()),
        Box::new(wait_holding_two_locks::WaitHoldingTwoLocks::new()),
        Box::new(unsynchronized_getter::UnsynchronizedGetter::new()),
        Box::new(value_based_identity::ValueBasedIdentity::new()),
        Box::new(serializable_inner_class::SerializableInnerClass::new()),
        Box::new(compare_to_overload::CompareToOverload::new()),
        Box::new(finalizers_on_exit::FinalizersOnExit::new()),
        Box::new(finalize_overload::FinalizeOverload::new()),
        Box::new(scheduled_pool_max_size::ScheduledPoolMaxSize::new()),
        Box::new(fresh_get_instance::FreshGetInstance::new()),
        Box::new(null_into_non_null::NullIntoNonNull::new()),
        Box::new(competing_test_annotations::CompetingTestAnnotations::new()),
        Box::new(skipped_junit_test::SkippedJunitTest::new()),
        Box::new(duplicate_lifecycle_method::DuplicateLifecycleMethod::new()),
        Box::new(nested_test_class_unmarked::NestedTestClassUnmarked::new()),
        Box::new(spring_app_default_package::SpringAppDefaultPackage::new()),
        Box::new(double_brace_initialization::DoubleBraceInitialization::new()),
        Box::new(int_product_widened::IntProductWidened::new()),
        Box::new(thread_as_runnable::ThreadAsRunnable::new()),
        Box::new(index_of_positive::IndexOfPositive::new()),
        Box::new(many_autowired_constructors::ManyAutowiredConstructors::new()),
        Box::new(actuator_open_to_all::ActuatorOpenToAll::new()),
        Box::new(bean_method_called_directly::BeanMethodCalledDirectly::new()),
        Box::new(bean_without_usable_constructor::BeanWithoutUsableConstructor::new()),
        Box::new(eager_collection_fetch::EagerCollectionFetch::new()),
        Box::new(entity_without_no_arg_constructor::EntityWithoutNoArgConstructor::new()),
        Box::new(field_injection::FieldInjection::new()),
        Box::new(generated_id_equality::GeneratedIdEquality::new()),
        Box::new(injected_field_in_constructor::InjectedFieldInConstructor::new()),
        Box::new(lifecycle_of_other_junit::LifecycleOfOtherJunit::new()),
        Box::new(optional_primitive_parameter::OptionalPrimitiveParameter::new()),
        Box::new(self_call_skips_proxy::SelfCallSkipsProxy::new()),
        Box::new(session_attributes_never_cleared::SessionAttributesNeverCleared::new()),
        Box::new(value_without_placeholder::ValueWithoutPlaceholder::new()),
        Box::new(query_in_loop::QueryInLoop::new()),
        Box::new(lifecycle_method_shape::LifecycleMethodShape::new()),
        Box::new(checked_exception_commits::CheckedExceptionCommits::new()),
        Box::new(duplicate_bean_name::DuplicateBeanName::new()),
        Box::new(broken_method_source::BrokenMethodSource::new()),
    ]
}

/// Security patterns that syntax and names show: deserialization, `WebViews`, passwords, paths and tokens.
fn security_patterns() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(trust_all_packages::TrustAllPackages::new()),
        Box::new(xml_rpc_extensions::XmlRpcExtensions::new()),
        Box::new(webview_file_access::WebviewFileAccess::new()),
        Box::new(webview_javascript_enabled::WebviewJavascriptEnabled::new()),
        Box::new(javascript_interface::JavascriptInterface::new()),
        Box::new(security_debug_enabled::SecurityDebugEnabled::new()),
        Box::new(empty_database_password::EmptyDatabasePassword::new()),
        Box::new(weak_password_encoder::WeakPasswordEncoder::new()),
        Box::new(command_path_lookup::CommandPathLookup::new()),
        Box::new(insecure_xml_signature::InsecureXmlSignature::new()),
        Box::new(external_storage::ExternalStorage::new()),
        Box::new(public_temp_path::PublicTempPath::new()),
        Box::new(unsigned_jwt::UnsignedJwt::new()),
        Box::new(any_http_method_mapping::AnyHttpMethodMapping::new()),
        Box::new(constant_salt::ConstantSalt::new()),
        Box::new(session_fixation_off::SessionFixationOff::new()),
        Box::new(requested_session_id::RequestedSessionId::new()),
        Box::new(basic_auth_header::BasicAuthHeader::new()),
    ]
}

/// Smells and idioms: simpler forms, needless work, logging, declarations and inheritance.
fn idioms_and_smells() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(size_compared_for_emptiness::SizeComparedForEmptiness::new()),
        Box::new(needless_boxing::NeedlessBoxing::new()),
        Box::new(default_charset::DefaultCharset::new()),
        Box::new(jdbc_driver_load::JdbcDriverLoad::new()),
        Box::new(eager_log_message::EagerLogMessage::new()),
        Box::new(logger_of_other_class::LoggerOfOtherClass::new()),
        Box::new(log_and_rethrow::LogAndRethrow::new()),
        Box::new(redundant_jump::RedundantJump::new()),
        Box::new(if_after_closing_brace::IfAfterClosingBrace::new()),
        Box::new(dangling_else::DanglingElse::new()),
        Box::new(nested_assignment::NestedAssignment::new()),
        Box::new(non_short_circuit_logic::NonShortCircuitLogic::new()),
        Box::new(no_op_arithmetic::NoOpArithmetic::new()),
        Box::new(pass_through_override::PassThroughOverride::new()),
        Box::new(static_written_from_instance::StaticWrittenFromInstance::new()),
        Box::new(url_equality::UrlEquality::new()),
        Box::new(instance_initializer::InstanceInitializer::new()),
        Box::new(c_style_array::CStyleArray::new()),
        Box::new(multiple_declarators::MultipleDeclarators::new()),
        Box::new(lowercase_literal_suffix::LowercaseLiteralSuffix::new()),
        Box::new(empty_class::EmptyClass::new()),
        Box::new(labeled_statement::LabeledStatement::new()),
        Box::new(public_instance_field::PublicInstanceField::new()),
        Box::new(else_if_without_else::ElseIfWithoutElse::new()),
        Box::new(negated_ternary_condition::NegatedTernaryCondition::new()),
        Box::new(empty_string_conversion::EmptyStringConversion::new()),
        Box::new(float_literal_cast::FloatLiteralCast::new()),
        Box::new(explicit_array_initializer::ExplicitArrayInitializer::new()),
        Box::new(legacy_date_api::LegacyDateApi::new()),
        Box::new(suppressed_warnings::SuppressedWarnings::new()),
        Box::new(thread_group_use::ThreadGroupUse::new()),
        Box::new(delete_on_exit::DeleteOnExit::new()),
        Box::new(error_subclass::ErrorSubclass::new()),
        Box::new(caught_monitor_state::CaughtMonitorState::new()),
        Box::new(instanceof_on_caught::InstanceofOnCaught::new()),
        Box::new(private_read_resolve::PrivateReadResolve::new()),
        Box::new(public_finalize::PublicFinalize::new()),
        Box::new(finalize_clears_fields::FinalizeClearsFields::new()),
        Box::new(transient_without_serialization::TransientWithoutSerialization::new()),
        Box::new(cloneable_without_clone::CloneableWithoutClone::new()),
        Box::new(synchronized_read_object::SynchronizedReadObject::new()),
        Box::new(mergeable_catches::MergeableCatches::new()),
        Box::new(close_in_resource_block::CloseInResourceBlock::new()),
        Box::new(class_of_new_instance::ClassOfNewInstance::new()),
        Box::new(case_folded_comparison::CaseFoldedComparison::new()),
        Box::new(string_copy_constructor::StringCopyConstructor::new()),
        Box::new(manual_array_copy::ManualArrayCopy::new()),
        Box::new(statement_prepared_in_loop::StatementPreparedInLoop::new()),
        Box::new(local_hides_field::LocalHidesField::new()),
        Box::new(unused_type_parameter::UnusedTypeParameter::new()),
        Box::new(type_parameter_hides_outer::TypeParameterHidesOuter::new()),
        Box::new(missing_override_annotation::MissingOverrideAnnotation::new()),
        Box::new(stream_for_each::StreamForEach::new()),
        Box::new(optional_of_collection::OptionalOfCollection::new()),
        Box::new(approximate_math_constant::ApproximateMathConstant::new()),
        Box::new(redundant_throws::RedundantThrows::new()),
    ]
}

/// Rules on the paths through a method, from its lowering to the shared IR.
fn data_flow() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(dead_store::DeadStore::new()),
        Box::new(loop_value_never_read::LoopValueNeverRead::new()),
        Box::new(parameter_overwritten::ParameterOverwritten::new()),
        Box::new(constant_condition::ConstantCondition::new()),
        Box::new(condition_already_decided::ConditionAlreadyDecided::new()),
        Box::new(null_check_after_dereference::NullCheckAfterDereference::new()),
        Box::new(nullable_dereference::NullableDereference::new()),
        Box::new(lock_held_on_return::LockHeldOnReturn::new()),
        Box::new(resource_open_on_return::ResourceOpenOnReturn::new()),
        Box::new(unclosed_stream_in_chain::UnclosedStreamInChain::new()),
        Box::new(unclosed_jdbc_resource::UnclosedJdbcResource::new()),
        Box::new(compared_with_nan::ComparedWithNan::new()),
        Box::new(format_conversion_mismatch::FormatConversionMismatch::new()),
        Box::new(default_password_encoder_user::DefaultPasswordEncoderUser::new()),
        Box::new(float_assertion_without_delta::FloatAssertionWithoutDelta::new()),
        Box::new(zip_entry_path_traversal::ZipEntryPathTraversal::new()),
        Box::new(jwt_without_verification::JwtWithoutVerification::new()),
        Box::new(jwt_secret_in_code::JwtSecretInCode::new()),
        Box::new(request_parameters_populate_bean::RequestParametersPopulateBean::new()),
        Box::new(upload_without_limits::UploadWithoutLimits::new()),
    ]
}

/// Rules of the second phase: class hierarchies and calls across files.
fn hierarchies() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(unimplemented_abstract_method::UnimplementedAbstractMethod::new()),
        Box::new(undeclared_method_call::UndeclaredMethodCall::new()),
        Box::new(override_without_supermethod::OverrideWithoutSupermethod::new()),
        Box::new(override_weaker_access::OverrideWeakerAccess::new()),
        Box::new(equals_without_hashcode_in_hierarchy::EqualsWithoutHashcodeInHierarchy::new()),
        Box::new(clone_without_cloneable::CloneWithoutCloneable::new()),
        Box::new(field_hides_inherited_field::FieldHidesInheritedField::new()),
    ]
}

/// Layout and source files: indentation, braces, line breaks, literals as written, packages and imports.
fn layout_and_files() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(tab_indentation::TabIndentation::new()),
        Box::new(missing_final_newline::MissingFinalNewline::new()),
        Box::new(statements_on_one_line::StatementsOnOneLine::new()),
        Box::new(end_of_line_comment::EndOfLineComment::new()),
        Box::new(brace_position::BracePosition::new()),
        Box::new(keyword_after_brace::KeywordAfterBrace::new()),
        Box::new(closing_brace_after_code::ClosingBraceAfterCode::new()),
        Box::new(redundant_parentheses::RedundantParentheses::new()),
        Box::new(inconsistent_indentation::InconsistentIndentation::new()),
        Box::new(misleading_indentation::MisleadingIndentation::new()),
        Box::new(slash_run_comment::SlashRunComment::new()),
        Box::new(escaped_printable_char::EscapedPrintableChar::new()),
        Box::new(invisible_char_in_literal::InvisibleCharInLiteral::new()),
        Box::new(octal_escape_before_digit::OctalEscapeBeforeDigit::new()),
        Box::new(long_number_without_separators::LongNumberWithoutSeparators::new()),
        Box::new(irregular_digit_groups::IrregularDigitGroups::new()),
        Box::new(default_package::DefaultPackage::new()),
        Box::new(missing_license_header::MissingLicenseHeader::new()),
        Box::new(package_path_mismatch::PackagePathMismatch::new()),
        Box::new(empty_source_file::EmptySourceFile::new()),
        Box::new(import_kind_order::ImportKindOrder::new()),
        Box::new(many_static_imports::ManyStaticImports::new()),
        Box::new(several_top_level_types::SeveralTopLevelTypes::new()),
        Box::new(qualified_type_name::QualifiedTypeName::new()),
    ]
}

/// Newer language features and APIs: patterns, records, sealed types, switch, text blocks, scoped values and virtual threads.
fn modern_language() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(instanceof_then_cast::InstanceofThenCast::new()),
        Box::new(single_line_text_block::SingleLineTextBlock::new()),
        Box::new(needless_text_block_escape::NeedlessTextBlockEscape::new()),
        Box::new(mixed_text_block_indent::MixedTextBlockIndent::new()),
        Box::new(text_block_in_expression::TextBlockInExpression::new()),
        Box::new(concatenated_lines::ConcatenatedLines::new()),
        Box::new(collect_to_list::CollectToList::new()),
        Box::new(data_class_as_record::DataClassAsRecord::new()),
        Box::new(stacked_case_labels::StackedCaseLabels::new()),
        Box::new(inferable_local_type::InferableLocalType::new()),
        Box::new(arrow_case_block::ArrowCaseBlock::new()),
        Box::new(redundant_record_member::RedundantRecordMember::new()),
        Box::new(record_serial_version::RecordSerialVersion::new()),
        Box::new(ignored_record_serialization_member::IgnoredRecordSerializationMember::new()),
        Box::new(accessor_before_assignment::AccessorBeforeAssignment::new()),
        Box::new(record_field_reflection::RecordFieldReflection::new()),
        Box::new(switch_as_expression::SwitchAsExpression::new()),
        Box::new(if_chain_as_switch::IfChainAsSwitch::new()),
        Box::new(lone_if_in_pattern_case::LoneIfInPatternCase::new()),
        Box::new(record_pattern_candidate::RecordPatternCandidate::new()),
        Box::new(unused_pattern_component::UnusedPatternComponent::new()),
        Box::new(typed_unnamed_variable::TypedUnnamedVariable::new()),
        Box::new(unused_catch_parameter::UnusedCatchParameter::new()),
        Box::new(markdown_doc_with_html::MarkdownDocWithHtml::new()),
        Box::new(explicit_default_gatherer_part::ExplicitDefaultGathererPart::new()),
        Box::new(method_body_builder::MethodBodyBuilder::new()),
        Box::new(unstored_scoped_value::UnstoredScopedValue::new()),
        Box::new(discarded_scoped_binding::DiscardedScopedBinding::new()),
        Box::new(virtual_thread_setting::VirtualThreadSetting::new()),
        Box::new(synchronized_in_virtual_thread::SynchronizedInVirtualThread::new()),
        Box::new(several_main_methods::SeveralMainMethods::new()),
        Box::new(console_reader_boilerplate::ConsoleReaderBoilerplate::new()),
        Box::new(prompt_then_readln::PromptThenReadln::new()),
        Box::new(logic_before_super_call::LogicBeforeSuperCall::new()),
        Box::new(manual_clamp::ManualClamp::new()),
        Box::new(reversed_copy::ReversedCopy::new()),
        Box::new(reverse_index_loop::ReverseIndexLoop::new()),
        Box::new(unordered_sorted_collection::UnorderedSortedCollection::new()),
        Box::new(thread_local_subclass::ThreadLocalSubclass::new()),
        Box::new(anonymous_functional_class::AnonymousFunctionalClass::new()),
        Box::new(lambda_as_method_ref::LambdaAsMethodRef::new()),
    ]
}

/// Expressions and library calls written the long or risky way: casts, increments, formats, streams and collections.
fn expressions_and_apis() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(increment_in_expression::IncrementInExpression::new()),
        Box::new(continue_statement::ContinueStatement::new()),
        Box::new(conditional_operator::ConditionalOperator::new()),
        Box::new(redundant_cast::RedundantCast::new()),
        Box::new(random_double_to_int::RandomDoubleToInt::new()),
        Box::new(for_each_add::ForEachAdd::new()),
        Box::new(result_set_is_last::ResultSetIsLast::new()),
        Box::new(linear_collection_access::LinearCollectionAccess::new()),
        Box::new(literal_in_assertion::LiteralInAssertion::new()),
        Box::new(commons_date_truncate::CommonsDateTruncate::new()),
        Box::new(format_newline_escape::FormatNewlineEscape::new()),
        Box::new(stream_of_primitive_array::StreamOfPrimitiveArray::new()),
        Box::new(file_existence_check::FileExistenceCheck::new()),
        Box::new(stream_peek::StreamPeek::new()),
        Box::new(assert_on_parameter::AssertOnParameter::new()),
        Box::new(hex_byte_without_padding::HexByteWithoutPadding::new()),
        Box::new(capacity_from_key::CapacityFromKey::new()),
        Box::new(format_without_arguments::FormatWithoutArguments::new()),
        Box::new(format_passed_to_formatter::FormatPassedToFormatter::new()),
        Box::new(collections_sort::CollectionsSort::new()),
        Box::new(needless_qualified_this::NeedlessQualifiedThis::new()),
        Box::new(mixed_operator_precedence::MixedOperatorPrecedence::new()),
        Box::new(varargs_method::VarargsMethod::new()),
        Box::new(hardcoded_path::HardcodedPath::new()),
        Box::new(literal_last_in_equals::LiteralLastInEquals::new()),
        Box::new(value_of_in_concatenation::ValueOfInConcatenation::new()),
        Box::new(several_checked_exceptions::SeveralCheckedExceptions::new()),
        Box::new(instance_constant_field::InstanceConstantField::new()),
    ]
}

/// Declarations, members and contracts: fields, constructors, parameters, enums, exceptions and charsets.
fn declarations_and_contracts() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(label_in_switch::LabelInSwitch::new()),
        Box::new(fields_without_constructor::FieldsWithoutConstructor::new()),
        Box::new(logger_declaration::LoggerDeclaration::new()),
        Box::new(locale_free_case_change::LocaleFreeCaseChange::new()),
        Box::new(boolean_selector_parameter::BooleanSelectorParameter::new()),
        Box::new(utility_class_instance::UtilityClassInstance::new()),
        Box::new(main_throws::MainThrows::new()),
        Box::new(protected_in_final_class::ProtectedInFinalClass::new()),
        Box::new(float_math_into_double::FloatMathIntoDouble::new()),
        Box::new(predictable_string_operation::PredictableStringOperation::new()),
        Box::new(static_access_via_instance::StaticAccessViaInstance::new()),
        Box::new(swapped_arguments::SwappedArguments::new()),
        Box::new(method_returns_constant::MethodReturnsConstant::new()),
        Box::new(array_for_varargs::ArrayForVarargs::new()),
        Box::new(stream_chain_shortcut::StreamChainShortcut::new()),
        Box::new(file_delete_status::FileDeleteStatus::new()),
        Box::new(redundant_collector::RedundantCollector::new()),
        Box::new(enum_compared_with_equals::EnumComparedWithEquals::new()),
        Box::new(substring_then_search::SubstringThenSearch::new()),
        Box::new(charset_by_name::CharsetByName::new()),
        Box::new(library_type_with_jdk_equivalent::LibraryTypeWithJdkEquivalent::new()),
        Box::new(loop_variable_wider_than_elements::LoopVariableWiderThanElements::new()),
        Box::new(serial_version_without_serializable::SerialVersionWithoutSerializable::new()),
        Box::new(final_type_bound::FinalTypeBound::new()),
        Box::new(redundant_subclass_catch::RedundantSubclassCatch::new()),
        Box::new(boxed_boolean_condition::BoxedBooleanCondition::new()),
        Box::new(null_varargs_argument::NullVarargsArgument::new()),
        Box::new(public_abstract_constructor::PublicAbstractConstructor::new()),
        Box::new(hash_capacity_from_size::HashCapacityFromSize::new()),
    ]
}

/// Class structure and declarations as a whole: documentation, nesting, constructors, deprecation and naming.
fn class_structure() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(undocumented_public_api::UndocumentedPublicApi::new()),
        Box::new(inner_class_could_be_static::InnerClassCouldBeStatic::new()),
        Box::new(extensible_without_public_constructor::ExtensibleWithoutPublicConstructor::new()),
        Box::new(redundant_abstract_method::RedundantAbstractMethod::new()),
        Box::new(lone_synchronized_write_object::LoneSynchronizedWriteObject::new()),
        Box::new(repeated_loop_over_collection::RepeatedLoopOverCollection::new()),
        Box::new(unlaunchable_main::UnlaunchableMain::new()),
        Box::new(default_annotation_argument::DefaultAnnotationArgument::new()),
        Box::new(this_escapes_constructor::ThisEscapesConstructor::new()),
        Box::new(private_method_for_inner_class::PrivateMethodForInnerClass::new()),
        Box::new(abstract_class_shape::AbstractClassShape::new()),
        Box::new(field_named_like_class::FieldNamedLikeClass::new()),
        Box::new(wrapped_repeated_annotation::WrappedRepeatedAnnotation::new()),
        Box::new(implicit_member_visibility::ImplicitMemberVisibility::new()),
        Box::new(singleton_class::SingletonClass::new()),
        Box::new(nullability_on_primitive::NullabilityOnPrimitive::new()),
        Box::new(member_order::MemberOrder::new()),
        Box::new(implementation_type_in_signature::ImplementationTypeInSignature::new()),
        Box::new(mutable_exception_field::MutableExceptionField::new()),
        Box::new(redundant_supertype::RedundantSupertype::new()),
        Box::new(enumeration_implementation::EnumerationImplementation::new()),
        Box::new(abstract_class_naming::AbstractClassNaming::new()),
        Box::new(deprecation_without_doc_tag::DeprecationWithoutDocTag::new()),
        Box::new(deprecated_declaration::DeprecatedDeclaration::new()),
        Box::new(deprecated_without_details::DeprecatedWithoutDetails::new()),
    ]
}

/// Test code: `JUnit`, `AssertJ`, Mockito and `TestNG` used in ways that check less than they seem to.
fn test_code_rules() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(assertion_caught_as_error::AssertionCaughtAsError::new()),
        Box::new(test_assertion_in_production::TestAssertionInProduction::new()),
        Box::new(try_fail_catch::TryFailCatch::new()),
        Box::new(swapped_expected_actual::SwappedExpectedActual::new()),
        Box::new(assertion_in_thread::AssertionInThread::new()),
        Box::new(test_class_without_tests::TestClassWithoutTests::new()),
        Box::new(setup_without_super::SetupWithoutSuper::new()),
        Box::new(disabled_test_without_reason::DisabledTestWithoutReason::new()),
        Box::new(assertion_without_message::AssertionWithoutMessage::new()),
        Box::new(test_without_assertion::TestWithoutAssertion::new()),
        Box::new(unused_test_rule::UnusedTestRule::new()),
        Box::new(sleep_in_test::SleepInTest::new()),
        Box::new(expected_exception_mixed::ExpectedExceptionMixed::new()),
        Box::new(expected_exception_attribute::ExpectedExceptionAttribute::new()),
        Box::new(several_calls_in_throws_check::SeveralCallsInThrowsCheck::new()),
        Box::new(generic_assertion_for_specific::GenericAssertionForSpecific::new()),
        Box::new(public_jupiter_test::PublicJupiterTest::new()),
        Box::new(junit4_test_import::Junit4TestImport::new()),
        Box::new(unannotated_setup::UnannotatedSetup::new()),
        Box::new(description_after_assertion::DescriptionAfterAssertion::new()),
        Box::new(assertj_dedicated_assertion::AssertjDedicatedAssertion::new()),
        Box::new(vacuous_element_assertion::VacuousElementAssertion::new()),
        Box::new(split_assertion_chain::SplitAssertionChain::new()),
        Box::new(bare_thrown_by::BareThrownBy::new()),
        Box::new(many_assertions_in_test::ManyAssertionsInTest::new()),
        Box::new(repeated_test_shape::RepeatedTestShape::new()),
        Box::new(random_test_data::RandomTestData::new()),
        Box::new(uninitialized_mocks::UninitializedMocks::new()),
        Box::new(redundant_eq_matchers::RedundantEqMatchers::new()),
        Box::new(mixed_argument_matchers::MixedArgumentMatchers::new()),
        Box::new(consumer_without_assertion::ConsumerWithoutAssertion::new()),
        Box::new(assert_statement_in_test::AssertStatementInTest::new()),
        Box::new(duplicate_data_provider::DuplicateDataProvider::new()),
        Box::new(invalid_data_provider_type::InvalidDataProviderType::new()),
        Box::new(javadoc_test_tag::JavadocTestTag::new()),
        Box::new(mock_field_without_annotation::MockFieldWithoutAnnotation::new()),
        Box::new(mock_inside_stubbing::MockInsideStubbing::new()),
        Box::new(qualified_mockito_call::QualifiedMockitoCall::new()),
        Box::new(clock_in_test::ClockInTest::new()),
        Box::new(legacy_assertions_in_jupiter::LegacyAssertionsInJupiter::new()),
    ]
}

/// Platform and framework code that syntax and imports show: Android, the AWS SDK, Spring Security, enterprise beans and JPA.
fn platform_rules() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(broadcast_without_permission::BroadcastWithoutPermission::new()),
        Box::new(receiver_without_permission::ReceiverWithoutPermission::new()),
        Box::new(keystore_key_without_authentication::KeystoreKeyWithoutAuthentication::new()),
        Box::new(biometric_without_crypto::BiometricWithoutCrypto::new()),
        Box::new(hardcoded_database_key::HardcodedDatabaseKey::new()),
        Box::new(persistent_device_identifier::PersistentDeviceIdentifier::new()),
        Box::new(exact_alarm::ExactAlarm::new()),
        Box::new(raw_location_updates::RawLocationUpdates::new()),
        Box::new(gyroscope_sensor::GyroscopeSensor::new()),
        Box::new(high_priority_bluetooth::HighPriorityBluetooth::new()),
        Box::new(high_frame_rate::HighFrameRate::new()),
        Box::new(sensor_without_unregister::SensorWithoutUnregister::new()),
        Box::new(aws_client_without_region::AwsClientWithoutRegion::new()),
        Box::new(aws_client_without_credentials::AwsClientWithoutCredentials::new()),
        Box::new(client_built_per_invocation::ClientBuiltPerInvocation::new()),
        Box::new(synchronous_lambda_invoke::SynchronousLambdaInvoke::new()),
        Box::new(hardcoded_region_name::HardcodedRegionName::new()),
        Box::new(long_term_aws_credentials::LongTermAwsCredentials::new()),
        Box::new(custom_crypto_algorithm::CustomCryptoAlgorithm::new()),
        Box::new(shadowed_request_matcher::ShadowedRequestMatcher::new()),
        Box::new(template_escaping_off::TemplateEscapingOff::new()),
        Box::new(xml_comments_kept::XmlCommentsKept::new()),
        Box::new(version_header::VersionHeader::new()),
        Box::new(unlimited_upload_size::UnlimitedUploadSize::new()),
        Box::new(user_not_found_revealed::UserNotFoundRevealed::new()),
        Box::new(always_granting_decision::AlwaysGrantingDecision::new()),
        Box::new(finalizer_attack_surface::FinalizerAttackSurface::new()),
        Box::new(unbounded_archive_entries::UnboundedArchiveEntries::new()),
        Box::new(thread_in_enterprise_bean::ThreadInEnterpriseBean::new()),
        Box::new(mixed_persistence_access::MixedPersistenceAccess::new()),
        Box::new(entity_as_request_body::EntityAsRequestBody::new()),
    ]
}

/// Time, regular expressions, metrics and smaller idioms.
fn time_regex_and_more() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(now_without_zone::NowWithoutZone::new()),
        Box::new(roundabout_current_time::RoundaboutCurrentTime::new()),
        Box::new(local_time_duration::LocalTimeDuration::new()),
        Box::new(unknown_time_zone_id::UnknownTimeZoneId::new()),
        Box::new(month_as_number::MonthAsNumber::new()),
        Box::new(float_compare_by_operators::FloatCompareByOperators::new()),
        Box::new(regex_control_escape_range::RegexControlEscapeRange::new()),
        Box::new(regex_verbose_construct::RegexVerboseConstruct::new()),
        Box::new(complex_regex::ComplexRegex::new()),
        Box::new(regex_without_canonical_equivalence::RegexWithoutCanonicalEquivalence::new()),
        Box::new(reluctant_any_before_delimiter::ReluctantAnyBeforeDelimiter::new()),
        Box::new(posix_class_without_unicode::PosixClassWithoutUnicode::new()),
        Box::new(grapheme_in_regex_class::GraphemeInRegexClass::new()),
        Box::new(repeated_alternation_overflow::RepeatedAlternationOverflow::new()),
        Box::new(unknown_group_name::UnknownGroupName::new()),
        Box::new(regex_compiled_in_loop::RegexCompiledInLoop::new()),
        Box::new(long_inner_class::LongInnerClass::new()),
        Box::new(brain_method::BrainMethod::new()),
        Box::new(switch_group_local_scope::SwitchGroupLocalScope::new()),
        Box::new(null_safe_equals_by_hand::NullSafeEqualsByHand::new()),
        Box::new(redundant_range_check::RedundantRangeCheck::new()),
        Box::new(narrowing_compound_assignment::NarrowingCompoundAssignment::new()),
        Box::new(loop_as_replace_all::LoopAsReplaceAll::new()),
        Box::new(loop_as_stream::LoopAsStream::new()),
        Box::new(conditional_common_call::ConditionalCommonCall::new()),
        Box::new(nested_field_hides_outer::NestedFieldHidesOuter::new()),
        Box::new(class_in_interface::ClassInInterface::new()),
        Box::new(hashed_enum_collection::HashedEnumCollection::new()),
        Box::new(clone_override::CloneOverride::new()),
        Box::new(map_check_then_put::MapCheckThenPut::new()),
        Box::new(several_loggers::SeveralLoggers::new()),
        Box::new(digest_in_field::DigestInField::new()),
        Box::new(instance_state_under_static_lock::InstanceStateUnderStaticLock::new()),
        Box::new(static_method_hides::StaticMethodHides::new()),
    ]
}

/// Rules of the second phase that type expressions and declarations across files.
fn typed() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(sorted_collection_of_incomparable::SortedCollectionOfIncomparable::new()),
        Box::new(hashed_key_without_hash_code::HashedKeyWithoutHashCode::new()),
        Box::new(lookup_of_unrelated_type::LookupOfUnrelatedType::new()),
        Box::new(remove_takes_index::RemoveTakesIndex::new()),
        Box::new(write_object_not_serializable::WriteObjectNotSerializable::new()),
        Box::new(serializable_field_not_serializable::SerializableFieldNotSerializable::new()),
        Box::new(serializable_parent_without_no_arg::SerializableParentWithoutNoArg::new()),
        Box::new(subclass_equals_ignores_fields::SubclassEqualsIgnoresFields::new()),
        Box::new(compare_to_without_equals::CompareToWithoutEquals::new()),
        Box::new(near_miss_override::NearMissOverride::new()),
        Box::new(override_drops_synchronized::OverrideDropsSynchronized::new()),
        Box::new(single_byte_stream_override::SingleByteStreamOverride::new()),
        Box::new(interface_repeated_from_supertype::InterfaceRepeatedFromSupertype::new()),
        Box::new(reinvented_functional_interface::ReinventedFunctionalInterface::new()),
        Box::new(static_call_via_subclass::StaticCallViaSubclass::new()),
        Box::new(ambiguous_inherited_call::AmbiguousInheritedCall::new()),
        Box::new(class_named_like_supertype::ClassNamedLikeSupertype::new()),
        Box::new(deep_inheritance::DeepInheritance::new()),
        Box::new(deprecated_member_call::DeprecatedMemberCall::new()),
        Box::new(removal_member_call::RemovalMemberCall::new()),
    ]
}

/// Metadata of a rule in the `tx0/java` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo::new("java", name, tier, level, tags, summary)
}
