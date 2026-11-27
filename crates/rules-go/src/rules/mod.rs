//! The rules of the Go pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod bool_literal_comparison;
mod compare_new_error;
mod copied_lock;
mod defer_before_error_check;
mod defer_in_loop;
mod duplicate_case;
mod duplicate_condition;
mod empty_error_check;
mod errors_new_sprintf;
mod fatal_in_goroutine;
mod identical_branches;
mod identical_operands;
mod lost_cancel;
mod mergeable_cases;
mod nil_dereference;
mod printf;
mod redundant_break;
mod regexp_in_loop;
mod replace_count_zero;
mod self_assignment;
mod sleep_without_unit;
mod strings_index_gt_zero;
mod struct_tag;
mod swapped_assign_operator;
mod time_sub_now;
mod unchecked_close_write;
mod unreachable_code;
mod waitgroup_add_in_goroutine;
mod wrong_loop_direction;
mod wrong_loop_variable;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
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
        Box::new(printf::Printf::new()),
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
    ]
}

/// Metadata of a rule in the `tx0/go` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/go:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
    }
}
