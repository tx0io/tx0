//! The rules of the JavaScript and TypeScript pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod array_callback_return;
mod arrow_bind;
mod async_foreach_callback;
mod async_promise_executor;
mod async_without_await;
mod await_in_loop;
mod await_plain_value;
mod boxed_primitive;
mod builtin_prototype_change;
mod callback_this;
mod cond_assign;
mod constant_binary_expression;
mod constructor_adds_nothing;
mod declaration_reassign;
mod delete_variable;
mod derived_constructor_super;
mod duplicate_case;
mod duplicate_class_member;
mod duplicate_condition;
mod duplicate_key;
mod duplicate_parameter;
mod dynamic_scope_with;
mod empty_block;
mod empty_catch;
mod eqeqeq;
mod fallthrough;
mod generator_without_yield;
mod getter_without_return;
mod global_assign;
mod identical_branches;
mod identical_operands;
mod instance_replaced_by_return;
mod leftover_debugger;
mod legacy_introspection;
mod loss_of_precision;
mod namespace_object_call;
mod nan_equality_test;
mod negative_zero_comparison;
mod new_non_constructor;
mod no_var;
mod pattern_binds_nothing;
mod prefer_const;
mod promise_as_condition;
mod promise_executor_return;
mod read_only_assign;
mod redundant_return_await;
mod reject_with_non_error;
mod return_skips_catch;
mod self_assignment;
mod self_comparison;
mod setter_value_discarded;
mod sparse_array;
mod swapped_assign_operator;
mod template_in_string;
mod typeof_comparison;
mod unawaited_async_call;
mod unexpected_multiline;
mod unreachable_code;
mod unsafe_finally;
mod unsafe_negation;
mod unsafe_optional_chaining;
mod unthrown_error;
mod useless_catch;
mod useless_expression;
mod wrong_loop_direction;

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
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
        Box::new(constructor_adds_nothing::ConstructorAddsNothing::new()),
        Box::new(arrow_bind::ArrowBind::new()),
        Box::new(callback_this::CallbackThis::new()),
        Box::new(boxed_primitive::BoxedPrimitive::new()),
        Box::new(namespace_object_call::NamespaceObjectCall::new()),
        Box::new(builtin_prototype_change::BuiltinPrototypeChange::new()),
        Box::new(legacy_introspection::LegacyIntrospection::new()),
        Box::new(generator_without_yield::GeneratorWithoutYield::new()),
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
