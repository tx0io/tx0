//! The rules of the Python pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod assert_tuple;
mod bare_except;
mod dataclass_mutable_default;
mod debugger_call;
mod decimal_file_mode;
mod discarded_result;
mod dunder_all_entry;
mod duplicate_condition;
mod duplicate_dict_key;
mod empty_membership;
mod enum_with_generated_methods;
mod eval_exec;
mod except_joined_types;
mod except_shadowed;
mod finally_control_flow;
mod flask_debug;
mod fromkeys_shared_value;
mod fstring_without_placeholders;
mod hardcoded_password;
mod identical_branches;
mod identical_operands;
mod insecure_random;
mod invalid_escape;
mod is_literal;
mod length_sign_test;
mod listen_on_any_address;
mod literal_misuse;
mod loop_runs_once;
mod method_without_self;
mod mutable_default_argument;
mod nan_equality;
mod none_comparison;
mod not_an_exception;
mod not_implemented_truth;
mod open_mode;
mod os_system;
mod percent_format;
mod property_accessor_arity;
mod raise_not_implemented;
mod raises_context_unused;
mod redefined_function;
mod request_without_timeout;
mod return_in_init;
mod self_assignment;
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
mod token_signature_ignored;
mod torch_load_unrestricted;
mod typevar_two_variances;
mod unencrypted_connection;
mod unhashable_literal;
mod unraised_exception;
mod unreachable_code;
mod unsafe_deserialization;
mod weak_cipher;
mod weak_hash;
mod weak_key_size;
mod weak_tls_version;
mod world_writable_mode;
mod yaml_unsafe_load;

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
