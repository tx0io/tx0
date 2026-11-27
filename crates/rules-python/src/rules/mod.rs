//! The rules of the Python pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod assert_always_true;
mod assert_tuple;
mod async_without_await;
mod bare_except;
mod bare_raise_in_finally;
mod blocking_call_in_async;
mod boolean_complexity;
mod cached_method;
mod call_arguments_mismatch;
mod callback_arity_mismatch;
mod catch_all_error_thrown;
mod class_attribute_redefined;
mod class_skips_exception_base;
mod collapsible_if;
mod command_string_without_shell;
mod comprehension_key_never_varies;
mod conditional_inside_conditional;
mod coroutine_not_awaited;
mod cyclomatic_complexity;
mod dataclass_mutable_default;
mod datetime_out_of_range;
mod debugger_call;
mod decimal_file_mode;
mod decorator_order;
mod defaultdict_factory_keyword;
mod deprecated_api;
mod discarded_result;
mod double_negation;
mod dunder_all_entry;
mod duplicate_base_class;
mod duplicate_condition;
mod duplicate_dict_key;
mod duplicate_set_item;
mod empty_membership;
mod enum_with_generated_methods;
mod eval_exec;
mod except_joined_types;
mod except_shadowed;
mod file_length;
mod file_not_closed;
mod finally_control_flow;
mod fixed_truth_condition;
mod flask_debug;
mod format_call_mismatch;
mod fromkeys_shared_value;
mod fstring_without_placeholders;
mod function_length;
mod hardcoded_password;
mod identical_branches;
mod identical_operands;
mod implicit_concatenation;
mod incompatible_literal_operands;
mod inconsistent_return;
mod insecure_random;
mod invalid_escape;
mod invalid_regex;
mod is_literal;
mod isclose_without_abs_tol;
mod isinstance_bad_class;
mod iter_method_returns_collection;
mod join_non_strings;
mod jump_at_block_end;
mod length_sign_test;
mod listen_on_any_address;
mod literal_misuse;
mod logging_format_mismatch;
mod loop_else_without_break;
mod loop_runs_once;
mod loop_variable_closure;
mod method_without_self;
mod modified_while_iterating;
mod mutable_default_argument;
mod naive_utc_datetime;
mod nan_equality;
mod needless_pass;
mod nested_event_loop;
mod nested_loop_reuses_variable;
mod nesting_depth;
mod non_string_environ_value;
mod none_comparison;
mod not_an_exception;
mod not_implemented_truth;
mod numpy_removed_alias;
mod object_base_class;
mod open_mode;
mod operator_raises_not_implemented;
mod os_system;
mod percent_format;
mod print_redirect;
mod property_accessor_arity;
mod pytz_tzinfo_argument;
mod raise_not_implemented;
mod raises_context_unused;
mod redefined_function;
mod regex_flag_as_count;
mod request_without_timeout;
mod return_in_init;
mod self_assignment;
mod shadowed_builtin;
mod slots_conflict;
mod special_method_arity;
mod sql_formatting;
mod star_handler_group_type;
mod stop_iteration_in_generator;
mod subprocess_shell;
mod swapped_augmented_operator;
mod task_reference_dropped;
mod tempfile_mktemp;
mod template_autoescape_off;
mod tls_verify_disabled;
mod todo_comment;
mod token_signature_ignored;
mod too_many_parameters;
mod too_many_returns;
mod torch_load_unrestricted;
mod typevar_two_variances;
mod uncalled_private_method;
mod undefined_name;
mod unencrypted_connection;
mod unhashable_literal;
mod unparsable_number_literal;
mod unraised_exception;
mod unreachable_code;
mod unsafe_deserialization;
mod unused_import;
mod unused_variable;
mod useless_reraise;
mod wasteful_idiom;
mod weak_cipher;
mod weak_hash;
mod weak_key_size;
mod weak_tls_version;
mod world_writable_mode;
mod yaml_unsafe_load;
mod yield_without_finally;

/// Every rule of the pack.
#[must_use]
// One line per rule, which is as long as the pack is large.
#[allow(clippy::too_many_lines)]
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
        Box::new(return_in_init::ReturnInInit::new()),
        Box::new(mutable_default_argument::MutableDefaultArgument::new()),
        Box::new(bare_except::BareExcept::new()),
        Box::new(fstring_without_placeholders::FstringWithoutPlaceholders::new()),
        Box::new(none_comparison::NoneComparison::new()),
        Box::new(eval_exec::EvalExec::new()),
        Box::new(unsafe_deserialization::UnsafeDeserialization::new()),
        Box::new(yaml_unsafe_load::YamlUnsafeLoad::new()),
        Box::new(subprocess_shell::SubprocessShell::new()),
        Box::new(os_system::OsSystem::new()),
        Box::new(tempfile_mktemp::TempfileMktemp::new()),
        Box::new(weak_hash::WeakHash::new()),
        Box::new(tls_verify_disabled::TlsVerifyDisabled::new()),
        Box::new(request_without_timeout::RequestWithoutTimeout::new()),
        Box::new(weak_tls_version::WeakTlsVersion::new()),
        Box::new(weak_cipher::WeakCipher::new()),
        Box::new(template_autoescape_off::TemplateAutoescapeOff::new()),
        Box::new(flask_debug::FlaskDebug::new()),
        Box::new(world_writable_mode::WorldWritableMode::new()),
        Box::new(decimal_file_mode::DecimalFileMode::new()),
        Box::new(sql_formatting::SqlFormatting::new()),
        Box::new(hardcoded_password::HardcodedPassword::new()),
        Box::new(insecure_random::InsecureRandom::new()),
        Box::new(listen_on_any_address::ListenOnAnyAddress::new()),
        Box::new(unencrypted_connection::UnencryptedConnection::new()),
        Box::new(weak_key_size::WeakKeySize::new()),
        Box::new(torch_load_unrestricted::TorchLoadUnrestricted::new()),
        Box::new(token_signature_ignored::TokenSignatureIgnored::new()),
        Box::new(debugger_call::DebuggerCall::new()),
        Box::new(except_joined_types::ExceptJoinedTypes::new()),
        Box::new(except_shadowed::ExceptShadowed::new()),
        Box::new(not_an_exception::NotAnException::new()),
        Box::new(stop_iteration_in_generator::StopIterationInGenerator::new()),
        Box::new(special_method_arity::SpecialMethodArity::new()),
        Box::new(method_without_self::MethodWithoutSelf::new()),
        Box::new(property_accessor_arity::PropertyAccessorArity::new()),
        Box::new(not_implemented_truth::NotImplementedTruth::new()),
        Box::new(length_sign_test::LengthSignTest::new()),
        Box::new(open_mode::OpenMode::new()),
        Box::new(task_reference_dropped::TaskReferenceDropped::new()),
        Box::new(loop_runs_once::LoopRunsOnce::new()),
        Box::new(star_handler_group_type::StarHandlerGroupType::new()),
        Box::new(unhashable_literal::UnhashableLiteral::new()),
        Box::new(nan_equality::NanEquality::new()),
        Box::new(literal_misuse::LiteralMisuse::new()),
        Box::new(empty_membership::EmptyMembership::new()),
        Box::new(fromkeys_shared_value::FromkeysSharedValue::new()),
        Box::new(dataclass_mutable_default::DataclassMutableDefault::new()),
        Box::new(enum_with_generated_methods::EnumWithGeneratedMethods::new()),
        Box::new(typevar_two_variances::TypevarTwoVariances::new()),
        Box::new(raises_context_unused::RaisesContextUnused::new()),
        Box::new(discarded_result::DiscardedResult::new()),
        Box::new(invalid_escape::InvalidEscape::new()),
        Box::new(swapped_augmented_operator::SwappedAugmentedOperator::new()),
        Box::new(dunder_all_entry::DunderAllEntry::new()),
        Box::new(cyclomatic_complexity::CyclomaticComplexity::new()),
        Box::new(too_many_parameters::TooManyParameters::new()),
        Box::new(nesting_depth::NestingDepth::new()),
        Box::new(function_length::FunctionLength::new()),
        Box::new(file_length::FileLength::new()),
        Box::new(too_many_returns::TooManyReturns::new()),
        Box::new(boolean_complexity::BooleanComplexity::new()),
        Box::new(unused_import::UnusedImport::new()),
        Box::new(unused_variable::UnusedVariable::new()),
        Box::new(collapsible_if::CollapsibleIf::new()),
        Box::new(catch_all_error_thrown::CatchAllErrorThrown::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(uncalled_private_method::UncalledPrivateMethod::new()),
        Box::new(loop_variable_closure::LoopVariableClosure::new()),
        Box::new(object_base_class::ObjectBaseClass::new()),
        Box::new(double_negation::DoubleNegation::new()),
        Box::new(needless_pass::NeedlessPass::new()),
        Box::new(loop_else_without_break::LoopElseWithoutBreak::new()),
        Box::new(conditional_inside_conditional::ConditionalInsideConditional::new()),
        Box::new(jump_at_block_end::JumpAtBlockEnd::new()),
        Box::new(inconsistent_return::InconsistentReturn::new()),
        Box::new(useless_reraise::UselessReraise::new()),
        Box::new(bare_raise_in_finally::BareRaiseInFinally::new()),
        Box::new(class_skips_exception_base::ClassSkipsExceptionBase::new()),
        Box::new(operator_raises_not_implemented::OperatorRaisesNotImplemented::new()),
        Box::new(duplicate_set_item::DuplicateSetItem::new()),
        Box::new(fixed_truth_condition::FixedTruthCondition::new()),
        Box::new(implicit_concatenation::ImplicitConcatenation::new()),
        Box::new(shadowed_builtin::ShadowedBuiltin::new()),
        Box::new(nested_loop_reuses_variable::NestedLoopReusesVariable::new()),
        Box::new(duplicate_base_class::DuplicateBaseClass::new()),
        Box::new(class_attribute_redefined::ClassAttributeRedefined::new()),
        Box::new(wasteful_idiom::WastefulIdiom::new()),
        Box::new(cached_method::CachedMethod::new()),
        Box::new(naive_utc_datetime::NaiveUtcDatetime::new()),
        Box::new(yield_without_finally::YieldWithoutFinally::new()),
        Box::new(async_without_await::AsyncWithoutAwait::new()),
        Box::new(comprehension_key_never_varies::ComprehensionKeyNeverVaries::new()),
        Box::new(defaultdict_factory_keyword::DefaultdictFactoryKeyword::new()),
        Box::new(numpy_removed_alias::NumpyRemovedAlias::new()),
        Box::new(datetime_out_of_range::DatetimeOutOfRange::new()),
        Box::new(pytz_tzinfo_argument::PytzTzinfoArgument::new()),
        Box::new(deprecated_api::DeprecatedApi::new()),
        Box::new(isclose_without_abs_tol::IscloseWithoutAbsTol::new()),
        Box::new(blocking_call_in_async::BlockingCallInAsync::new()),
        Box::new(invalid_regex::InvalidRegex::new()),
        Box::new(regex_flag_as_count::RegexFlagAsCount::new()),
        Box::new(format_call_mismatch::FormatCallMismatch::new()),
        Box::new(call_arguments_mismatch::CallArgumentsMismatch::new()),
        Box::new(coroutine_not_awaited::CoroutineNotAwaited::new()),
        Box::new(decorator_order::DecoratorOrder::new()),
        Box::new(iter_method_returns_collection::IterMethodReturnsCollection::new()),
        Box::new(print_redirect::PrintRedirect::new()),
        Box::new(slots_conflict::SlotsConflict::new()),
        Box::new(modified_while_iterating::ModifiedWhileIterating::new()),
        Box::new(undefined_name::UndefinedName::new()),
        Box::new(file_not_closed::FileNotClosed::new()),
        Box::new(command_string_without_shell::CommandStringWithoutShell::new()),
        Box::new(callback_arity_mismatch::CallbackArityMismatch::new()),
        Box::new(isinstance_bad_class::IsinstanceBadClass::new()),
        Box::new(incompatible_literal_operands::IncompatibleLiteralOperands::new()),
        Box::new(non_string_environ_value::NonStringEnvironValue::new()),
        Box::new(join_non_strings::JoinNonStrings::new()),
        Box::new(unparsable_number_literal::UnparsableNumberLiteral::new()),
        Box::new(logging_format_mismatch::LoggingFormatMismatch::new()),
        Box::new(nested_event_loop::NestedEventLoop::new()),
        Box::new(assert_always_true::AssertAlwaysTrue::new()),
    ]
}

/// Metadata of a rule with one integer parameter, the limit a measure may reach.
fn limited(name: &str, tier: Tier, summary: &str, param: &str, default: i64, description: &str) -> RuleInfo {
    RuleInfo {
        params: vec![tx0_config::Param {
            name: param.to_owned(),
            default: tx0_config::ParamValue::Integer(default),
            description: description.to_owned(),
        }],
        ..info(name, tier, Level::Warning, &["maintainability"], summary)
    }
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
