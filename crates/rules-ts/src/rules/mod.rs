//! The rules of the JavaScript and TypeScript pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod array_callback_return;
mod async_promise_executor;
mod await_in_loop;
mod cond_assign;
mod constant_binary_expression;
mod delete_variable;
mod duplicate_case;
mod duplicate_class_member;
mod duplicate_condition;
mod duplicate_key;
mod duplicate_parameter;
mod eqeqeq;
mod fallthrough;
mod identical_branches;
mod identical_operands;
mod loss_of_precision;
mod nan_comparison;
mod negative_zero_comparison;
mod new_non_constructor;
mod no_var;
mod prefer_const;
mod self_assignment;
mod self_comparison;
mod sparse_array;
mod swapped_assign_operator;
mod typeof_comparison;
mod unreachable_code;
mod unsafe_finally;
mod unsafe_negation;
mod unthrown_error;
mod wrong_loop_direction;

// Maintainability, conventions and security patterns.
mod bare_block;
mod boolean_return_wrapped;
mod boolean_ternary;
mod branch_count;
mod calls;
mod case_count;
mod class_member_count;
mod collapsible_if;
mod comma_sequence;
mod deep_function_nesting;
mod default_before_case;
mod else_if_without_else;
mod file_length;
mod label_on_non_loop;
mod line_length;
mod logical_operator_count;
mod lonely_if_in_else;
mod long_function_body;
mod negated_if_with_else;
mod nested_conditional_expression;
mod nesting_depth;
mod nesting_weighted_complexity;
mod parameter_count;
mod pointless_final_jump;
mod redundant_boolean_cast;
mod return_count;
mod return_of_fresh_variable;
mod shape;
mod switch_in_switch;
mod switch_without_default;
mod template_in_template;
mod tiny_switch;
mod undefined_initializer;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules: Vec<Box<dyn Rule>> = vec![
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(unreachable_code::UnreachableCode::new()),
        Box::new(duplicate_case::DuplicateCase::new()),
        Box::new(duplicate_condition::DuplicateCondition::new()),
        Box::new(duplicate_key::DuplicateKey::new()),
        Box::new(duplicate_class_member::DuplicateClassMember::new()),
        Box::new(nan_comparison::NanComparison::new()),
        Box::new(typeof_comparison::TypeofComparison::new()),
        Box::new(negative_zero_comparison::NegativeZeroComparison::new()),
        Box::new(unsafe_finally::UnsafeFinally::new()),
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
        Box::new(self_comparison::SelfComparison::new()),
        Box::new(prefer_const::PreferConst::new()),
        Box::new(no_var::NoVar::new()),
        Box::new(eqeqeq::Eqeqeq::new()),
    ];
    rules.extend(maintainability());
    rules
}

/// The rules for maintainability, conventions and security patterns.
fn maintainability() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(long_function_body::LongFunctionBody::new()),
        Box::new(parameter_count::ParameterCount::new()),
        Box::new(nesting_depth::NestingDepth::new()),
        Box::new(branch_count::BranchCount::new()),
        Box::new(nesting_weighted_complexity::NestingWeightedComplexity::new()),
        Box::new(logical_operator_count::LogicalOperatorCount::new()),
        Box::new(return_count::ReturnCount::new()),
        Box::new(file_length::FileLength::new()),
        Box::new(case_count::CaseCount::new()),
        Box::new(deep_function_nesting::DeepFunctionNesting::new()),
        Box::new(line_length::LineLength::new()),
        Box::new(class_member_count::ClassMemberCount::new()),
        Box::new(nested_conditional_expression::NestedConditionalExpression::new()),
        Box::new(switch_in_switch::SwitchInSwitch::new()),
        Box::new(template_in_template::TemplateInTemplate::new()),
        Box::new(collapsible_if::CollapsibleIf::new()),
        Box::new(lonely_if_in_else::LonelyIfInElse::new()),
        Box::new(else_if_without_else::ElseIfWithoutElse::new()),
        Box::new(switch_without_default::SwitchWithoutDefault::new()),
        Box::new(default_before_case::DefaultBeforeCase::new()),
        Box::new(tiny_switch::TinySwitch::new()),
        Box::new(boolean_return_wrapped::BooleanReturnWrapped::new()),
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

/// Metadata of a rule in the `tx0/ts` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/ts:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
    }
}
