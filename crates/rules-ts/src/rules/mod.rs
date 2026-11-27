//! The rules of the JavaScript and TypeScript pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod accessor_recursion;
mod angle_bracket_assertion;
mod array_callback_return;
mod arrow_bind;
mod async_foreach_callback;
mod async_promise_executor;
mod async_without_await;
mod await_in_loop;
mod await_plain_value;
mod bang_after_optional_chain;
mod bitwise_logic;
mod boxed_primitive;
mod builtin_prototype_change;
mod call_of_non_function;
mod callback_over_holes;
mod callback_this;
mod case_scoped_declaration;
mod case_with_logical_operator;
mod cast_through_unknown;
mod comment_in_jsx_text;
mod compare_to_true_false;
mod cond_assign;
mod conditional_hook_call;
mod constant_binary_expression;
mod constructor_adds_nothing;
mod declaration_reassign;
mod delete_variable;
mod derived_constructor_super;
mod discarded_new_value;
mod duplicate_case;
mod duplicate_class_member;
mod duplicate_condition;
mod duplicate_key;
mod duplicate_parameter;
mod dynamic_scope_with;
mod element_content_conflict;
mod empty_block;
mod empty_catch;
mod empty_if_body;
mod empty_interface;
mod endless_loop;
mod enum_value_clash;
mod eqeqeq;
mod eval_like_call;
mod explicit_any;
mod export_never_imported;
mod extra_call_arguments;
mod fallthrough;
mod foreach_result_used;
mod generator_without_yield;
mod getter_without_return;
mod global_assign;
mod glued_quoted_strings;
mod html_string_sink;
mod identical_branches;
mod identical_operands;
mod import_cycle;
mod import_name_not_exported;
mod impossible_length_check;
mod index_as_key;
mod index_of_misuse;
mod instance_replaced_by_return;
mod interface_constructor_method;
mod leftover_debugger;
mod legacy_introspection;
mod legacy_module_keyword;
mod legacy_ref_name;
mod let_annotation_repeats_literal;
mod list_item_without_key;
mod literal_widening_assertion;
mod loop_runs_once;
mod loop_update_mismatch;
mod loss_of_precision;
mod lost_increment;
mod membership_test_misuse;
mod namespace_object_call;
mod nan_equality_test;
mod needless_fragment;
mod needless_non_null;
mod negated_equality_operand;
mod negative_zero_comparison;
mod new_non_constructor;
mod no_var;
mod optional_also_undefined;
mod parse_int_radix;
mod parse_int_without_radix;
mod pattern_binds_nothing;
mod pattern_control_code;
mod pattern_space_run;
mod predictable_secret;
mod prefer_const;
mod promise_as_condition;
mod promise_executor_return;
mod read_only_assign;
mod reduce_without_initial;
mod redundant_return_await;
mod regex_anchor_scope;
mod regex_empty_branch;
mod regex_nested_repetition;
mod regex_never_matches;
mod regexp_bad_argument;
mod reject_with_non_error;
mod relational_chain;
mod repeated_collection_element;
mod repeated_jsx_attribute;
mod repeated_type_member;
mod return_skips_catch;
mod script_url;
mod self_assignment;
mod self_comparison;
mod set_lists_character_twice;
mod setter_value_discarded;
mod shell_command_string;
mod sort_without_comparator;
mod sparse_array;
mod state_write_without_render;
mod swapped_assign_operator;
mod template_in_string;
mod this_alias;
mod trivial_type_constraint;
mod ts_ignore_comment;
mod typeof_comparison;
mod unawaited_async_call;
mod unchecked_bang;
mod unexpected_multiline;
mod unreachable_code;
mod unsafe_finally;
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

/// Every rule of the pack.
#[must_use]
#[allow(clippy::too_many_lines, reason = "a list with one line per rule")]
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
        Box::new(regex_never_matches::RegexNeverMatches::new()),
        Box::new(regex_empty_branch::RegexEmptyBranch::new()),
        Box::new(regex_anchor_scope::RegexAnchorScope::new()),
        Box::new(set_lists_character_twice::SetListsCharacterTwice::new()),
        Box::new(pattern_control_code::PatternControlCode::new()),
        Box::new(regex_nested_repetition::RegexNestedRepetition::new()),
        Box::new(pattern_space_run::PatternSpaceRun::new()),
        Box::new(regexp_bad_argument::RegexpBadArgument::new()),
        Box::new(relational_chain::RelationalChain::new()),
        Box::new(negated_equality_operand::NegatedEqualityOperand::new()),
        Box::new(membership_test_misuse::MembershipTestMisuse::new()),
        Box::new(impossible_length_check::ImpossibleLengthCheck::new()),
        Box::new(index_of_misuse::IndexOfMisuse::new()),
        Box::new(parse_int_radix::ParseIntRadix::new()),
        Box::new(parse_int_without_radix::ParseIntWithoutRadix::new()),
        Box::new(callback_over_holes::CallbackOverHoles::new()),
        Box::new(foreach_result_used::ForeachResultUsed::new()),
        Box::new(discarded_new_value::DiscardedNewValue::new()),
        Box::new(repeated_collection_element::RepeatedCollectionElement::new()),
        Box::new(lost_increment::LostIncrement::new()),
        Box::new(bitwise_logic::BitwiseLogic::new()),
        Box::new(sort_without_comparator::SortWithoutComparator::new()),
        Box::new(reduce_without_initial::ReduceWithoutInitial::new()),
        Box::new(compare_to_true_false::CompareToTrueFalse::new()),
        Box::new(glued_quoted_strings::GluedQuotedStrings::new()),
        Box::new(bang_after_optional_chain::BangAfterOptionalChain::new()),
        Box::new(explicit_any::ExplicitAny::new()),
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
        Box::new(use_before_declaration::UseBeforeDeclaration::new()),
        Box::new(import_name_not_exported::ImportNameNotExported::new()),
        Box::new(export_never_imported::ExportNeverImported::new()),
        Box::new(import_cycle::ImportCycle::new()),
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
