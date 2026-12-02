//! The rules of the PHP pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use std::rc::Rc;

use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::scope::{self, Scopes};
use crate::syntax::snippet;

/// Declares a rule whose information is fixed: the struct with the module's documentation,
/// its constructor, and the `Rule` implementation that hands the file to the module's
/// `check` function.
macro_rules! rule {
    ($(#[$doc:meta])* $name:ident, $id:literal, $tier:ident, $level:ident, [$($tag:literal),* $(,)?], $summary:literal, php: ($major:literal, $minor:literal) $(,)?) => {
        $(#[$doc])*
        pub(crate) struct $name(tx0_config::RuleInfo);

        impl $name {
            pub(crate) fn new() -> Self {
                Self(super::info($id, tx0_config::Tier::$tier, tx0_config::Level::$level, &[$($tag),*], $summary))
            }
        }

        impl tx0_rule::Rule for $name {
            fn info(&self) -> &tx0_config::RuleInfo {
                &self.0
            }

            fn project_file(&self) -> Option<tx0_rule::ProjectFile> {
                Some(crate::version::COMPOSER)
            }

            fn check(&self, cx: &mut tx0_rule::Context<'_>) {
                if crate::version::at_least(cx, ($major, $minor)) {
                    check(cx);
                }
            }
        }
    };
    ($(#[$doc:meta])* $name:ident, $id:literal, $tier:ident, $level:ident, [$($tag:literal),* $(,)?], $summary:literal $(,)?) => {
        $(#[$doc])*
        pub(crate) struct $name(tx0_config::RuleInfo);

        impl $name {
            pub(crate) fn new() -> Self {
                Self(super::info($id, tx0_config::Tier::$tier, tx0_config::Level::$level, &[$($tag),*], $summary))
            }
        }

        impl tx0_rule::Rule for $name {
            fn info(&self) -> &tx0_config::RuleInfo {
                &self.0
            }

            fn check(&self, cx: &mut tx0_rule::Context<'_>) {
                check(cx);
            }
        }
    };
    ($(#[$doc:meta])* $name:ident, $id:literal, $tier:ident, [$($tag:literal),* $(,)?], $summary:literal, params: [$(($param:literal, $default:literal, $about:literal)),* $(,)?] $(,)?) => {
        $(#[$doc])*
        pub(crate) struct $name(tx0_config::RuleInfo);

        impl $name {
            pub(crate) fn new() -> Self {
                Self(super::info_with($id, tx0_config::Tier::$tier, &[$($tag),*], $summary, &[$(($param, $default, $about)),*]))
            }
        }

        impl tx0_rule::Rule for $name {
            fn info(&self) -> &tx0_config::RuleInfo {
                &self.0
            }

            fn check(&self, cx: &mut tx0_rule::Context<'_>) {
                check(cx);
            }
        }
    };
}

mod abstract_and_final;
mod abstract_class_instantiated;
mod abstract_method_in_concrete_class;
mod abstract_private_method;
mod ajax_handler_without_capability;
mod ajax_handler_without_nonce;
mod all_proxies_trusted;
mod any_origin_allowed;
mod array_merge_in_loop;
mod array_push_single;
mod assert_string_code;
mod assertion_after_expected_exception;
mod assertion_arguments_swapped;
mod assertion_compares_value_to_itself;
mod assignment_in_condition;
mod autoload_function;
mod backtick_shell_operator;
mod blade_raw_echo_of_request;
mod boolean_expression_complexity;
mod boolean_flag_parameter;
mod boolean_literal_comparison;
mod builtin_argument_count;
mod call_user_func_literal;
mod captured_variable_modified;
mod case_equal_to_earlier_case;
mod case_terminated_by_semicolon;
mod catch_generic_exception;
mod check_result_ignored;
mod class_dependency_count;
mod class_file_name_mismatch;
mod class_from_request;
mod class_length;
mod class_name_case;
mod class_name_without_argument;
mod class_named_method;
mod cleartext_ftp;
mod cleartext_url_fetch;
mod closing_tag_at_end;
mod code_after_test_skipped;
mod code_from_request;
mod cognitive_complexity;
mod collapsible_if;
mod column_name_from_request;
mod command_from_request;
mod commented_out_code;
mod comparison_result_as_one;
mod complex_regex;
mod compound_assignment;
mod concatenation_with_arithmetic;
mod constant_assignment_condition;
mod constant_condition;
mod constant_name_case;
mod constant_random_seed;
mod constructor_return_value;
mod continue_targets_switch;
mod control_without_braces;
mod cookie_without_protection;
mod cors_origin_from_request;
mod count_in_loop_condition;
mod crypt_without_salt;
mod csrf_protection_disabled;
mod cyclomatic_complexity;
mod data_provider_not_static;
mod date_format;
mod debug_mode_enabled;
mod debug_output;
mod deprecated_constant;
mod deprecated_function;
mod dollar_brace_interpolation;
mod double_quotes_without_interpolation;
mod dump_and_die;
mod duplicate_array_key;
mod duplicate_captured_variable;
mod duplicate_case;
mod duplicate_condition;
mod duplicate_enum_value;
mod duplicate_import;
mod duplicate_match_arm;
mod duplicate_member;
mod duplicate_parameter;
mod dynamic_include;
mod dynamic_property_creation;
mod echo_request_input;
mod else_after_jump;
mod else_if_spacing;
mod empty_block;
mod empty_catch;
mod empty_function_body;
mod empty_statement;
mod enum_property;
mod env_outside_config;
mod error_suppression;
mod errors_displayed;
mod errors_silenced_globally;
mod eval_call;
mod exception_cause_dropped;
mod exception_class_without_base;
mod exception_without_message;
mod exit_in_function;
mod extract_call;
mod fatal_user_error;
mod fetch_url_from_request;
mod file_length;
mod final_private_method;
mod finally_jump;
mod float_equality;
mod for_counter_modified_in_body;
mod foreach_reference_reused;
mod format_arguments;
mod format_without_placeholder;
mod forwarded_ip_trusted;
mod func_get_args_call;
mod function_alias;
mod function_length;
mod global_statement;
mod globals_array_access;
mod goto_statement;
mod grapheme_in_regex_class;
mod hardcoded_credential;
mod hardcoded_encryption_key;
mod hardcoded_ip_address;
mod haystack_not_array;
mod identical_branches;
mod identical_operands;
mod identical_replacement;
mod ignored_result;
mod implicit_nullable_parameter;
mod implode_argument_order;
mod imports;
mod impossible_length_check;
mod include_from_request;
mod infinite_loop;
mod instance_method_called_statically;
mod invalid_interface_method;
mod invalid_literal_argument;
mod invalid_named_arguments;
mod invalid_readonly_property;
mod is_null_call;
mod iso_year_with_month;
mod isset_ternary;
mod jump_outside_loop;
mod keyword_case;
mod layout;
mod ldap_anonymous_bind;
mod legacy_octal_literal;
mod line_length;
mod list_syntax;
mod literal_concatenation;
mod log_from_request;
mod long_array_syntax;
mod loop_condition_never_changes;
mod loop_runs_once;
mod loops;
mod loose_equality;
mod loose_hash_comparison;
mod loose_null_comparison;
mod loose_search;
mod low_precedence_assignment;
mod magic_method_signature;
mod magic_number;
mod mail_header_from_request;
mod main_query_replaced;
mod mass_assignment_from_request;
mod member_without_visibility;
mod method_count;
mod method_from_request;
mod method_name_case;
mod metrics;
mod missing_final_newline;
mod missing_parameter_type;
mod missing_parent_constructor_call;
mod missing_property_type;
mod missing_return_type;
mod missing_strict_types;
mod mktime_without_arguments;
mod model_unguarded;
mod multiple_classes_per_file;
mod multiple_statements_per_line;
mod naming;
mod nan_comparison;
mod negation_before_comparison;
mod nested_conditional;
mod nested_named_function;
mod nesting_depth;
mod non_canonical_cast;
mod option_name_from_request;
mod optional_before_required;
mod override_only_calls_parent;
mod overwritten_assignment;
mod parameter_count;
mod parameter_reassigned;
mod parent_without_parent_class;
mod parse_str_without_result;
mod password_compared_as_text;
mod path_from_request;
mod permissive_umask;
mod phpunit;
mod phpunit_fail_caught;
mod position_as_boolean;
mod position_check_for_contains;
mod postfix_self_assignment;
mod predictable_secret;
mod predictable_temp_file;
mod preg_quote_without_delimiter;
mod prepare_without_placeholders;
mod property_count;
mod query_in_loop;
mod raw_query_fragment_concatenation;
mod redirect_from_request;
mod redirect_without_exit;
mod redundant_boolean_conditional;
mod regex;
mod regex_anchor_binds_one_alternative;
mod regex_backtracking;
mod regex_char_alternation;
mod regex_contradictory_lookahead;
mod regex_delimiter;
mod regex_duplicate_alternative;
mod regex_duplicate_class_member;
mod regex_empty_alternative;
mod regex_empty_group;
mod regex_empty_repeat;
mod regex_eval_modifier;
mod regex_for_literal;
mod regex_from_request;
mod regex_lazy_at_end;
mod regex_multibyte_without_utf;
mod regex_possessive_starves;
mod regex_redundant_group;
mod regex_redundant_quantifier;
mod regex_repeated_spaces;
mod regex_replacement_missing_group;
mod regex_single_member_class;
mod regex_unmatchable_anchor;
mod regex_unmatched_backreference;
mod regex_verbose_construct;
mod reluctant_any_before_delimiter;
mod remote_include_enabled;
mod removed_cast;
mod removed_function;
mod repeated_string_literal;
mod response_from_request;
mod rest_route_without_permission;
mod rethrow_only_catch;
mod return_count;
mod rsa_without_oaep;
mod search_in_array_keys;
mod secret_compared_with_equals;
mod self_assignment;
mod self_outside_class;
mod serializable_without_magic_methods;
mod session_cookie_flag_disabled;
mod session_id_from_request;
mod session_id_in_url;
mod setting_from_request;
mod settings;
mod shell_command_call;
mod short_ternary;
mod sort_result_used;
mod sql_built_by_concatenation;
mod sql_from_request;
mod static_initialization_vector;
mod static_property_via_instance;
mod stray_semicolon_body;
mod strict_types_not_first;
mod string_arithmetic;
mod switch_fallthrough;
mod switch_too_few_cases;
mod switch_without_default;
mod tab_indentation;
mod taint_flows;
mod test_method_not_public;
mod test_without_assertion;
mod this_in_static_closure;
mod this_in_static_method;
mod throw_generic_exception;
mod throw_in_destructor;
mod throw_in_finally;
mod tls_verification_disabled;
mod todo_comment;
mod trailing_whitespace;
mod twelve_hour_without_meridiem;
mod unbounded_posts_query;
mod unconditional_recursion;
mod undeclared_property_read;
mod undefined_class_constant;
mod undefined_method_on_this;
mod undefined_variable;
mod unescaped_shell_argument;
mod unqualified_catch_in_namespace;
mod unreachable_catch;
mod unreachable_code;
mod unrestricted_unserialize;
mod unserialize_from_request;
mod unthrown_exception;
mod unused_captured_variable;
mod unused_catch_variable;
mod unused_import;
mod unused_parameter;
mod unused_private_constant;
mod unused_private_member;
mod unused_private_method;
mod unused_private_property;
mod unused_variable;
mod upload_client_name;
mod uppercase_literal;
mod useless_return;
mod value_returned_from_void;
mod var_property;
mod variable_variable;
mod variables_from_request;
mod weak_cipher;
mod weak_hash_function;
mod weak_password_cost;
mod weak_password_hash;
mod weak_rsa_key;
mod weak_tls_version;
mod wordpress_config;
mod world_writable_permission;
mod wp_auto_update_disabled;
mod wp_constant_after_settings;
mod wp_hardening_disabled;
mod wp_misspelled_constant;
mod wp_repair_enabled;
mod wp_unfiltered_uploads;
mod wp_weak_secret_key;
mod wrong_loop_direction;
mod xml_external_entities;
mod yoda_condition;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules = Vec::new();
    rules.extend(basics());
    rules.extend(library());
    rules.extend(declarations());
    rules.extend(security());
    rules.extend(taint_flows::rules());
    rules.extend(smells());
    rules.extend(metrics());
    rules.extend(versions());
    rules.extend(classes());
    rules.extend(values());
    rules.extend(flow());
    rules.extend(inputs());
    rules.extend(settings());
    rules.extend(frameworks());
    rules.extend(errors());
    rules.extend(style());
    rules.extend(sizes());
    rules.extend(regexes());
    rules.extend(tests());
    rules
}

/// Tests written with `PHPUnit` that cannot check what they seem to check.
fn tests() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(phpunit_fail_caught::PhpunitFailCaught::new()),
        Box::new(assertion_after_expected_exception::AssertionAfterExpectedException::new()),
        Box::new(assertion_compares_value_to_itself::AssertionComparesValueToItself::new()),
        Box::new(test_method_not_public::TestMethodNotPublic::new()),
        Box::new(test_without_assertion::TestWithoutAssertion::new()),
        Box::new(data_provider_not_static::DataProviderNotStatic::new()),
        Box::new(dump_and_die::DumpAndDie::new()),
        Box::new(blade_raw_echo_of_request::BladeRawEchoOfRequest::new()),
        Box::new(password_compared_as_text::PasswordComparedAsText::new()),
        Box::new(code_after_test_skipped::CodeAfterTestSkipped::new()),
        Box::new(assertion_arguments_swapped::AssertionArgumentsSwapped::new()),
    ]
}

/// Functions, constants and syntax that PHP versions deprecated or removed.
fn versions() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(deprecated_function::DeprecatedFunction::new()),
        Box::new(deprecated_constant::DeprecatedConstant::new()),
        Box::new(removed_cast::RemovedCast::new()),
        Box::new(non_canonical_cast::NonCanonicalCast::new()),
        Box::new(autoload_function::AutoloadFunction::new()),
        Box::new(implicit_nullable_parameter::ImplicitNullableParameter::new()),
        Box::new(serializable_without_magic_methods::SerializableWithoutMagicMethods::new()),
        Box::new(backtick_shell_operator::BacktickShellOperator::new()),
        Box::new(case_terminated_by_semicolon::CaseTerminatedBySemicolon::new()),
        Box::new(mktime_without_arguments::MktimeWithoutArguments::new()),
        Box::new(crypt_without_salt::CryptWithoutSalt::new()),
        Box::new(class_name_without_argument::ClassNameWithoutArgument::new()),
        Box::new(legacy_octal_literal::LegacyOctalLiteral::new()),
        Box::new(continue_targets_switch::ContinueTargetsSwitch::new()),
        Box::new(final_private_method::FinalPrivateMethod::new()),
        Box::new(fatal_user_error::FatalUserError::new()),
        Box::new(dynamic_property_creation::DynamicPropertyCreation::new()),
        Box::new(instance_method_called_statically::InstanceMethodCalledStatically::new()),
    ]
}

/// Operands, conditions and control flow that cannot be what was meant.
fn basics() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(duplicate_condition::DuplicateCondition::new()),
        Box::new(identical_branches::IdenticalBranches::new()),
        Box::new(duplicate_array_key::DuplicateArrayKey::new()),
        Box::new(duplicate_case::DuplicateCase::new()),
        Box::new(case_equal_to_earlier_case::CaseEqualToEarlierCase::new()),
        Box::new(constant_assignment_condition::ConstantAssignmentCondition::new()),
        Box::new(unreachable_code::UnreachableCode::new()),
        Box::new(stray_semicolon_body::StraySemicolonBody::new()),
        Box::new(wrong_loop_direction::WrongLoopDirection::new()),
        Box::new(low_precedence_assignment::LowPrecedenceAssignment::new()),
        Box::new(string_arithmetic::StringArithmetic::new()),
        Box::new(switch_fallthrough::SwitchFallthrough::new()),
    ]
}

/// Calls of PHP functions whose results or arguments are easy to get wrong.
fn library() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(builtin_argument_count::BuiltinArgumentCount::new()),
        Box::new(position_as_boolean::PositionAsBoolean::new()),
        Box::new(comparison_result_as_one::ComparisonResultAsOne::new()),
        Box::new(impossible_length_check::ImpossibleLengthCheck::new()),
        Box::new(ignored_result::IgnoredResult::new()),
        Box::new(sort_result_used::SortResultUsed::new()),
        Box::new(removed_function::RemovedFunction::new()),
        Box::new(parse_str_without_result::ParseStrWithoutResult::new()),
        Box::new(implode_argument_order::ImplodeArgumentOrder::new()),
        Box::new(format_arguments::FormatArguments::new()),
        Box::new(regex_delimiter::RegexDelimiter::new()),
        Box::new(regex_eval_modifier::RegexEvalModifier::new()),
        Box::new(assert_string_code::AssertStringCode::new()),
    ]
}

/// Classes, functions and their variables.
fn declarations() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(this_in_static_method::ThisInStaticMethod::new()),
        Box::new(abstract_method_in_concrete_class::AbstractMethodInConcreteClass::new()),
        Box::new(unthrown_exception::UnthrownException::new()),
        Box::new(finally_jump::FinallyJump::new()),
        Box::new(unreachable_catch::UnreachableCatch::new()),
        Box::new(constructor_return_value::ConstructorReturnValue::new()),
        Box::new(class_named_method::ClassNamedMethod::new()),
        Box::new(optional_before_required::OptionalBeforeRequired::new()),
        Box::new(undefined_variable::UndefinedVariable::new()),
        Box::new(unused_variable::UnusedVariable::new()),
        Box::new(unused_private_method::UnusedPrivateMethod::new()),
        Box::new(unused_private_property::UnusedPrivateProperty::new()),
        Box::new(duplicate_import::DuplicateImport::new()),
        Box::new(unused_import::UnusedImport::new()),
    ]
}

/// Request input reaching dangerous calls, and settings that weaken security.
fn security() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(sql_from_request::SqlFromRequest::new()),
        Box::new(command_from_request::CommandFromRequest::new()),
        Box::new(code_from_request::CodeFromRequest::new()),
        Box::new(include_from_request::IncludeFromRequest::new()),
        Box::new(unserialize_from_request::UnserializeFromRequest::new()),
        Box::new(echo_request_input::EchoRequestInput::new()),
        Box::new(redirect_from_request::RedirectFromRequest::new()),
        Box::new(path_from_request::PathFromRequest::new()),
        Box::new(regex_from_request::RegexFromRequest::new()),
        Box::new(regex_backtracking::RegexExponentialBacktracking::new()),
        Box::new(regex_backtracking::RegexPolynomialBacktracking::new()),
        Box::new(regex_backtracking::RegexBacktrackingOnInput::new()),
        Box::new(variables_from_request::VariablesFromRequest::new()),
        Box::new(tls_verification_disabled::TlsVerificationDisabled::new()),
        Box::new(weak_password_hash::WeakPasswordHash::new()),
        Box::new(weak_cipher::WeakCipher::new()),
        Box::new(predictable_secret::PredictableSecret::new()),
        Box::new(hardcoded_credential::HardcodedCredential::new()),
        Box::new(xml_external_entities::XmlExternalEntities::new()),
        Box::new(world_writable_permission::WorldWritablePermission::new()),
        Box::new(debug_output::DebugOutput::new()),
        Box::new(errors_displayed::ErrorsDisplayed::new()),
        Box::new(any_origin_allowed::AnyOriginAllowed::new()),
        Box::new(eval_call::EvalCall::new()),
        Box::new(cookie_without_protection::CookieWithoutProtection::new()),
    ]
}

/// Code that works but is harder to read, change or trust than it needs to be.
fn smells() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(error_suppression::ErrorSuppression::new()),
        Box::new(switch_without_default::SwitchWithoutDefault::new()),
        Box::new(empty_catch::EmptyCatch::new()),
        Box::new(rethrow_only_catch::RethrowOnlyCatch::new()),
        Box::new(redundant_boolean_conditional::RedundantBooleanConditional::new()),
        Box::new(boolean_literal_comparison::BooleanLiteralComparison::new()),
        Box::new(collapsible_if::CollapsibleIf::new()),
        Box::new(else_after_jump::ElseAfterJump::new()),
        Box::new(nested_conditional::NestedConditional::new()),
        Box::new(loose_equality::LooseEquality::new()),
        Box::new(loose_search::LooseSearch::new()),
        Box::new(global_statement::GlobalStatement::new()),
        Box::new(goto_statement::GotoStatement::new()),
        Box::new(exit_in_function::ExitInFunction::new()),
        Box::new(var_property::VarProperty::new()),
        Box::new(long_array_syntax::LongArraySyntax::new()),
        Box::new(uppercase_literal::UppercaseLiteral::new()),
        Box::new(closing_tag_at_end::ClosingTagAtEnd::new()),
        Box::new(dollar_brace_interpolation::DollarBraceInterpolation::new()),
        Box::new(count_in_loop_condition::CountInLoopCondition::new()),
        Box::new(empty_block::EmptyBlock::new()),
        Box::new(constant_condition::ConstantCondition::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(commented_out_code::CommentedOutCode::new()),
    ]
}

/// Maintainability metrics with configurable maximums.
fn metrics() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(function_length::FunctionLength::new()),
        Box::new(parameter_count::ParameterCount::new()),
        Box::new(nesting_depth::NestingDepth::new()),
        Box::new(cyclomatic_complexity::CyclomaticComplexity::new()),
        Box::new(boolean_expression_complexity::BooleanExpressionComplexity::new()),
        Box::new(file_length::FileLength::new()),
        Box::new(return_count::ReturnCount::new()),
        Box::new(method_count::MethodCount::new()),
    ]
}

/// Declarations of classes and their members that PHP rejects or that cannot work.
fn classes() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(duplicate_parameter::DuplicateParameter::new()),
        Box::new(duplicate_member::DuplicateMember::new()),
        Box::new(duplicate_enum_value::DuplicateEnumValue::new()),
        Box::new(magic_method_signature::MagicMethodSignature::new()),
        Box::new(invalid_readonly_property::InvalidReadonlyProperty::new()),
        Box::new(abstract_private_method::AbstractPrivateMethod::new()),
        Box::new(abstract_class_instantiated::AbstractClassInstantiated::new()),
        Box::new(parent_without_parent_class::ParentWithoutParentClass::new()),
        Box::new(value_returned_from_void::ValueReturnedFromVoid::new()),
        Box::new(static_property_via_instance::StaticPropertyViaInstance::new()),
        Box::new(undefined_method_on_this::UndefinedMethodOnThis::new()),
        Box::new(undefined_class_constant::UndefinedClassConstant::new()),
        Box::new(undeclared_property_read::UndeclaredPropertyRead::new()),
        Box::new(this_in_static_closure::ThisInStaticClosure::new()),
        Box::new(nested_named_function::NestedNamedFunction::new()),
        Box::new(exception_class_without_base::ExceptionClassWithoutBase::new()),
        Box::new(throw_in_destructor::ThrowInDestructor::new()),
        Box::new(override_only_calls_parent::OverrideOnlyCallsParent::new()),
        Box::new(unused_private_constant::UnusedPrivateConstant::new()),
        Box::new(unused_parameter::UnusedParameter::new()),
        Box::new(unused_captured_variable::UnusedCapturedVariable::new()),
        Box::new(captured_variable_modified::CapturedVariableModified::new()),
        Box::new(abstract_and_final::AbstractAndFinal::new()),
        Box::new(enum_property::EnumProperty::new()),
        Box::new(invalid_interface_method::InvalidInterfaceMethod::new()),
        Box::new(strict_types_not_first::StrictTypesNotFirst::new()),
        Box::new(duplicate_captured_variable::DuplicateCapturedVariable::new()),
        Box::new(self_outside_class::SelfOutsideClass::new()),
    ]
}

/// Comparisons, conversions and library calls that do not do what they seem to.
fn values() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(nan_comparison::NanComparison::new()),
        Box::new(float_equality::FloatEquality::new()),
        Box::new(negation_before_comparison::NegationBeforeComparison::new()),
        Box::new(concatenation_with_arithmetic::ConcatenationWithArithmetic::new()),
        Box::new(loose_hash_comparison::LooseHashComparison::new()),
        Box::new(loose_null_comparison::LooseNullComparison::new()),
        Box::new(haystack_not_array::HaystackNotArray::new()),
        Box::new(iso_year_with_month::IsoYearWithMonth::new()),
        Box::new(twelve_hour_without_meridiem::TwelveHourWithoutMeridiem::new()),
        Box::new(preg_quote_without_delimiter::PregQuoteWithoutDelimiter::new()),
        Box::new(identical_replacement::IdenticalReplacement::new()),
        Box::new(check_result_ignored::CheckResultIgnored::new()),
        Box::new(regex_for_literal::RegexForLiteral::new()),
        Box::new(format_without_placeholder::FormatWithoutPlaceholder::new()),
        Box::new(array_push_single::ArrayPushSingle::new()),
        Box::new(search_in_array_keys::SearchInArrayKeys::new()),
        Box::new(literal_concatenation::LiteralConcatenation::new()),
        Box::new(invalid_literal_argument::InvalidLiteralArgument::new()),
        Box::new(duplicate_match_arm::DuplicateMatchArm::new()),
        Box::new(invalid_named_arguments::InvalidNamedArguments::new()),
    ]
}

/// Loops, assignments and variables whose effect is lost or never ends.
fn flow() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(infinite_loop::InfiniteLoop::new()),
        Box::new(loop_runs_once::LoopRunsOnce::new()),
        Box::new(loop_condition_never_changes::LoopConditionNeverChanges::new()),
        Box::new(for_counter_modified_in_body::ForCounterModifiedInBody::new()),
        Box::new(foreach_reference_reused::ForeachReferenceReused::new()),
        Box::new(overwritten_assignment::OverwrittenAssignment::new()),
        Box::new(postfix_self_assignment::PostfixSelfAssignment::new()),
        Box::new(assignment_in_condition::AssignmentInCondition::new()),
        Box::new(array_merge_in_loop::ArrayMergeInLoop::new()),
        Box::new(query_in_loop::QueryInLoop::new()),
        Box::new(unconditional_recursion::UnconditionalRecursion::new()),
        Box::new(jump_outside_loop::JumpOutsideLoop::new()),
    ]
}

/// Request input reaching more kinds of dangerous calls.
fn inputs() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(mail_header_from_request::MailHeaderFromRequest::new()),
        Box::new(fetch_url_from_request::FetchUrlFromRequest::new()),
        Box::new(upload_client_name::UploadClientName::new()),
        Box::new(log_from_request::LogFromRequest::new()),
        Box::new(session_id_from_request::SessionIdFromRequest::new()),
        Box::new(class_from_request::ClassFromRequest::new()),
        Box::new(method_from_request::MethodFromRequest::new()),
        Box::new(mass_assignment_from_request::MassAssignmentFromRequest::new()),
        Box::new(column_name_from_request::ColumnNameFromRequest::new()),
        Box::new(option_name_from_request::OptionNameFromRequest::new()),
        Box::new(response_from_request::ResponseFromRequest::new()),
        Box::new(setting_from_request::SettingFromRequest::new()),
    ]
}

/// Cryptography, sessions, cookies and settings that weaken security.
fn settings() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(session_cookie_flag_disabled::SessionCookieFlagDisabled::new()),
        Box::new(session_id_in_url::SessionIdInUrl::new()),
        Box::new(remote_include_enabled::RemoteIncludeEnabled::new()),
        Box::new(errors_silenced_globally::ErrorsSilencedGlobally::new()),
        Box::new(weak_hash_function::WeakHashFunction::new()),
        Box::new(static_initialization_vector::StaticInitializationVector::new()),
        Box::new(hardcoded_encryption_key::HardcodedEncryptionKey::new()),
        Box::new(weak_rsa_key::WeakRsaKey::new()),
        Box::new(rsa_without_oaep::RsaWithoutOaep::new()),
        Box::new(weak_tls_version::WeakTlsVersion::new()),
        Box::new(weak_password_cost::WeakPasswordCost::new()),
        Box::new(cleartext_url_fetch::CleartextUrlFetch::new()),
        Box::new(cleartext_ftp::CleartextFtp::new()),
        Box::new(ldap_anonymous_bind::LdapAnonymousBind::new()),
        Box::new(csrf_protection_disabled::CsrfProtectionDisabled::new()),
        Box::new(permissive_umask::PermissiveUmask::new()),
        Box::new(predictable_temp_file::PredictableTempFile::new()),
        Box::new(unrestricted_unserialize::UnrestrictedUnserialize::new()),
        Box::new(dynamic_include::DynamicInclude::new()),
        Box::new(shell_command_call::ShellCommandCall::new()),
        Box::new(unescaped_shell_argument::UnescapedShellArgument::new()),
        Box::new(sql_built_by_concatenation::SqlBuiltByConcatenation::new()),
        Box::new(secret_compared_with_equals::SecretComparedWithEquals::new()),
        Box::new(constant_random_seed::ConstantRandomSeed::new()),
        Box::new(forwarded_ip_trusted::ForwardedIpTrusted::new()),
        Box::new(extract_call::ExtractCall::new()),
        Box::new(variable_variable::VariableVariable::new()),
        Box::new(hardcoded_ip_address::HardcodedIpAddress::new()),
        Box::new(debug_mode_enabled::DebugModeEnabled::new()),
        Box::new(cors_origin_from_request::CorsOriginFromRequest::new()),
    ]
}

/// Misuse of the `WordPress`, Laravel and Symfony APIs.
fn frameworks() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(env_outside_config::EnvOutsideConfig::new()),
        Box::new(model_unguarded::ModelUnguarded::new()),
        Box::new(prepare_without_placeholders::PrepareWithoutPlaceholders::new()),
        Box::new(rest_route_without_permission::RestRouteWithoutPermission::new()),
        Box::new(main_query_replaced::MainQueryReplaced::new()),
        Box::new(unbounded_posts_query::UnboundedPostsQuery::new()),
        Box::new(redirect_without_exit::RedirectWithoutExit::new()),
        Box::new(all_proxies_trusted::AllProxiesTrusted::new()),
        Box::new(raw_query_fragment_concatenation::RawQueryFragmentConcatenation::new()),
        Box::new(ajax_handler_without_nonce::AjaxHandlerWithoutNonce::new()),
        Box::new(ajax_handler_without_capability::AjaxHandlerWithoutCapability::new()),
        Box::new(wp_repair_enabled::WpRepairEnabled::new()),
        Box::new(wp_unfiltered_uploads::WpUnfilteredUploads::new()),
        Box::new(wp_hardening_disabled::WpHardeningDisabled::new()),
        Box::new(wp_auto_update_disabled::WpAutoUpdateDisabled::new()),
        Box::new(wp_weak_secret_key::WpWeakSecretKey::new()),
        Box::new(wp_constant_after_settings::WpConstantAfterSettings::new()),
        Box::new(wp_misspelled_constant::WpMisspelledConstant::new()),
    ]
}

/// How exceptions are thrown and caught.
fn errors() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(catch_generic_exception::CatchGenericException::new()),
        Box::new(throw_generic_exception::ThrowGenericException::new()),
        Box::new(exception_cause_dropped::ExceptionCauseDropped::new()),
        Box::new(exception_without_message::ExceptionWithoutMessage::new()),
        Box::new(unused_catch_variable::UnusedCatchVariable::new()),
        Box::new(unqualified_catch_in_namespace::UnqualifiedCatchInNamespace::new()),
        Box::new(throw_in_finally::ThrowInFinally::new()),
    ]
}

/// Naming, layout and idioms, for teams that want one way of writing PHP.
fn style() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(member_without_visibility::MemberWithoutVisibility::new()),
        Box::new(class_name_case::ClassNameCase::new()),
        Box::new(method_name_case::MethodNameCase::new()),
        Box::new(constant_name_case::ConstantNameCase::new()),
        Box::new(multiple_classes_per_file::MultipleClassesPerFile::new()),
        Box::new(class_file_name_mismatch::ClassFileNameMismatch::new()),
        Box::new(trailing_whitespace::TrailingWhitespace::new()),
        Box::new(tab_indentation::TabIndentation::new()),
        Box::new(line_length::LineLength::new()),
        Box::new(missing_final_newline::MissingFinalNewline::new()),
        Box::new(multiple_statements_per_line::MultipleStatementsPerLine::new()),
        Box::new(control_without_braces::ControlWithoutBraces::new()),
        Box::new(keyword_case::KeywordCase::new()),
        Box::new(empty_statement::EmptyStatement::new()),
        Box::new(short_ternary::ShortTernary::new()),
        Box::new(useless_return::UselessReturn::new()),
        Box::new(function_alias::FunctionAlias::new()),
        Box::new(isset_ternary::IssetTernary::new()),
        Box::new(compound_assignment::CompoundAssignment::new()),
        Box::new(is_null_call::IsNullCall::new()),
        Box::new(call_user_func_literal::CallUserFuncLiteral::new()),
        Box::new(func_get_args_call::FuncGetArgsCall::new()),
        Box::new(list_syntax::ListSyntax::new()),
        Box::new(missing_strict_types::MissingStrictTypes::new()),
        Box::new(position_check_for_contains::PositionCheckForContains::new()),
        Box::new(globals_array_access::GlobalsArrayAccess::new()),
        Box::new(switch_too_few_cases::SwitchTooFewCases::new()),
        Box::new(else_if_spacing::ElseIfSpacing::new()),
        Box::new(missing_return_type::MissingReturnType::new()),
        Box::new(missing_parameter_type::MissingParameterType::new()),
        Box::new(missing_property_type::MissingPropertyType::new()),
        Box::new(boolean_flag_parameter::BooleanFlagParameter::new()),
        Box::new(yoda_condition::YodaCondition::new()),
        Box::new(magic_number::MagicNumber::new()),
        Box::new(repeated_string_literal::RepeatedStringLiteral::new()),
        Box::new(parameter_reassigned::ParameterReassigned::new()),
        Box::new(missing_parent_constructor_call::MissingParentConstructorCall::new()),
        Box::new(empty_function_body::EmptyFunctionBody::new()),
        Box::new(double_quotes_without_interpolation::DoubleQuotesWithoutInterpolation::new()),
    ]
}

/// More maintainability metrics with configurable maximums.
fn sizes() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(class_length::ClassLength::new()),
        Box::new(property_count::PropertyCount::new()),
        Box::new(cognitive_complexity::CognitiveComplexity::new()),
        Box::new(class_dependency_count::ClassDependencyCount::new()),
    ]
}

/// What the patterns given to the `preg_*` functions say, read as PCRE reads them.
fn regexes() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(regex_empty_repeat::RegexEmptyRepeat::new()),
        Box::new(regex_duplicate_alternative::RegexDuplicateAlternative::new()),
        Box::new(regex_unmatchable_anchor::RegexUnmatchableAnchor::new()),
        Box::new(regex_anchor_binds_one_alternative::RegexAnchorBindsOneAlternative::new()),
        Box::new(regex_unmatched_backreference::RegexUnmatchedBackreference::new()),
        Box::new(regex_contradictory_lookahead::RegexContradictoryLookahead::new()),
        Box::new(regex_possessive_starves::RegexPossessiveStarves::new()),
        Box::new(grapheme_in_regex_class::GraphemeInRegexClass::new()),
        Box::new(regex_empty_alternative::RegexEmptyAlternative::new()),
        Box::new(regex_multibyte_without_utf::RegexMultibyteWithoutUtf::new()),
        Box::new(regex_replacement_missing_group::RegexReplacementMissingGroup::new()),
        Box::new(regex_lazy_at_end::RegexLazyAtEnd::new()),
        Box::new(regex_duplicate_class_member::RegexDuplicateClassMember::new()),
        Box::new(regex_empty_group::RegexEmptyGroup::new()),
        Box::new(regex_single_member_class::RegexSingleMemberClass::new()),
        Box::new(regex_char_alternation::RegexCharAlternation::new()),
        Box::new(regex_redundant_group::RegexRedundantGroup::new()),
        Box::new(regex_redundant_quantifier::RegexRedundantQuantifier::new()),
        Box::new(regex_repeated_spaces::RegexRepeatedSpaces::new()),
        Box::new(regex_verbose_construct::RegexVerboseConstruct::new()),
        Box::new(reluctant_any_before_delimiter::ReluctantAnyBeforeDelimiter::new()),
        Box::new(complex_regex::ComplexRegex::new()),
    ]
}

fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo::new("php", name, tier, level, tags, summary)
}

fn info_with(name: &str, tier: Tier, tags: &[&str], summary: &str, params: &[(&str, i64, &str)]) -> RuleInfo {
    info(name, tier, Level::Warning, tags, summary).with_params(
        params.iter().map(|&(name, default, description)| (name, ParamValue::Integer(default), description)),
    )
}

/// The variables of every function of the file, shared by the rules that ask.
fn scopes(cx: &Context<'_>) -> Rc<Scopes> {
    let functions: Vec<_> =
        scope::KINDS.into_iter().flat_map(|k| cx.nodes_of(k)).map(tx0_syntax::SyntaxNode::id).collect();
    cx.shared(|tree| scope::build(tree, functions))
}

/// Reports request input that reaches `expr`, an argument of `sink`, naming what it
/// reaches.
fn report_input(cx: &mut Context<'_>, sink: SyntaxNode<'_>, expr: SyntaxNode<'_>, what: &str, advice: &str) {
    let Some(source) = crate::taint::input(cx, expr) else { return };
    let text = snippet(source);
    cx.report(sink, format!("request input from `{text}` reaches {what}"))
        .label(source, "the input")
        .note(advice.to_owned())
        .emit();
}
