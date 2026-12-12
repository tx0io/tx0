//! The rules of the JavaScript and TypeScript pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod accessor_recursion;
mod angle_bracket_assertion;
mod anonymous_default_export;
mod apply_for_spread;
mod arguments_object;
mod array_callback_return;
mod array_literal_candidate;
mod arrow_bind;
mod async_foreach_callback;
mod async_promise_executor;
mod async_without_await;
mod await_declared_non_promise;
mod await_in_loop;
mod await_plain_value;
mod backtick_string_without_placeholder;
mod bang_after_optional_chain;
mod bang_on_checked_null;
mod bare_block;
mod bitwise_logic;
mod blanket_lint_disable;
mod blocking_dialog;
mod bool_literal_comparison;
mod boolean_ternary;
mod boxed_primitive;
mod broken_cipher;
mod broken_hash_function;
mod builtin_prototype_change;
mod call_of_non_function;
mod call_with_same_this;
mod callback_over_holes;
mod callback_this;
mod calls;
mod case_scoped_declaration;
mod case_with_logical_operator;
mod cast_through_unknown;
mod chained_assignment;
mod cipher_without_iv;
mod class_naming;
mod cleartext_request;
mod closure_over_loop_variable;
mod collapsible_if;
mod comma_sequence;
mod comment_in_jsx_text;
mod comments;
mod compound_assignment_candidate;
mod concat_instead_of_template;
mod cond_assign;
mod conditional_hook_call;
mod console_call;
mod constant_binary_expression;
mod constructor_adds_nothing;
mod contradictory_range_test;
mod cookie_without_http_only;
mod cookie_without_secure;
mod cors_any_origin;
mod csp_unsafe_source;
mod date_for_timestamp;
mod declaration_reassign;
mod deep_function_nesting;
mod default_before_case;
mod default_parameter_before_required;
mod delete_variable;
mod derived_constructor_super;
mod digest_compared_with_equals;
mod discarded_new_value;
mod dotfiles_served;
mod duplicate_case;
mod duplicate_class_member;
mod duplicate_condition;
mod duplicate_key;
mod duplicate_parameter;
mod dynamic_scope_with;
mod element_content_conflict;
mod else_after_return;
mod else_if_without_else;
mod empty_block;
mod empty_catch;
mod empty_if_body;
mod empty_import_list;
mod empty_interface;
mod endless_loop;
mod enum_value_clash;
mod environment_specific_global;
mod eqeqeq;
mod eval_like_call;
mod explicit_any;
mod export_never_imported;
mod exported_api_any;
mod exported_let;
mod extra_call_arguments;
mod fallthrough;
mod filter_for_existence;
mod finally_jump;
mod for_as_while;
mod for_counter_changed_in_body;
mod foreach_result_used;
mod function_naming;
mod generator_without_yield;
mod getter_without_return;
mod global_assign;
mod global_number_function;
mod glued_quoted_strings;
mod hardcoded_credential;
mod hardcoded_ip_address;
mod hardcoded_jwt_secret;
mod hardcoded_session_secret;
mod has_own_property_call;
mod hostname_check_disabled;
mod html_string_sink;
mod identical_branches;
mod identical_operands;
mod import_cycle;
mod import_name_not_exported;
mod impossible_length_check;
mod index_as_key;
mod index_of_existence;
mod index_of_misuse;
mod inequality_or_always_true;
mod instance_replaced_by_return;
mod interface_constructor_method;
mod json_deep_clone;
mod jwt_none_algorithm;
mod label_on_non_loop;
mod leftover_debugger;
mod legacy_introspection;
mod legacy_module_keyword;
mod legacy_octal_escape;
mod legacy_octal_number;
mod legacy_ref_name;
mod let_annotation_repeats_literal;
mod line_continuation_string;
mod link_target_blank;
mod list_item_without_key;
mod literal_widening_assertion;
mod lonely_if_in_else;
mod loop_index_past_end;
mod loop_runs_once;
mod loop_update_mismatch;
mod loss_of_precision;
mod lost_increment;
mod map_then_flat;
mod math_pow_call;
mod membership_test_misuse;
mod message_origin_unchecked;
mod method_without_this;
mod min_max_ternary;
mod missing_braces;
mod namespace_declaration;
mod namespace_object_call;
mod naming;
mod nan_equality_test;
mod needless_fragment;
mod needless_non_null;
mod negated_equality_operand;
mod negated_if_with_else;
mod negative_zero_comparison;
mod nested_conditional_expression;
mod nesting_weighted_complexity;
mod new_non_constructor;
mod new_on_lowercase_name;
mod no_var;
mod node_builtin_without_protocol;
mod null_dereference_across_calls;
mod object_assign_copy;
mod object_constructor_call;
mod object_shorthand;
mod object_stringified;
mod optional_also_undefined;
mod optional_chain_candidate;
mod parameter_reassigned;
mod parse_int_radix;
mod parse_int_without_radix;
mod password_hashed_with_digest;
mod pattern_binds_nothing;
mod pattern_control_code;
mod pattern_space_run;
mod pointless_final_jump;
mod post_message_any_origin;
mod predictable_secret;
mod prefer_const;
mod private_key_literal;
mod promise_all_single;
mod promise_as_condition;
mod promise_executor_return;
mod promise_wrap_in_async;
mod quoted_member_access;
mod react_raw_html;
mod read_only_assign;
mod reduce_without_initial;
mod redundant_boolean_cast;
mod redundant_computed_key;
mod redundant_escape;
mod redundant_return_await;
mod regex_anchor_scope;
mod regex_backtracking;
mod regex_empty_branch;
mod regex_nested_repetition;
mod regex_never_matches;
mod regexp_bad_argument;
mod reject_with_non_error;
mod relational_chain;
mod rename_to_same_name;
mod repeated_collection_element;
mod repeated_jsx_attribute;
mod repeated_type_member;
mod require_in_module;
mod restricted_name_shadowed;
mod return_of_fresh_variable;
mod return_skips_catch;
mod reversed_equality_operands;
mod sanitizer_bypass;
mod script_url;
mod security_header_disabled;
mod self_assignment;
mod self_comparison_for_nan;
mod self_import;
mod set_lists_character_twice;
mod setter_value_discarded;
mod setter_without_getter;
mod shadowed_variable;
mod shape;
mod shell_command_string;
mod sort_without_comparator;
mod sparse_array;
mod state_write_without_render;
mod string_escapes;
mod substr_call;
mod swapped_assign_operator;
mod switch_without_default;
mod template_in_string;
mod template_in_template;
mod this_alias;
mod tiny_switch;
mod tls_verification_disabled;
mod todo_comment;
mod token_expiry_ignored;
mod token_without_expiry;
mod trim_left_right;
mod triple_slash_reference;
mod trivial_type_constraint;
mod ts_ignore_comment;
mod typeof_comparison;
mod typeof_on_declared_name;
mod unawaited_async_call;
mod unchecked_bang;
mod unchecked_optional_call;
mod undefined_initializer;
mod unexpected_multiline;
mod unreachable_code;
mod unread_private_member;
mod unrelated_declared_comparison;
mod unsafe_negation;
mod unsafe_optional_chaining;
mod unthrown_error;
mod unused_import;
mod unused_local;
mod use_before_declaration;
mod useless_catch;
mod useless_expression;
mod wrapper_type_annotation;
mod wrong_loop_direction;

// Maintainability, conventions and security patterns.
mod a11y;
mod angular;
mod boolean_return_if;
mod commented_out_code;
mod complex_condition;
mod cors_reflects_origin_with_credentials;
mod cyclomatic_complexity;
mod deep_nesting;
mod duplicate_import;
mod electron_unsafe_web_preferences;
mod identical_functions;
mod jwt_decoded_without_verify;
mod long_file;
mod long_function;
mod long_line;
mod mass_assignment_from_request_body;
mod merge_without_prototype_guard;
mod nested_switch;
mod next_image_any_host;
mod next_image_svg_without_csp;
mod password_in_token_payload;
mod react;
mod redirect_to_page_url_value;
mod regexp_from_request;
mod repeated_string_literal;
mod secret_in_public_env_variable;
mod session_cookie_without_secure;
mod sql_built_from_strings;
mod stack_trace_in_response;
mod state_mutated_in_place;
mod taint_flows;
mod testing;
mod too_many_cases;
mod too_many_members;
mod too_many_parameters;
mod too_many_returns;
mod var_redeclared;
mod variable_naming;
mod vue;
mod weak_key_size;
mod weak_password_hash_cost;
mod weak_tls_version;
mod world_writable_mode;
mod xml_external_entities;

// Frameworks, test libraries, accessibility and further patterns.
mod absolute_import_path;
mod access_key_attribute;
mod action_in_wait_for;
mod active_descendant_not_focusable;
mod admin_port_open_to_world;
mod alias_of_single_type;
mod alt_text_says_image;
mod alternatives_of_one_char;
mod api_without_authorization;
mod aria_on_hidden_element;
mod aria_value_mismatch;
mod arithmetic_on_non_number;
mod arrow_block_with_only_return;
mod arrow_option_uses_this;
mod asi_dependent_statement;
mod asks_device_permission;
mod assertion_compares_value_to_itself;
mod assertion_outside_test;
mod async_callback_in_throw_assertion;
mod async_computed;
mod async_describe_callback;
mod async_effect_callback;
mod awaited_sync_query;
mod axios_legacy_helper;
mod bare_program_name;
mod bitwise_truncation;
mod block_scoped_function_declaration;
mod body_left_empty;
mod boolean_flag_picks_branch;
mod bucket_allows_plain_http;
mod builtin_constructed_by_call;
mod button_without_type;
mod cdn_asset_without_hash;
mod children_prop;
mod class_style_vue_component;
mod click_without_key_handler;
mod code_after_done;
mod code_unit_string_method;
mod combined_assertion;
mod comment_after_code;
mod comparison_with_non_number;
mod comparison_wrapped_in_matcher;
mod component_data_object;
mod component_defined_in_render;
mod component_field_clash;
mod component_function_reads_this;
mod component_name_not_pascal_case;
mod computed_enum_member;
mod computed_with_side_effect;
mod consecutive_push_calls;
mod constructor_called_both_ways;
mod constructor_starts_async_work;
mod content_role_on_control;
mod continue_statement;
mod conversion_wrapped_in_arrow;
mod crowded_line;
mod data_attribute_via_get_attribute;
mod date_clone_through_timestamp;
mod debounce_recreated_each_render;
mod debug_error_handler;
mod degenerate_intersection;
mod delete_leaves_array_hole;
mod distracting_element;
mod done_callback_with_promise;
mod double_act_wrapping;
mod doubled_backslashes_in_string;
mod doubled_parentheses;
mod duplicate_test_table_row;
mod duplicate_test_title;
mod early_return_in_test;
mod effect_fetch_race;
mod effect_subscription_without_cleanup;
mod effect_updates_own_dependency;
mod effect_without_dependencies_sets_state;
mod emit_without_declaration;
mod empty_class;
mod empty_heading;
mod empty_lifecycle_hook;
mod empty_link;
mod empty_repetition;
mod empty_test_title;
mod enum_mixes_explicit_and_implicit;
mod error_without_message;
mod every_return_same_literal;
mod expect_without_matcher;
mod expected_value_first;
mod explicit_undefined_store;
mod file_reader_for_blob;
mod find_dom_node_call;
mod find_index_of_value;
mod fire_event_on_promise;
mod float_equality;
mod fluent_method_names_class;
mod focus_taken_on_load;
mod focusable_content_element;
mod focused_test;
mod for_in_over_array;
mod for_loop_equality_test;
mod forced_ui_action;
mod get_request_with_body;
mod global_regex_in_query;
mod handler_on_content_element;
mod handler_on_generic_element;
mod hidden_focusable_element;
mod hook_after_test;
mod hook_in_nested_callback;
mod hook_in_plain_function;
mod hover_handler_without_focus;
mod html_without_lang;
mod if_after_closing_brace;
mod img_without_alt;
mod inconsistent_return;
mod increment_inside_expression;
mod index_from_length;
mod input_public_name_differs;
mod inputs_metadata_property;
mod interactive_role_not_focusable;
mod interactive_role_on_content_element;
mod interface_with_only_call_signature;
mod interpolated_inline_snapshot;
mod invalid_button_type;
mod invisible_line_end_spaces;
mod is_mounted_call;
mod jquery_utility_call;
mod jsx_prop_new_function;
mod label_in_switch;
mod label_without_control;
mod labeled_statement;
mod large_request_body_limit;
mod lazy_quantifier_at_end;
mod legacy_browser_sql_store;
mod legacy_dom_insertion;
mod length_guard_before_some;
mod lifecycle_hook_in_service;
mod lifecycle_hook_without_interface;
mod link_used_as_button;
mod literal_asserted_as_itself;
mod literal_only_assertion;
mod lodash_native_equivalent;
mod loop_with_several_exits;
mod lowercase_tag_names_local_component;
mod manual_array_flatten;
mod match_used_as_boolean;
mod math_call_with_array;
mod memo_without_dependencies;
mod memoize_ignores_extra_arguments;
mod method_taken_from_literal;
mod misleading_indentation;
mod mnemonic_phrase_literal;
mod mock_call_not_at_top_level;
mod multi_code_point_in_class;
mod mutable_public_static_field;
mod mutating_method_result_assigned;
mod named_index_on_array;
mod namespace_import;
mod needless_spread;
mod negated_assertion_with_detail;
mod no_newline_at_end;
mod non_standalone_component;
mod nosql_operator_from_request;
mod nosql_where_built_from_strings;
mod nullish_ternary;
mod number_before_jsx_and;
mod number_literal_trailing_zeros;
mod object_without_fallback;
mod obsolete_node_call;
mod one_member_char_set;
mod output_on_prefix;
mod output_public_name_differs;
mod output_shadows_dom_event;
mod outputs_metadata_property;
mod oversized_test_timeout;
mod overwritten_element;
mod parameter_defaulted_in_body;
mod parse_int_as_callback;
mod pipe_missing_interface;
mod policy_allows_all_actions;
mod policy_on_all_resources;
mod policy_public_principal;
mod polyfill_import;
mod positive_tab_index;
mod prefix_test_by_hand;
mod prop_mutation;
mod property_copied_to_same_name;
mod property_escape_without_unicode_flag;
mod props_destructured_in_setup;
mod prototype_method_assignment;
mod proxy_forwards_client_ip;
mod public_storage_bucket;
mod public_temp_path;
mod publicly_accessible_resource;
mod pure_component_update_check;
mod query_presence_mismatch;
mod quiet_network_wait;
mod random_key;
mod react_api_gone_in_v19;
mod read_of_empty_collection;
mod readonly_candidate_field;
mod realm_sensitive_instanceof;
mod redundant_union_member;
mod ref_used_without_value;
mod ref_without_type;
mod regex_complexity;
mod regexp_constructor_with_literal;
mod remove_through_parent;
mod render_result_used;
mod render_without_return;
mod replace_with_global_regex;
mod replacement_group_missing;
mod required_prop_with_default;
mod role_instead_of_element;
mod role_missing_required_state;
mod role_repeats_implicit;
mod role_value_not_in_aria;
mod scattered_overloads;
mod scope_on_non_header_cell;
mod secret_logged;
mod session_before_static;
mod set_state_reads_state;
mod shallow_clone_nested_write;
mod skipped_test;
mod snapshot_in_wait_for;
mod spread_fallback_object;
mod state_set_during_render;
mod state_set_to_itself;
mod state_setter_naming;
mod state_write_in_updated_hook;
mod stateful_global_regex_test;
mod swapped_arguments;
mod tab_indentation;
mod template_autoescape_off;
mod template_compiled_from_variable;
mod test_checks_nothing;
mod test_sleeps_fixed_time;
mod test_table_without_rows;
mod thenable_object;
mod this_argument_ignored_by_arrow;
mod three_state_flag_parameter;
mod throw_assertion_without_error;
mod top_level_this;
mod trailing_undefined_argument;
mod type_guard_throws_plain_error;
mod ui_test_debug_call;
mod unawaited_async_assertion;
mod unawaited_find_query;
mod unawaited_user_event;
mod unencrypted_cloud_storage;
mod unencrypted_messaging;
mod unfiltered_for_in;
mod unindented_conditional_body;
mod unknown_aria_attribute;
mod unknown_autocomplete_token;
mod unsafe_referrer_policy;
mod unsafe_will_lifecycle;
mod unstable_context_value;
mod untitled_iframe;
mod untyped_props;
mod unused_component_method;
mod unused_trailing_parameter;
mod unversioned_bucket;
mod upload_without_size_limit;
mod uses_ternary;
mod var_escapes_block;
mod var_read_before_declared;
mod verbose_regex_quantifier;
mod video_without_captions;
mod void_discards_value;
mod vue_mixins_option;
mod vue_prop_type_as_string;
mod vue_raw_html;
mod wait_for_instead_of_find;
mod whole_library_import;
mod whole_object_fallback_argument;
mod wide_union_type;
mod write_only_collection;

/// Rules that would read a Vue single-file component wrongly: the template uses what the
/// script declares or imports, so a name the script does not use is not unused; and the
/// layout of the lines of the file, their length, tabs and trailing spaces, is mostly the
/// layout of the template and the styles.
const NOT_FOR_COMPONENTS: &[&str] = &[
    "unused-import",
    "unused-local",
    "long-line",
    "tab-indentation",
    "invisible-line-end-spaces",
    "no-newline-at-end",
];

/// The rules of the pack that run on the script blocks of Vue single-file components.
#[must_use]
pub(crate) fn for_components() -> Vec<Box<dyn Rule>> {
    let mut rules = all();
    rules.retain(|r| {
        let id = &r.info().id;
        !NOT_FOR_COMPONENTS.iter().any(|n| id.strip_prefix("tx0/ts:") == Some(n))
    });
    rules
}

/// Every rule of the pack.
#[must_use]
#[allow(clippy::too_many_lines, reason = "a list with one line per rule")]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules: Vec<Box<dyn Rule>> = vec![
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(unreachable_code::UnreachableCode::new()),
        Box::new(duplicate_case::DuplicateCase::new()),
        Box::new(duplicate_condition::DuplicateCondition::new()),
        Box::new(duplicate_key::DuplicateKey::new()),
        Box::new(duplicate_class_member::DuplicateClassMember::new()),
        Box::new(nan_equality_test::NanEqualityTest::new()),
        Box::new(typeof_comparison::TypeofComparison::new()),
        Box::new(negative_zero_comparison::NegativeZeroComparison::new()),
        Box::new(finally_jump::FinallyJump::new()),
        Box::new(unsafe_negation::UnsafeNegation::new()),
        Box::new(async_promise_executor::AsyncPromiseExecutor::new()),
        Box::new(loss_of_precision::LossOfPrecision::new()),
        Box::new(constant_binary_expression::ConstantBinaryExpression::new()),
        Box::new(identical_branches::IdenticalBranches::new()),
        Box::new(wrong_loop_direction::WrongLoopDirection::new()),
        Box::new(unthrown_error::UnthrownError::new()),
        Box::new(swapped_assign_operator::SwappedAssignOperator::new()),
        Box::new(new_non_constructor::NewNonConstructor::new()),
        Box::new(delete_variable::DeleteVariable::new()),
        Box::new(duplicate_parameter::DuplicateParameter::new()),
        Box::new(sparse_array::SparseArray::new()),
        Box::new(await_in_loop::AwaitInLoop::new()),
        Box::new(cond_assign::CondAssign::new()),
        Box::new(fallthrough::Fallthrough::new()),
        Box::new(array_callback_return::ArrayCallbackReturn::new()),
        Box::new(self_comparison_for_nan::SelfComparisonForNan::new()),
        Box::new(prefer_const::PreferConst::new()),
        Box::new(no_var::NoVar::new()),
        Box::new(eqeqeq::Eqeqeq::new()),
        Box::new(leftover_debugger::LeftoverDebugger::new()),
        Box::new(empty_block::EmptyBlock::new()),
        Box::new(empty_catch::EmptyCatch::new()),
        Box::new(dynamic_scope_with::DynamicScopeWith::new()),
        Box::new(useless_catch::UselessCatch::new()),
        Box::new(instance_replaced_by_return::InstanceReplacedByReturn::new()),
        Box::new(getter_without_return::GetterWithoutReturn::new()),
        Box::new(setter_value_discarded::SetterValueDiscarded::new()),
        Box::new(promise_executor_return::PromiseExecutorReturn::new()),
        Box::new(read_only_assign::ReadOnlyAssign::new()),
        Box::new(declaration_reassign::DeclarationReassign::new()),
        Box::new(global_assign::GlobalAssign::new()),
        Box::new(pattern_binds_nothing::PatternBindsNothing::new()),
        Box::new(unsafe_optional_chaining::UnsafeOptionalChaining::new()),
        Box::new(unexpected_multiline::UnexpectedMultiline::new()),
        Box::new(template_in_string::TemplateInString::new()),
        Box::new(useless_expression::UselessExpression::new()),
        Box::new(async_foreach_callback::AsyncForeachCallback::new()),
        Box::new(unawaited_async_call::UnawaitedAsyncCall::new()),
        Box::new(promise_as_condition::PromiseAsCondition::new()),
        Box::new(return_skips_catch::ReturnSkipsCatch::new()),
        Box::new(redundant_return_await::RedundantReturnAwait::new()),
        Box::new(async_without_await::AsyncWithoutAwait::new()),
        Box::new(await_plain_value::AwaitPlainValue::new()),
        Box::new(reject_with_non_error::RejectWithNonError::new()),
        Box::new(derived_constructor_super::DerivedConstructorSuper::new()),
        Box::new(digest_compared_with_equals::DigestComparedWithEquals::new()),
        Box::new(constructor_adds_nothing::ConstructorAddsNothing::new()),
        Box::new(arrow_bind::ArrowBind::new()),
        Box::new(callback_this::CallbackThis::new()),
        Box::new(boxed_primitive::BoxedPrimitive::new()),
        Box::new(namespace_object_call::NamespaceObjectCall::new()),
        Box::new(builtin_prototype_change::BuiltinPrototypeChange::new()),
        Box::new(legacy_introspection::LegacyIntrospection::new()),
        Box::new(generator_without_yield::GeneratorWithoutYield::new()),
        Box::new(regex_never_matches::RegexNeverMatches::new()),
        Box::new(regex_empty_branch::RegexEmptyBranch::new()),
        Box::new(regex_anchor_scope::RegexAnchorScope::new()),
        Box::new(set_lists_character_twice::SetListsCharacterTwice::new()),
        Box::new(pattern_control_code::PatternControlCode::new()),
        Box::new(regex_nested_repetition::RegexNestedRepetition::new()),
        Box::new(regex_backtracking::RegexExponentialBacktracking::new()),
        Box::new(regex_backtracking::RegexPolynomialBacktracking::new()),
        Box::new(regex_backtracking::RegexBacktrackingOnInput::new()),
        Box::new(pattern_space_run::PatternSpaceRun::new()),
        Box::new(regexp_bad_argument::RegexpBadArgument::new()),
        Box::new(relational_chain::RelationalChain::new()),
        Box::new(negated_equality_operand::NegatedEqualityOperand::new()),
        Box::new(membership_test_misuse::MembershipTestMisuse::new()),
        Box::new(impossible_length_check::ImpossibleLengthCheck::new()),
        Box::new(index_of_misuse::IndexOfMisuse::new()),
        Box::new(parse_int_radix::ParseIntRadix::new()),
        Box::new(parse_int_without_radix::ParseIntWithoutRadix::new()),
        Box::new(password_hashed_with_digest::PasswordHashedWithDigest::new()),
        Box::new(callback_over_holes::CallbackOverHoles::new()),
        Box::new(foreach_result_used::ForeachResultUsed::new()),
        Box::new(discarded_new_value::DiscardedNewValue::new()),
        Box::new(repeated_collection_element::RepeatedCollectionElement::new()),
        Box::new(lost_increment::LostIncrement::new()),
        Box::new(bitwise_logic::BitwiseLogic::new()),
        Box::new(sort_without_comparator::SortWithoutComparator::new()),
        Box::new(reduce_without_initial::ReduceWithoutInitial::new()),
        Box::new(bool_literal_comparison::BoolLiteralComparison::new()),
        Box::new(glued_quoted_strings::GluedQuotedStrings::new()),
        Box::new(bang_after_optional_chain::BangAfterOptionalChain::new()),
        Box::new(bang_on_checked_null::BangOnCheckedNull::new()),
        Box::new(explicit_any::ExplicitAny::new()),
        Box::new(exported_api_any::ExportedApiAny::new()),
        Box::new(unchecked_bang::UncheckedBang::new()),
        Box::new(cast_through_unknown::CastThroughUnknown::new()),
        Box::new(literal_widening_assertion::LiteralWideningAssertion::new()),
        Box::new(angle_bracket_assertion::AngleBracketAssertion::new()),
        Box::new(enum_value_clash::EnumValueClash::new()),
        Box::new(legacy_module_keyword::LegacyModuleKeyword::new()),
        Box::new(empty_interface::EmptyInterface::new()),
        Box::new(wrapper_type_annotation::WrapperTypeAnnotation::new()),
        Box::new(interface_constructor_method::InterfaceConstructorMethod::new()),
        Box::new(trivial_type_constraint::TrivialTypeConstraint::new()),
        Box::new(repeated_type_member::RepeatedTypeMember::new()),
        Box::new(let_annotation_repeats_literal::LetAnnotationRepeatsLiteral::new()),
        Box::new(ts_ignore_comment::TsIgnoreComment::new()),
        Box::new(this_alias::ThisAlias::new()),
        Box::new(optional_also_undefined::OptionalAlsoUndefined::new()),
        Box::new(needless_non_null::NeedlessNonNull::new()),
        Box::new(eval_like_call::EvalLikeCall::new()),
        Box::new(html_string_sink::HtmlStringSink::new()),
        Box::new(predictable_secret::PredictableSecret::new()),
        Box::new(shell_command_string::ShellCommandString::new()),
        Box::new(list_item_without_key::ListItemWithoutKey::new()),
        Box::new(index_as_key::IndexAsKey::new()),
        Box::new(element_content_conflict::ElementContentConflict::new()),
        Box::new(repeated_jsx_attribute::RepeatedJsxAttribute::new()),
        Box::new(comment_in_jsx_text::CommentInJsxText::new()),
        Box::new(script_url::ScriptUrl::new()),
        Box::new(legacy_ref_name::LegacyRefName::new()),
        Box::new(conditional_hook_call::ConditionalHookCall::new()),
        Box::new(state_write_without_render::StateWriteWithoutRender::new()),
        Box::new(needless_fragment::NeedlessFragment::new()),
        Box::new(unused_import::UnusedImport::new()),
        Box::new(unused_local::UnusedLocal::new()),
        Box::new(accessor_recursion::AccessorRecursion::new()),
        Box::new(call_of_non_function::CallOfNonFunction::new()),
        Box::new(case_scoped_declaration::CaseScopedDeclaration::new()),
        Box::new(case_with_logical_operator::CaseWithLogicalOperator::new()),
        Box::new(empty_if_body::EmptyIfBody::new()),
        Box::new(endless_loop::EndlessLoop::new()),
        Box::new(extra_call_arguments::ExtraCallArguments::new()),
        Box::new(loop_runs_once::LoopRunsOnce::new()),
        Box::new(loop_update_mismatch::LoopUpdateMismatch::new()),
        Box::new(loop_index_past_end::LoopIndexPastEnd::new()),
        Box::new(contradictory_range_test::ContradictoryRangeTest::new()),
        Box::new(inequality_or_always_true::InequalityOrAlwaysTrue::new()),
        Box::new(use_before_declaration::UseBeforeDeclaration::new()),
        Box::new(import_name_not_exported::ImportNameNotExported::new()),
        Box::new(export_never_imported::ExportNeverImported::new()),
        Box::new(import_cycle::ImportCycle::new()),
        Box::new(null_dereference_across_calls::NullDereferenceAcrossCalls::new()),
    ];
    rules.extend(maintainability());
    rules.extend(taint_flows::rules());
    rules.extend(frameworks());
    rules.extend(typed());
    rules
}

/// The rules for maintainability, conventions and security patterns, by family.
fn maintainability() -> Vec<Box<dyn Rule>> {
    [metrics(), structure(), security(), declarations(), conventions(), builtins(), style()]
        .into_iter()
        .flatten()
        .collect()
}

/// Limits on the size and shape of functions, classes and files.
fn metrics() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(long_function::LongFunction::new()),
        Box::new(too_many_parameters::TooManyParameters::new()),
        Box::new(deep_nesting::DeepNesting::new()),
        Box::new(cyclomatic_complexity::CyclomaticComplexity::new()),
        Box::new(nesting_weighted_complexity::NestingWeightedComplexity::new()),
        Box::new(complex_condition::ComplexCondition::new()),
        Box::new(too_many_returns::TooManyReturns::new()),
        Box::new(long_file::LongFile::new()),
        Box::new(too_many_cases::TooManyCases::new()),
        Box::new(deep_function_nesting::DeepFunctionNesting::new()),
        Box::new(long_line::LongLine::new()),
        Box::new(too_many_members::TooManyMembers::new()),
    ]
}

/// Redundant and convoluted statements and expressions.
fn structure() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(nested_conditional_expression::NestedConditionalExpression::new()),
        Box::new(nested_switch::NestedSwitch::new()),
        Box::new(template_in_template::TemplateInTemplate::new()),
        Box::new(collapsible_if::CollapsibleIf::new()),
        Box::new(lonely_if_in_else::LonelyIfInElse::new()),
        Box::new(else_if_without_else::ElseIfWithoutElse::new()),
        Box::new(switch_without_default::SwitchWithoutDefault::new()),
        Box::new(default_before_case::DefaultBeforeCase::new()),
        Box::new(tiny_switch::TinySwitch::new()),
        Box::new(boolean_return_if::BooleanReturnIf::new()),
        Box::new(boolean_ternary::BooleanTernary::new()),
        Box::new(negated_if_with_else::NegatedIfWithElse::new()),
        Box::new(redundant_boolean_cast::RedundantBooleanCast::new()),
        Box::new(return_of_fresh_variable::ReturnOfFreshVariable::new()),
        Box::new(label_on_non_loop::LabelOnNonLoop::new()),
        Box::new(comma_sequence::CommaSequence::new()),
        Box::new(bare_block::BareBlock::new()),
        Box::new(pointless_final_jump::PointlessFinalJump::new()),
        Box::new(undefined_initializer::UndefinedInitializer::new()),
    ]
}

/// Insecure configuration, weak cryptography and secrets.
fn security() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(hostname_check_disabled::HostnameCheckDisabled::new()),
        Box::new(weak_tls_version::WeakTlsVersion::new()),
        Box::new(weak_key_size::WeakKeySize::new()),
        Box::new(private_key_literal::PrivateKeyLiteral::new()),
        Box::new(message_origin_unchecked::MessageOriginUnchecked::new()),
        Box::new(cookie_without_secure::CookieWithoutSecure::new()),
        Box::new(cookie_without_http_only::CookieWithoutHttpOnly::new()),
        Box::new(cleartext_request::CleartextRequest::new()),
        Box::new(cors_any_origin::CorsAnyOrigin::new()),
        Box::new(jwt_none_algorithm::JwtNoneAlgorithm::new()),
        Box::new(xml_external_entities::XmlExternalEntities::new()),
        Box::new(sanitizer_bypass::SanitizerBypass::new()),
        Box::new(csp_unsafe_source::CspUnsafeSource::new()),
        Box::new(security_header_disabled::SecurityHeaderDisabled::new()),
        Box::new(dotfiles_served::DotfilesServed::new()),
        Box::new(broken_hash_function::BrokenHashFunction::new()),
        Box::new(broken_cipher::BrokenCipher::new()),
        Box::new(cipher_without_iv::CipherWithoutIv::new()),
        Box::new(tls_verification_disabled::TlsVerificationDisabled::new()),
        Box::new(hardcoded_credential::HardcodedCredential::new()),
        Box::new(hardcoded_session_secret::HardcodedSessionSecret::new()),
        Box::new(nosql_operator_from_request::NosqlOperatorFromRequest::new()),
        Box::new(nosql_where_built_from_strings::NosqlWhereBuiltFromStrings::new()),
        Box::new(hardcoded_jwt_secret::HardcodedJwtSecret::new()),
        Box::new(post_message_any_origin::PostMessageAnyOrigin::new()),
        Box::new(sql_built_from_strings::SqlBuiltFromStrings::new()),
        Box::new(state_mutated_in_place::StateMutatedInPlace::new()),
        Box::new(react_raw_html::ReactRawHtml::new()),
        Box::new(vue_raw_html::VueRawHtml::new()),
        Box::new(world_writable_mode::WorldWritableMode::new()),
        Box::new(link_target_blank::LinkTargetBlank::new()),
        Box::new(session_cookie_without_secure::SessionCookieWithoutSecure::new()),
        Box::new(jwt_decoded_without_verify::JwtDecodedWithoutVerify::new()),
        Box::new(secret_in_public_env_variable::SecretInPublicEnvVariable::new()),
        Box::new(redirect_to_page_url_value::RedirectToPageUrlValue::new()),
        Box::new(merge_without_prototype_guard::MergeWithoutPrototypeGuard::new()),
        Box::new(electron_unsafe_web_preferences::ElectronUnsafeWebPreferences::new()),
        Box::new(cors_reflects_origin_with_credentials::CorsReflectsOriginWithCredentials::new()),
        Box::new(weak_password_hash_cost::WeakPasswordHashCost::new()),
        Box::new(regexp_from_request::RegexpFromRequest::new()),
        Box::new(password_in_token_payload::PasswordInTokenPayload::new()),
        Box::new(stack_trace_in_response::StackTraceInResponse::new()),
        Box::new(mass_assignment_from_request_body::MassAssignmentFromRequestBody::new()),
        Box::new(next_image_any_host::NextImageAnyHost::new()),
        Box::new(next_image_svg_without_csp::NextImageSvgWithoutCsp::new()),
        Box::new(hardcoded_ip_address::HardcodedIpAddress::new()),
    ]
}

/// Declarations, scopes, imports and exports.
fn declarations() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(parameter_reassigned::ParameterReassigned::new()),
        Box::new(restricted_name_shadowed::RestrictedNameShadowed::new()),
        Box::new(var_redeclared::VarRedeclared::new()),
        Box::new(shadowed_variable::ShadowedVariable::new()),
        Box::new(exported_let::ExportedLet::new()),
        Box::new(default_parameter_before_required::DefaultParameterBeforeRequired::new()),
        Box::new(duplicate_import::DuplicateImport::new()),
        Box::new(self_import::SelfImport::new()),
        Box::new(empty_import_list::EmptyImportList::new()),
        Box::new(new_on_lowercase_name::NewOnLowercaseName::new()),
        Box::new(for_counter_changed_in_body::ForCounterChangedInBody::new()),
        Box::new(closure_over_loop_variable::ClosureOverLoopVariable::new()),
        Box::new(unread_private_member::UnreadPrivateMember::new()),
        Box::new(anonymous_default_export::AnonymousDefaultExport::new()),
    ]
}

/// Naming, comments and module conventions.
fn conventions() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(class_naming::ClassNaming::new()),
        Box::new(function_naming::FunctionNaming::new()),
        Box::new(variable_naming::VariableNaming::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(token_expiry_ignored::TokenExpiryIgnored::new()),
        Box::new(token_without_expiry::TokenWithoutExpiry::new()),
        Box::new(blanket_lint_disable::BlanketLintDisable::new()),
        Box::new(commented_out_code::CommentedOutCode::new()),
        Box::new(triple_slash_reference::TripleSlashReference::new()),
        Box::new(namespace_declaration::NamespaceDeclaration::new()),
        Box::new(require_in_module::RequireInModule::new()),
        Box::new(repeated_string_literal::RepeatedStringLiteral::new()),
        Box::new(identical_functions::IdenticalFunctions::new()),
        Box::new(concat_instead_of_template::ConcatInsteadOfTemplate::new()),
        Box::new(blocking_dialog::BlockingDialog::new()),
    ]
}

/// Literals and built-ins written the long way or the old way.
fn builtins() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(legacy_octal_number::LegacyOctalNumber::new()),
        Box::new(redundant_escape::RedundantEscape::new()),
        Box::new(legacy_octal_escape::LegacyOctalEscape::new()),
        Box::new(line_continuation_string::LineContinuationString::new()),
        Box::new(rename_to_same_name::RenameToSameName::new()),
        Box::new(object_shorthand::ObjectShorthand::new()),
        Box::new(redundant_computed_key::RedundantComputedKey::new()),
        Box::new(array_literal_candidate::ArrayLiteralCandidate::new()),
        Box::new(object_constructor_call::ObjectConstructorCall::new()),
        Box::new(arguments_object::ArgumentsObject::new()),
        Box::new(call_with_same_this::CallWithSameThis::new()),
        Box::new(apply_for_spread::ApplyForSpread::new()),
        Box::new(object_assign_copy::ObjectAssignCopy::new()),
        Box::new(has_own_property_call::HasOwnPropertyCall::new()),
        Box::new(date_for_timestamp::DateForTimestamp::new()),
        Box::new(map_then_flat::MapThenFlat::new()),
        Box::new(trim_left_right::TrimLeftRight::new()),
        Box::new(global_number_function::GlobalNumberFunction::new()),
        Box::new(math_pow_call::MathPowCall::new()),
        Box::new(substr_call::SubstrCall::new()),
        Box::new(node_builtin_without_protocol::NodeBuiltinWithoutProtocol::new()),
        Box::new(for_as_while::ForAsWhile::new()),
    ]
}

/// Expressions and statements written the long way round.
fn style() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(else_after_return::ElseAfterReturn::new()),
        Box::new(quoted_member_access::QuotedMemberAccess::new()),
        Box::new(compound_assignment_candidate::CompoundAssignmentCandidate::new()),
        Box::new(chained_assignment::ChainedAssignment::new()),
        Box::new(reversed_equality_operands::ReversedEqualityOperands::new()),
        Box::new(missing_braces::MissingBraces::new()),
        Box::new(backtick_string_without_placeholder::BacktickStringWithoutPlaceholder::new()),
        Box::new(optional_chain_candidate::OptionalChainCandidate::new()),
        Box::new(index_of_existence::IndexOfExistence::new()),
        Box::new(filter_for_existence::FilterForExistence::new()),
        Box::new(console_call::ConsoleCall::new()),
        Box::new(setter_without_getter::SetterWithoutGetter::new()),
        Box::new(method_without_this::MethodWithoutThis::new()),
        Box::new(promise_wrap_in_async::PromiseWrapInAsync::new()),
        Box::new(promise_all_single::PromiseAllSingle::new()),
        Box::new(json_deep_clone::JsonDeepClone::new()),
        Box::new(min_max_ternary::MinMaxTernary::new()),
        Box::new(environment_specific_global::EnvironmentSpecificGlobal::new()),
        Box::new(typeof_on_declared_name::TypeofOnDeclaredName::new()),
    ]
}

/// The rules for frameworks, test libraries, accessibility and further patterns, by family.
fn frameworks() -> Vec<Box<dyn Rule>> {
    [
        accessibility(),
        react(),
        tests(),
        libraries(),
        web(),
        vue(),
        angular(),
        cloud(),
        patterns(),
        types(),
        language(),
        idioms(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Accessibility of HTML elements written in JSX: text alternatives, roles, states, labels and keyboard use.
fn accessibility() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(img_without_alt::ImgWithoutAlt::new()),
        Box::new(hover_handler_without_focus::HoverHandlerWithoutFocus::new()),
        Box::new(click_without_key_handler::ClickWithoutKeyHandler::new()),
        Box::new(untitled_iframe::UntitledIframe::new()),
        Box::new(empty_link::EmptyLink::new()),
        Box::new(empty_heading::EmptyHeading::new()),
        Box::new(alt_text_says_image::AltTextSaysImage::new()),
        Box::new(positive_tab_index::PositiveTabIndex::new()),
        Box::new(access_key_attribute::AccessKeyAttribute::new()),
        Box::new(focus_taken_on_load::FocusTakenOnLoad::new()),
        Box::new(hidden_focusable_element::HiddenFocusableElement::new()),
        Box::new(role_value_not_in_aria::RoleValueNotInAria::new()),
        Box::new(aria_value_mismatch::AriaValueMismatch::new()),
        Box::new(unknown_aria_attribute::UnknownAriaAttribute::new()),
        Box::new(role_repeats_implicit::RoleRepeatsImplicit::new()),
        Box::new(role_instead_of_element::RoleInsteadOfElement::new()),
        Box::new(aria_on_hidden_element::AriaOnHiddenElement::new()),
        Box::new(role_missing_required_state::RoleMissingRequiredState::new()),
        Box::new(active_descendant_not_focusable::ActiveDescendantNotFocusable::new()),
        Box::new(interactive_role_not_focusable::InteractiveRoleNotFocusable::new()),
        Box::new(interactive_role_on_content_element::InteractiveRoleOnContentElement::new()),
        Box::new(content_role_on_control::ContentRoleOnControl::new()),
        Box::new(link_used_as_button::LinkUsedAsButton::new()),
        Box::new(focusable_content_element::FocusableContentElement::new()),
        Box::new(handler_on_content_element::HandlerOnContentElement::new()),
        Box::new(handler_on_generic_element::HandlerOnGenericElement::new()),
        Box::new(label_without_control::LabelWithoutControl::new()),
        Box::new(unknown_autocomplete_token::UnknownAutocompleteToken::new()),
        Box::new(html_without_lang::HtmlWithoutLang::new()),
        Box::new(object_without_fallback::ObjectWithoutFallback::new()),
        Box::new(video_without_captions::VideoWithoutCaptions::new()),
        Box::new(scope_on_non_header_cell::ScopeOnNonHeaderCell::new()),
        Box::new(invalid_button_type::InvalidButtonType::new()),
        Box::new(button_without_type::ButtonWithoutType::new()),
        Box::new(distracting_element::DistractingElement::new()),
    ]
}

/// React components, hooks and state, and APIs that React has deprecated or removed.
fn react() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(state_set_during_render::StateSetDuringRender::new()),
        Box::new(state_set_to_itself::StateSetToItself::new()),
        Box::new(random_key::RandomKey::new()),
        Box::new(render_result_used::RenderResultUsed::new()),
        Box::new(state_setter_naming::StateSetterNaming::new()),
        Box::new(set_state_reads_state::SetStateReadsState::new()),
        Box::new(component_function_reads_this::ComponentFunctionReadsThis::new()),
        Box::new(pure_component_update_check::PureComponentUpdateCheck::new()),
        Box::new(find_dom_node_call::FindDomNodeCall::new()),
        Box::new(is_mounted_call::IsMountedCall::new()),
        Box::new(unsafe_will_lifecycle::UnsafeWillLifecycle::new()),
        Box::new(react_api_gone_in_v19::ReactApiGoneInV19::new()),
        Box::new(render_without_return::RenderWithoutReturn::new()),
        Box::new(number_before_jsx_and::NumberBeforeJsxAnd::new()),
        Box::new(children_prop::ChildrenProp::new()),
        Box::new(unstable_context_value::UnstableContextValue::new()),
        Box::new(jsx_prop_new_function::JsxPropNewFunction::new()),
        Box::new(component_defined_in_render::ComponentDefinedInRender::new()),
        Box::new(component_name_not_pascal_case::ComponentNameNotPascalCase::new()),
        Box::new(lowercase_tag_names_local_component::LowercaseTagNamesLocalComponent::new()),
        Box::new(async_effect_callback::AsyncEffectCallback::new()),
        Box::new(hook_in_plain_function::HookInPlainFunction::new()),
        Box::new(hook_in_nested_callback::HookInNestedCallback::new()),
        Box::new(effect_without_dependencies_sets_state::EffectWithoutDependenciesSetsState::new()),
        Box::new(memo_without_dependencies::MemoWithoutDependencies::new()),
        Box::new(debounce_recreated_each_render::DebounceRecreatedEachRender::new()),
        Box::new(unused_component_method::UnusedComponentMethod::new()),
    ]
}

/// Tests written with Jest, Vitest, Mocha, Chai, Testing Library, Cypress and Playwright.
fn tests() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(focused_test::FocusedTest::new()),
        Box::new(skipped_test::SkippedTest::new()),
        Box::new(early_return_in_test::EarlyReturnInTest::new()),
        Box::new(effect_subscription_without_cleanup::EffectSubscriptionWithoutCleanup::new()),
        Box::new(effect_updates_own_dependency::EffectUpdatesOwnDependency::new()),
        Box::new(effect_fetch_race::EffectFetchRace::new()),
        Box::new(test_checks_nothing::TestChecksNothing::new()),
        Box::new(test_sleeps_fixed_time::TestSleepsFixedTime::new()),
        Box::new(expect_without_matcher::ExpectWithoutMatcher::new()),
        Box::new(expected_value_first::ExpectedValueFirst::new()),
        Box::new(assertion_compares_value_to_itself::AssertionComparesValueToItself::new()),
        Box::new(literal_only_assertion::LiteralOnlyAssertion::new()),
        Box::new(comparison_wrapped_in_matcher::ComparisonWrappedInMatcher::new()),
        Box::new(throw_assertion_without_error::ThrowAssertionWithoutError::new()),
        Box::new(code_after_done::CodeAfterDone::new()),
        Box::new(oversized_test_timeout::OversizedTestTimeout::new()),
        Box::new(negated_assertion_with_detail::NegatedAssertionWithDetail::new()),
        Box::new(duplicate_test_title::DuplicateTestTitle::new()),
        Box::new(empty_test_title::EmptyTestTitle::new()),
        Box::new(hook_after_test::HookAfterTest::new()),
        Box::new(forced_ui_action::ForcedUiAction::new()),
        Box::new(assertion_outside_test::AssertionOutsideTest::new()),
        Box::new(async_describe_callback::AsyncDescribeCallback::new()),
        Box::new(unawaited_async_assertion::UnawaitedAsyncAssertion::new()),
        Box::new(done_callback_with_promise::DoneCallbackWithPromise::new()),
        Box::new(interpolated_inline_snapshot::InterpolatedInlineSnapshot::new()),
        Box::new(test_table_without_rows::TestTableWithoutRows::new()),
        Box::new(duplicate_test_table_row::DuplicateTestTableRow::new()),
        Box::new(ui_test_debug_call::UiTestDebugCall::new()),
        Box::new(double_act_wrapping::DoubleActWrapping::new()),
        Box::new(global_regex_in_query::GlobalRegexInQuery::new()),
        Box::new(action_in_wait_for::ActionInWaitFor::new()),
        Box::new(fire_event_on_promise::FireEventOnPromise::new()),
        Box::new(snapshot_in_wait_for::SnapshotInWaitFor::new()),
        Box::new(wait_for_instead_of_find::WaitForInsteadOfFind::new()),
        Box::new(unawaited_find_query::UnawaitedFindQuery::new()),
        Box::new(query_presence_mismatch::QueryPresenceMismatch::new()),
        Box::new(unawaited_user_event::UnawaitedUserEvent::new()),
        Box::new(awaited_sync_query::AwaitedSyncQuery::new()),
        Box::new(async_callback_in_throw_assertion::AsyncCallbackInThrowAssertion::new()),
        Box::new(combined_assertion::CombinedAssertion::new()),
        Box::new(mock_call_not_at_top_level::MockCallNotAtTopLevel::new()),
        Box::new(quiet_network_wait::QuietNetworkWait::new()),
    ]
}

/// Utility libraries such as Lodash, Underscore, jQuery and Axios, used where the language or a safer call does the job.
fn libraries() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(memoize_ignores_extra_arguments::MemoizeIgnoresExtraArguments::new()),
        Box::new(whole_library_import::WholeLibraryImport::new()),
        Box::new(lodash_native_equivalent::LodashNativeEquivalent::new()),
        Box::new(shallow_clone_nested_write::ShallowCloneNestedWrite::new()),
        Box::new(jquery_utility_call::JqueryUtilityCall::new()),
        Box::new(axios_legacy_helper::AxiosLegacyHelper::new()),
    ]
}

/// Browser and DOM APIs, and Node and Express servers: legacy calls, risky configuration and data that leaks.
fn web() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(data_attribute_via_get_attribute::DataAttributeViaGetAttribute::new()),
        Box::new(remove_through_parent::RemoveThroughParent::new()),
        Box::new(legacy_dom_insertion::LegacyDomInsertion::new()),
        Box::new(file_reader_for_blob::FileReaderForBlob::new()),
        Box::new(legacy_browser_sql_store::LegacyBrowserSqlStore::new()),
        Box::new(get_request_with_body::GetRequestWithBody::new()),
        Box::new(asks_device_permission::AsksDevicePermission::new()),
        Box::new(cdn_asset_without_hash::CdnAssetWithoutHash::new()),
        Box::new(public_temp_path::PublicTempPath::new()),
        Box::new(bare_program_name::BareProgramName::new()),
        Box::new(secret_logged::SecretLogged::new()),
        Box::new(template_autoescape_off::TemplateAutoescapeOff::new()),
        Box::new(template_compiled_from_variable::TemplateCompiledFromVariable::new()),
        Box::new(debug_error_handler::DebugErrorHandler::new()),
        Box::new(large_request_body_limit::LargeRequestBodyLimit::new()),
        Box::new(upload_without_size_limit::UploadWithoutSizeLimit::new()),
        Box::new(unsafe_referrer_policy::UnsafeReferrerPolicy::new()),
        Box::new(proxy_forwards_client_ip::ProxyForwardsClientIp::new()),
        Box::new(session_before_static::SessionBeforeStatic::new()),
        Box::new(mnemonic_phrase_literal::MnemonicPhraseLiteral::new()),
        Box::new(absolute_import_path::AbsoluteImportPath::new()),
        Box::new(obsolete_node_call::ObsoleteNodeCall::new()),
        Box::new(polyfill_import::PolyfillImport::new()),
    ]
}

/// Vue components written with the options API and the composition API.
fn vue() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(required_prop_with_default::RequiredPropWithDefault::new()),
        Box::new(prop_mutation::PropMutation::new()),
        Box::new(untyped_props::UntypedProps::new()),
        Box::new(emit_without_declaration::EmitWithoutDeclaration::new()),
        Box::new(async_computed::AsyncComputed::new()),
        Box::new(computed_with_side_effect::ComputedWithSideEffect::new()),
        Box::new(ref_used_without_value::RefUsedWithoutValue::new()),
        Box::new(vue_prop_type_as_string::VuePropTypeAsString::new()),
        Box::new(component_field_clash::ComponentFieldClash::new()),
        Box::new(class_style_vue_component::ClassStyleVueComponent::new()),
        Box::new(vue_mixins_option::VueMixinsOption::new()),
        Box::new(state_write_in_updated_hook::StateWriteInUpdatedHook::new()),
        Box::new(ref_without_type::RefWithoutType::new()),
        Box::new(component_data_object::ComponentDataObject::new()),
        Box::new(props_destructured_in_setup::PropsDestructuredInSetup::new()),
        Box::new(arrow_option_uses_this::ArrowOptionUsesThis::new()),
    ]
}

/// Angular components, directives, pipes and services: lifecycle hooks, inputs and outputs.
fn angular() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(empty_lifecycle_hook::EmptyLifecycleHook::new()),
        Box::new(lifecycle_hook_without_interface::LifecycleHookWithoutInterface::new()),
        Box::new(pipe_missing_interface::PipeMissingInterface::new()),
        Box::new(input_public_name_differs::InputPublicNameDiffers::new()),
        Box::new(output_public_name_differs::OutputPublicNameDiffers::new()),
        Box::new(inputs_metadata_property::InputsMetadataProperty::new()),
        Box::new(outputs_metadata_property::OutputsMetadataProperty::new()),
        Box::new(output_shadows_dom_event::OutputShadowsDomEvent::new()),
        Box::new(output_on_prefix::OutputOnPrefix::new()),
        Box::new(lifecycle_hook_in_service::LifecycleHookInService::new()),
        Box::new(non_standalone_component::NonStandaloneComponent::new()),
    ]
}

/// Cloud resources defined with the AWS Cloud Development Kit that are public, unencrypted or too permissive.
fn cloud() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(public_storage_bucket::PublicStorageBucket::new()),
        Box::new(bucket_allows_plain_http::BucketAllowsPlainHttp::new()),
        Box::new(unversioned_bucket::UnversionedBucket::new()),
        Box::new(unencrypted_cloud_storage::UnencryptedCloudStorage::new()),
        Box::new(unencrypted_messaging::UnencryptedMessaging::new()),
        Box::new(api_without_authorization::ApiWithoutAuthorization::new()),
        Box::new(policy_allows_all_actions::PolicyAllowsAllActions::new()),
        Box::new(policy_on_all_resources::PolicyOnAllResources::new()),
        Box::new(policy_public_principal::PolicyPublicPrincipal::new()),
        Box::new(admin_port_open_to_world::AdminPortOpenToWorld::new()),
        Box::new(publicly_accessible_resource::PubliclyAccessibleResource::new()),
    ]
}

/// Regular expressions whose flags, quantifiers, groups or replacements do not do what they appear to.
fn patterns() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(property_escape_without_unicode_flag::PropertyEscapeWithoutUnicodeFlag::new()),
        Box::new(multi_code_point_in_class::MultiCodePointInClass::new()),
        Box::new(lazy_quantifier_at_end::LazyQuantifierAtEnd::new()),
        Box::new(alternatives_of_one_char::AlternativesOfOneChar::new()),
        Box::new(regexp_constructor_with_literal::RegexpConstructorWithLiteral::new()),
        Box::new(replacement_group_missing::ReplacementGroupMissing::new()),
        Box::new(stateful_global_regex_test::StatefulGlobalRegexTest::new()),
        Box::new(verbose_regex_quantifier::VerboseRegexQuantifier::new()),
        Box::new(one_member_char_set::OneMemberCharSet::new()),
        Box::new(empty_repetition::EmptyRepetition::new()),
        Box::new(regex_complexity::RegexComplexity::new()),
        Box::new(replace_with_global_regex::ReplaceWithGlobalRegex::new()),
        Box::new(match_used_as_boolean::MatchUsedAsBoolean::new()),
    ]
}

/// TypeScript types, enums and class members whose declarations say less or other than they could.
fn types() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(computed_enum_member::ComputedEnumMember::new()),
        Box::new(enum_mixes_explicit_and_implicit::EnumMixesExplicitAndImplicit::new()),
        Box::new(mutable_public_static_field::MutablePublicStaticField::new()),
        Box::new(readonly_candidate_field::ReadonlyCandidateField::new()),
        Box::new(scattered_overloads::ScatteredOverloads::new()),
        Box::new(degenerate_intersection::DegenerateIntersection::new()),
        Box::new(wide_union_type::WideUnionType::new()),
        Box::new(trailing_undefined_argument::TrailingUndefinedArgument::new()),
        Box::new(three_state_flag_parameter::ThreeStateFlagParameter::new()),
        Box::new(alias_of_single_type::AliasOfSingleType::new()),
        Box::new(redundant_union_member::RedundantUnionMember::new()),
        Box::new(literal_asserted_as_itself::LiteralAssertedAsItself::new()),
        Box::new(interface_with_only_call_signature::InterfaceWithOnlyCallSignature::new()),
        Box::new(fluent_method_names_class::FluentMethodNamesClass::new()),
        Box::new(nullish_ternary::NullishTernary::new()),
    ]
}

/// Operators, literals, loops, labels and built-in objects of the language used in ways that misbehave or read poorly.
fn language() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(label_in_switch::LabelInSwitch::new()),
        Box::new(labeled_statement::LabeledStatement::new()),
        Box::new(float_equality::FloatEquality::new()),
        Box::new(block_scoped_function_declaration::BlockScopedFunctionDeclaration::new()),
        Box::new(unfiltered_for_in::UnfilteredForIn::new()),
        Box::new(empty_class::EmptyClass::new()),
        Box::new(explicit_undefined_store::ExplicitUndefinedStore::new()),
        Box::new(namespace_import::NamespaceImport::new()),
        Box::new(swapped_arguments::SwappedArguments::new()),
        Box::new(misleading_indentation::MisleadingIndentation::new()),
        Box::new(if_after_closing_brace::IfAfterClosingBrace::new()),
        Box::new(unindented_conditional_body::UnindentedConditionalBody::new()),
        Box::new(delete_leaves_array_hole::DeleteLeavesArrayHole::new()),
        Box::new(top_level_this::TopLevelThis::new()),
        Box::new(every_return_same_literal::EveryReturnSameLiteral::new()),
        Box::new(arrow_block_with_only_return::ArrowBlockWithOnlyReturn::new()),
        Box::new(prototype_method_assignment::PrototypeMethodAssignment::new()),
        Box::new(named_index_on_array::NamedIndexOnArray::new()),
        Box::new(constructor_called_both_ways::ConstructorCalledBothWays::new()),
        Box::new(void_discards_value::VoidDiscardsValue::new()),
        Box::new(arithmetic_on_non_number::ArithmeticOnNonNumber::new()),
        Box::new(comparison_with_non_number::ComparisonWithNonNumber::new()),
        Box::new(math_call_with_array::MathCallWithArray::new()),
        Box::new(inconsistent_return::InconsistentReturn::new()),
        Box::new(write_only_collection::WriteOnlyCollection::new()),
        Box::new(mutating_method_result_assigned::MutatingMethodResultAssigned::new()),
        Box::new(for_in_over_array::ForInOverArray::new()),
        Box::new(overwritten_element::OverwrittenElement::new()),
        Box::new(read_of_empty_collection::ReadOfEmptyCollection::new()),
        Box::new(increment_inside_expression::IncrementInsideExpression::new()),
        Box::new(for_loop_equality_test::ForLoopEqualityTest::new()),
        Box::new(continue_statement::ContinueStatement::new()),
        Box::new(loop_with_several_exits::LoopWithSeveralExits::new()),
        Box::new(doubled_parentheses::DoubledParentheses::new()),
        Box::new(builtin_constructed_by_call::BuiltinConstructedByCall::new()),
        Box::new(parse_int_as_callback::ParseIntAsCallback::new()),
        Box::new(this_argument_ignored_by_arrow::ThisArgumentIgnoredByArrow::new()),
        Box::new(realm_sensitive_instanceof::RealmSensitiveInstanceof::new()),
        Box::new(thenable_object::ThenableObject::new()),
        Box::new(error_without_message::ErrorWithoutMessage::new()),
        Box::new(date_clone_through_timestamp::DateCloneThroughTimestamp::new()),
        Box::new(spread_fallback_object::SpreadFallbackObject::new()),
        Box::new(needless_spread::NeedlessSpread::new()),
        Box::new(number_literal_trailing_zeros::NumberLiteralTrailingZeros::new()),
        Box::new(bitwise_truncation::BitwiseTruncation::new()),
        Box::new(consecutive_push_calls::ConsecutivePushCalls::new()),
    ]
}

/// Code written the long way where the language has a shorter or clearer form, and layout that hides structure.
fn idioms() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(body_left_empty::BodyLeftEmpty::new()),
        Box::new(unused_trailing_parameter::UnusedTrailingParameter::new()),
        Box::new(var_read_before_declared::VarReadBeforeDeclared::new()),
        Box::new(prefix_test_by_hand::PrefixTestByHand::new()),
        Box::new(constructor_starts_async_work::ConstructorStartsAsyncWork::new()),
        Box::new(whole_object_fallback_argument::WholeObjectFallbackArgument::new()),
        Box::new(length_guard_before_some::LengthGuardBeforeSome::new()),
        Box::new(manual_array_flatten::ManualArrayFlatten::new()),
        Box::new(find_index_of_value::FindIndexOfValue::new()),
        Box::new(index_from_length::IndexFromLength::new()),
        Box::new(code_unit_string_method::CodeUnitStringMethod::new()),
        Box::new(parameter_defaulted_in_body::ParameterDefaultedInBody::new()),
        Box::new(conversion_wrapped_in_arrow::ConversionWrappedInArrow::new()),
        Box::new(method_taken_from_literal::MethodTakenFromLiteral::new()),
        Box::new(doubled_backslashes_in_string::DoubledBackslashesInString::new()),
        Box::new(type_guard_throws_plain_error::TypeGuardThrowsPlainError::new()),
        Box::new(property_copied_to_same_name::PropertyCopiedToSameName::new()),
        Box::new(uses_ternary::UsesTernary::new()),
        Box::new(boolean_flag_picks_branch::BooleanFlagPicksBranch::new()),
        Box::new(var_escapes_block::VarEscapesBlock::new()),
        Box::new(invisible_line_end_spaces::InvisibleLineEndSpaces::new()),
        Box::new(tab_indentation::TabIndentation::new()),
        Box::new(no_newline_at_end::NoNewlineAtEnd::new()),
        Box::new(crowded_line::CrowdedLine::new()),
        Box::new(comment_after_code::CommentAfterCode::new()),
        Box::new(asi_dependent_statement::AsiDependentStatement::new()),
    ]
}
/// Rules of the second phase that read declared types across modules.
fn typed() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(await_declared_non_promise::AwaitDeclaredNonPromise::new()),
        Box::new(unchecked_optional_call::UncheckedOptionalCall::new()),
        Box::new(unrelated_declared_comparison::UnrelatedDeclaredComparison::new()),
        Box::new(object_stringified::ObjectStringified::new()),
    ]
}

/// Metadata of a rule in the `tx0/ts` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo::new("ts", name, tier, level, tags, summary)
}
