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
mod case_only_name_clash;
mod class_attribute_name_style;
mod class_name_style;
mod classmethod_first_parameter;
mod complex_class;
mod exception_name_suffix;
mod first_parameter_not_self;
mod fstring_in_fstring;
mod function_name_style;
mod long_line;
mod many_instance_attributes;
mod member_named_after_class;
mod method_name_style;
mod module_name_style;
mod parameter_name_style;
mod tangled_function;
mod too_many_locals;
mod type_variable_name_mismatch;
mod undocumented_class;
mod undocumented_function;
mod undocumented_module;
mod variable_name_style;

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
        Box::new(first_parameter_not_self::FirstParameterNotSelf::new()),
        Box::new(classmethod_first_parameter::ClassmethodFirstParameter::new()),
        Box::new(case_only_name_clash::CaseOnlyNameClash::new()),
        Box::new(member_named_after_class::MemberNamedAfterClass::new()),
        Box::new(ambiguous_name::AmbiguousName::new()),
        Box::new(exception_name_suffix::ExceptionNameSuffix::new()),
        Box::new(undocumented_module::UndocumentedModule::new()),
        Box::new(undocumented_class::UndocumentedClass::new()),
        Box::new(undocumented_function::UndocumentedFunction::new()),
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
