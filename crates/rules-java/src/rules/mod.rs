//! The rules of the Java pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod abs_of_hash;
mod array_equals;
mod array_to_string;
mod atomic_equals;
mod bool_literal_comparison;
mod boxed_identity;
mod boxing_constructor;
mod broad_throw;
mod catch_null_pointer;
mod catch_rethrow;
mod catch_throwable;
mod char_as_capacity;
mod clone_without_super;
mod compare_to_constant;
mod constant_overflow;
mod diamond;
mod duplicate_condition;
mod empty_catch;
mod equals_null;
mod equals_overload;
mod equals_unrelated_type;
mod equals_without_hashcode;
mod finalize_call;
mod finalize_override;
mod finalize_without_super;
mod finally_jump;
mod format_arguments;
mod generic_throws;
mod has_next_calls_next;
mod hashcode_without_equals;
mod identical_branches;
mod identical_operands;
mod ignored_result;
mod inexact_bigdecimal_literal;
mod integer_division;
mod lock_on_get_class;
mod lock_on_lock_object;
mod lock_on_value;
mod lost_exception_cause;
mod misspelled_object_method;
mod monitor_on_thread;
mod monitor_without_lock;
mod nan_check;
mod negative_size_check;
mod notify_one;
mod null_from_to_string;
mod optional_null_comparison;
mod print_stack_trace;
mod reference_comparison;
mod self_assignment;
mod shared_unsafe_instance;
mod shift_range;
mod sleep_while_locked;
mod split_metacharacter;
mod string_identity;
mod swallowed_interrupt;
mod swapped_assign_operator;
mod thread_run;
mod thread_without_task;
mod throw_in_finally;
mod unlock_outside_finally;
mod unsafe_lazy_init;
mod unthrown_exception;
mod volatile_compound;
mod wait_outside_loop;
mod wrong_loop_direction;
mod zero_core_threads;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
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
    ]
}

/// Metadata of a rule in the `tx0/java` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/java:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
    }
}
