//! The rules of the Python pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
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

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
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
