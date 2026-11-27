//! The rules of the Python pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_rule::Rule;

mod assert_tuple;
mod bare_except;
mod duplicate_condition;
mod duplicate_dict_key;
mod finally_control_flow;
mod fstring_without_placeholders;
mod identical_branches;
mod identical_operands;
mod init_return_value;
mod is_literal;
mod mutable_default_argument;
mod none_comparison;
mod percent_format;
mod raise_not_implemented;
mod redefined_function;
mod self_assignment;
mod unraised_exception;
mod unreachable_code;

// Code smells, maintainability metrics, conventions and security patterns.
mod ambiguous_name;
mod any_annotation;
mod bool_literal_comparison;
mod case_only_name_clash;
mod class_attribute_name_style;
mod class_name_style;
mod complex_class;
mod consecutive_appends;
mod constant_iv;
mod constant_key_comprehension;
mod constant_salt;
mod cookie_without_flags;
mod copying_comprehension;
mod cors_any_origin;
mod csrf_check_off;
mod default_fixture_scope;
mod defaultdict_factory_keyword;
mod deprecated_logger_warn;
mod disabled_code_comment;
mod django_debug_setting;
mod django_form_all_fields;
mod django_locals_context;
mod django_model_without_str;
mod django_nullable_text_field;
mod duplicate_function_body;
mod duplicate_import;
mod duplicate_parametrize_case;
mod duplicate_string_literal;
mod eager_any_all;
mod eager_log_formatting;
mod empty_collection_call;
mod environ_copy_still_live;
mod eq_without_hash;
mod error_log_without_traceback;
mod exact_type_test;
mod exception_name_suffix;
mod explicit_super_arguments;
mod fstring_in_fstring;
mod function_name_style;
mod global_statement;
mod hardcoded_ip_address;
mod if_return_bool;
mod incomplete_ordering;
mod lambda_assignment;
mod late_module_import;
mod legacy_typing_generic;
mod legacy_union_syntax;
mod length_test_against_zero;
mod long_line;
mod loop_yield_delegation;
mod lxml_entity_expansion;
mod many_instance_attributes;
mod mark_safe_formatted;
mod member_named_after_class;
mod method_could_be_static;
mod method_name_style;
mod missing_final_newline;
mod missing_parameter_annotation;
mod missing_return_annotation;
mod mock_check_without_assert;
mod module_name_style;
mod multiple_imports_per_line;
mod multiple_statements_per_line;
mod naive_datetime_now;
mod negated_comparison;
mod open_without_encoding;
mod parameter_name_style;
mod parenthesized_condition;
mod pytest_yield_fixture;
mod pytz_tzinfo_argument;
mod regex_case_range_gap;
mod regex_char_alternation;
mod regex_duplicate_class_member;
mod regex_empty_alternative;
mod regex_empty_group;
mod regex_plain_substitution;
mod regex_repeated_spaces;
mod regex_single_char_class;
mod regex_verbose_quantifier;
mod removed_numpy_alias;
mod removed_stdlib_module;
mod removed_unittest_alias;
mod repeated_prefix_test;
mod silent_exception_handler;
mod skip_without_reason;
mod ssh_unknown_host_accepted;
mod subprocess_run_unchecked;
mod tab_indentation;
mod tangled_function;
mod tar_extract_without_filter;
mod too_many_locals;
mod type_variable_name_mismatch;
mod undocumented_class;
mod undocumented_function;
mod undocumented_module;
mod unlisted_star_import;
mod vague_test_assertion;
mod variable_name_style;
mod whitespace_at_line_end;
mod write_only_private_field;
mod zip_without_strict;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules: Vec<Box<dyn Rule>> = vec![
        Box::new(is_literal::IsLiteral::new()),
        Box::new(assert_tuple::AssertTuple::new()),
        Box::new(duplicate_dict_key::DuplicateDictKey::new()),
        Box::new(finally_control_flow::FinallyControlFlow::new()),
        Box::new(percent_format::PercentFormat::new()),
        Box::new(raise_not_implemented::RaiseNotImplemented::new()),
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(unreachable_code::UnreachableCode::new()),
        Box::new(redefined_function::RedefinedFunction::new()),
        Box::new(duplicate_condition::DuplicateCondition::new()),
        Box::new(identical_branches::IdenticalBranches::new()),
        Box::new(unraised_exception::UnraisedException::new()),
        Box::new(init_return_value::InitReturnValue::new()),
        Box::new(mutable_default_argument::MutableDefaultArgument::new()),
        Box::new(bare_except::BareExcept::new()),
        Box::new(fstring_without_placeholders::FstringWithoutPlaceholders::new()),
        Box::new(none_comparison::NoneComparison::new()),
    ];
    rules.extend(quality());
    rules
}

/// The rules for code smells, maintainability metrics, conventions and security patterns.
#[allow(clippy::too_many_lines, reason = "a list with one line per rule")]
fn quality() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(tangled_function::TangledFunction::new()),
        Box::new(complex_class::ComplexClass::new()),
        Box::new(long_line::LongLine::new()),
        Box::new(too_many_locals::TooManyLocals::new()),
        Box::new(fstring_in_fstring::FstringInFstring::new()),
        Box::new(many_instance_attributes::ManyInstanceAttributes::new()),
        Box::new(function_name_style::FunctionNameStyle::new()),
        Box::new(method_name_style::MethodNameStyle::new()),
        Box::new(class_name_style::ClassNameStyle::new()),
        Box::new(variable_name_style::VariableNameStyle::new()),
        Box::new(parameter_name_style::ParameterNameStyle::new()),
        Box::new(class_attribute_name_style::ClassAttributeNameStyle::new()),
        Box::new(module_name_style::ModuleNameStyle::new()),
        Box::new(type_variable_name_mismatch::TypeVariableNameMismatch::new()),
        Box::new(case_only_name_clash::CaseOnlyNameClash::new()),
        Box::new(member_named_after_class::MemberNamedAfterClass::new()),
        Box::new(ambiguous_name::AmbiguousName::new()),
        Box::new(exception_name_suffix::ExceptionNameSuffix::new()),
        Box::new(undocumented_module::UndocumentedModule::new()),
        Box::new(undocumented_class::UndocumentedClass::new()),
        Box::new(undocumented_function::UndocumentedFunction::new()),
        Box::new(copying_comprehension::CopyingComprehension::new()),
        Box::new(eager_any_all::EagerAnyAll::new()),
        Box::new(empty_collection_call::EmptyCollectionCall::new()),
        Box::new(constant_key_comprehension::ConstantKeyComprehension::new()),
        Box::new(repeated_prefix_test::RepeatedPrefixTest::new()),
        Box::new(lambda_assignment::LambdaAssignment::new()),
        Box::new(exact_type_test::ExactTypeTest::new()),
        Box::new(defaultdict_factory_keyword::DefaultdictFactoryKeyword::new()),
        Box::new(loop_yield_delegation::LoopYieldDelegation::new()),
        Box::new(negated_comparison::NegatedComparison::new()),
        Box::new(parenthesized_condition::ParenthesizedCondition::new()),
        Box::new(bool_literal_comparison::BoolLiteralComparison::new()),
        Box::new(if_return_bool::IfReturnBool::new()),
        Box::new(naive_datetime_now::NaiveDatetimeNow::new()),
        Box::new(pytz_tzinfo_argument::PytzTzinfoArgument::new()),
        Box::new(removed_numpy_alias::RemovedNumpyAlias::new()),
        Box::new(deprecated_logger_warn::DeprecatedLoggerWarn::new()),
        Box::new(error_log_without_traceback::ErrorLogWithoutTraceback::new()),
        Box::new(eager_log_formatting::EagerLogFormatting::new()),
        Box::new(open_without_encoding::OpenWithoutEncoding::new()),
        Box::new(subprocess_run_unchecked::SubprocessRunUnchecked::new()),
        Box::new(removed_stdlib_module::RemovedStdlibModule::new()),
        Box::new(removed_unittest_alias::RemovedUnittestAlias::new()),
        Box::new(mock_check_without_assert::MockCheckWithoutAssert::new()),
        Box::new(pytest_yield_fixture::PytestYieldFixture::new()),
        Box::new(default_fixture_scope::DefaultFixtureScope::new()),
        Box::new(duplicate_parametrize_case::DuplicateParametrizeCase::new()),
        Box::new(vague_test_assertion::VagueTestAssertion::new()),
        Box::new(skip_without_reason::SkipWithoutReason::new()),
        Box::new(django_nullable_text_field::DjangoNullableTextField::new()),
        Box::new(django_locals_context::DjangoLocalsContext::new()),
        Box::new(django_form_all_fields::DjangoFormAllFields::new()),
        Box::new(django_model_without_str::DjangoModelWithoutStr::new()),
        Box::new(regex_empty_group::RegexEmptyGroup::new()),
        Box::new(regex_empty_alternative::RegexEmptyAlternative::new()),
        Box::new(regex_duplicate_class_member::RegexDuplicateClassMember::new()),
        Box::new(regex_case_range_gap::RegexCaseRangeGap::new()),
        Box::new(regex_single_char_class::RegexSingleCharClass::new()),
        Box::new(regex_verbose_quantifier::RegexVerboseQuantifier::new()),
        Box::new(regex_repeated_spaces::RegexRepeatedSpaces::new()),
        Box::new(regex_char_alternation::RegexCharAlternation::new()),
        Box::new(regex_plain_substitution::RegexPlainSubstitution::new()),
        Box::new(lxml_entity_expansion::LxmlEntityExpansion::new()),
        Box::new(cookie_without_flags::CookieWithoutFlags::new()),
        Box::new(cors_any_origin::CorsAnyOrigin::new()),
        Box::new(csrf_check_off::CsrfCheckOff::new()),
        Box::new(tar_extract_without_filter::TarExtractWithoutFilter::new()),
        Box::new(constant_salt::ConstantSalt::new()),
        Box::new(constant_iv::ConstantIv::new()),
        Box::new(hardcoded_ip_address::HardcodedIpAddress::new()),
        Box::new(ssh_unknown_host_accepted::SshUnknownHostAccepted::new()),
        Box::new(mark_safe_formatted::MarkSafeFormatted::new()),
        Box::new(django_debug_setting::DjangoDebugSetting::new()),
        Box::new(unlisted_star_import::UnlistedStarImport::new()),
        Box::new(duplicate_import::DuplicateImport::new()),
        Box::new(multiple_imports_per_line::MultipleImportsPerLine::new()),
        Box::new(late_module_import::LateModuleImport::new()),
        Box::new(whitespace_at_line_end::WhitespaceAtLineEnd::new()),
        Box::new(missing_final_newline::MissingFinalNewline::new()),
        Box::new(multiple_statements_per_line::MultipleStatementsPerLine::new()),
        Box::new(tab_indentation::TabIndentation::new()),
        Box::new(disabled_code_comment::DisabledCodeComment::new()),
        Box::new(duplicate_string_literal::DuplicateStringLiteral::new()),
        Box::new(global_statement::GlobalStatement::new()),
        Box::new(method_could_be_static::MethodCouldBeStatic::new()),
        Box::new(duplicate_function_body::DuplicateFunctionBody::new()),
        Box::new(write_only_private_field::WriteOnlyPrivateField::new()),
        Box::new(legacy_union_syntax::LegacyUnionSyntax::new()),
        Box::new(legacy_typing_generic::LegacyTypingGeneric::new()),
        Box::new(any_annotation::AnyAnnotation::new()),
        Box::new(missing_return_annotation::MissingReturnAnnotation::new()),
        Box::new(missing_parameter_annotation::MissingParameterAnnotation::new()),
        Box::new(silent_exception_handler::SilentExceptionHandler::new()),
        Box::new(eq_without_hash::EqWithoutHash::new()),
        Box::new(incomplete_ordering::IncompleteOrdering::new()),
        Box::new(environ_copy_still_live::EnvironCopyStillLive::new()),
        Box::new(zip_without_strict::ZipWithoutStrict::new()),
        Box::new(explicit_super_arguments::ExplicitSuperArguments::new()),
        Box::new(length_test_against_zero::LengthTestAgainstZero::new()),
        Box::new(consecutive_appends::ConsecutiveAppends::new()),
    ]
}

/// Metadata of a rule in the `tx0/python` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/python:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
    }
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
    RuleInfo {
        params: params
            .iter()
            .map(|(name, default, description)| Param {
                name: (*name).to_owned(),
                default: default.clone(),
                description: (*description).to_owned(),
            })
            .collect(),
        ..info(name, tier, level, tags, summary)
    }
}
