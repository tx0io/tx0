//! The rules of the Go pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod append_nothing;
mod atomic_result_assigned;
mod bool_literal_comparison;
mod busy_wait;
mod compare_new_error;
mod context_field;
mod context_key_basic_type;
mod context_not_first;
mod copied_lock;
mod defer_before_error_check;
mod defer_in_loop;
mod discarded_result;
mod duplicate_case;
mod duplicate_condition;
mod empty_critical_section;
mod empty_error_check;
mod error_message_style;
mod error_not_wrapped;
mod errors_as_target;
mod errors_new_sprintf;
mod exit_skips_defer;
mod fatal_in_goroutine;
mod file_not_closed;
mod foreign_time_layout;
mod fresh_context_with_parameter;
mod function_compared_with_nil;
mod goroutine_stuck_sending;
mod http_error_without_return;
mod identical_arguments;
mod identical_branches;
mod identical_operands;
mod ignored_error;
mod impossible_sign_check;
mod ineffective_recover;
mod lost_cancel;
mod mergeable_cases;
mod mismatched_unlock;
mod nil_context;
mod nil_dereference;
mod printf;
mod redundant_break;
mod reflect_value_equality;
mod regexp_in_loop;
mod replace_count_zero;
mod response_body_not_closed;
mod return_nil_error;
mod rows_error_unchecked;
mod rows_not_closed;
mod self_assignment;
mod sentinel_error_equality;
mod sleep_without_unit;
mod split_count_zero;
mod strings_index_gt_zero;
mod struct_tag;
mod swapped_assign_operator;
mod time_sub_now;
mod transaction_not_rolled_back;
mod trim_cutset_repeats;
mod unbuffered_signal_channel;
mod unchecked_close_write;
mod unreachable_code;
mod use_after_close;
mod waitgroup_add_in_goroutine;
mod writer_not_flushed;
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
        Box::new(http_error_without_return::HttpErrorWithoutReturn::new()),
        Box::new(response_body_not_closed::ResponseBodyNotClosed::new()),
        Box::new(rows_error_unchecked::RowsErrorUnchecked::new()),
        Box::new(rows_not_closed::RowsNotClosed::new()),
        Box::new(transaction_not_rolled_back::TransactionNotRolledBack::new()),
        Box::new(writer_not_flushed::WriterNotFlushed::new()),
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
