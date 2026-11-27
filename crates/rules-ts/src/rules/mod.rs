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
mod anonymous_default_export;
mod apply_for_spread;
mod arguments_object;
mod array_literal_candidate;
mod backtick_string_without_placeholder;
mod bare_block;
mod blanket_lint_disable;
mod blocking_dialog;
mod boolean_return_wrapped;
mod boolean_ternary;
mod branch_count;
mod broken_cipher;
mod broken_hash_function;
mod call_with_same_this;
mod calls;
mod case_count;
mod chained_assignment;
mod cipher_without_iv;
mod class_member_count;
mod class_naming;
mod cleartext_request;
mod closure_over_loop_variable;
mod collapsible_if;
mod comma_sequence;
mod comments;
mod compound_assignment_candidate;
mod concat_instead_of_template;
mod console_call;
mod cookie_without_http_only;
mod cookie_without_secure;
mod cors_any_origin;
mod csp_unsafe_source;
mod date_for_timestamp;
mod deep_function_nesting;
mod default_before_case;
mod default_parameter_before_required;
mod disabled_code_comment;
mod dotfiles_served;
mod duplicate_import_source;
mod duplicate_string;
mod else_after_return;
mod else_if_without_else;
mod empty_import_list;
mod environment_specific_global;
mod exported_let;
mod file_length;
mod filter_for_existence;
mod for_as_while;
mod for_counter_changed_in_body;
mod function_naming;
mod global_number_function;
mod hardcoded_credential;
mod hardcoded_ip_address;
mod has_own_property_call;
mod hostname_check_disabled;
mod identical_function_bodies;
mod index_of_existence;
mod json_deep_clone;
mod jwt_none_algorithm;
mod label_on_non_loop;
mod legacy_octal_escape;
mod legacy_octal_number;
mod line_continuation_string;
mod line_length;
mod link_target_blank;
mod logical_operator_count;
mod lonely_if_in_else;
mod long_function_body;
mod map_then_flat;
mod math_pow_call;
mod message_origin_unchecked;
mod method_without_this;
mod min_max_ternary;
mod missing_braces;
mod namespace_declaration;
mod naming;
mod negated_if_with_else;
mod nested_conditional_expression;
mod nesting_depth;
mod nesting_weighted_complexity;
mod new_on_lowercase_name;
mod node_builtin_without_protocol;
mod object_assign_copy;
mod object_constructor_call;
mod object_shorthand;
mod optional_chain_candidate;
mod parameter_count;
mod parameter_reassigned;
mod pointless_final_jump;
mod post_message_any_origin;
mod private_key_literal;
mod promise_all_single;
mod promise_wrap_in_async;
mod quoted_member_access;
mod react_raw_html;
mod redundant_boolean_cast;
mod redundant_computed_key;
mod redundant_escape;
mod rename_to_same_name;
mod require_in_module;
mod restricted_name_shadowed;
mod return_count;
mod return_of_fresh_variable;
mod reversed_equality_operands;
mod sanitizer_bypass;
mod security_header_disabled;
mod self_import;
mod setter_without_getter;
mod shadowed_variable;
mod shape;
mod sql_string_building;
mod string_escapes;
mod substr_call;
mod switch_in_switch;
mod switch_without_default;
mod template_in_template;
mod tiny_switch;
mod tls_verification_disabled;
mod todo_comment;
mod trim_left_right;
mod triple_slash_reference;
mod typeof_on_declared_name;
mod undefined_initializer;
mod unread_private_member;
mod useless_constructor;
mod var_redeclared;
mod variable_naming;
mod weak_key_size;
mod weak_tls_version;
mod world_writable_mode;
mod xml_external_entities;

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

/// The rules for maintainability, conventions and security patterns, by family.
fn maintainability() -> Vec<Box<dyn Rule>> {
    [metrics(), structure(), security(), declarations(), conventions(), builtins(), style()]
        .into_iter()
        .flatten()
        .collect()
}

/// Limits on the size and shape of functions, classes and files.
fn metrics() -> Vec<Box<dyn Rule>> {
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
    ]
}

/// Redundant and convoluted statements and expressions.
fn structure() -> Vec<Box<dyn Rule>> {
    vec![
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
        Box::new(useless_constructor::UselessConstructor::new()),
    ]
}

/// Insecure configuration, weak cryptography and secrets.
fn security() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(hostname_check_disabled::HostnameCheckDisabled::new()),
        Box::new(weak_tls_version::WeakTlsVersion::new()),
        Box::new(weak_key_size::WeakKeySize::new()),
        Box::new(private_key_literal::PrivateKeyLiteral::new()),
        Box::new(message_origin_unchecked::MessageOriginUnchecked::new()),
        Box::new(cookie_without_secure::CookieWithoutSecure::new()),
        Box::new(cookie_without_http_only::CookieWithoutHttpOnly::new()),
        Box::new(cleartext_request::CleartextRequest::new()),
        Box::new(cors_any_origin::CorsAnyOrigin::new()),
        Box::new(jwt_none_algorithm::JwtNoneAlgorithm::new()),
        Box::new(xml_external_entities::XmlExternalEntities::new()),
        Box::new(sanitizer_bypass::SanitizerBypass::new()),
        Box::new(csp_unsafe_source::CspUnsafeSource::new()),
        Box::new(security_header_disabled::SecurityHeaderDisabled::new()),
        Box::new(dotfiles_served::DotfilesServed::new()),
        Box::new(broken_hash_function::BrokenHashFunction::new()),
        Box::new(broken_cipher::BrokenCipher::new()),
        Box::new(cipher_without_iv::CipherWithoutIv::new()),
        Box::new(tls_verification_disabled::TlsVerificationDisabled::new()),
        Box::new(hardcoded_credential::HardcodedCredential::new()),
        Box::new(post_message_any_origin::PostMessageAnyOrigin::new()),
        Box::new(sql_string_building::SqlStringBuilding::new()),
        Box::new(react_raw_html::ReactRawHtml::new()),
        Box::new(world_writable_mode::WorldWritableMode::new()),
        Box::new(link_target_blank::LinkTargetBlank::new()),
        Box::new(hardcoded_ip_address::HardcodedIpAddress::new()),
    ]
}

/// Declarations, scopes, imports and exports.
fn declarations() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(parameter_reassigned::ParameterReassigned::new()),
        Box::new(restricted_name_shadowed::RestrictedNameShadowed::new()),
        Box::new(var_redeclared::VarRedeclared::new()),
        Box::new(shadowed_variable::ShadowedVariable::new()),
        Box::new(exported_let::ExportedLet::new()),
        Box::new(default_parameter_before_required::DefaultParameterBeforeRequired::new()),
        Box::new(duplicate_import_source::DuplicateImportSource::new()),
        Box::new(self_import::SelfImport::new()),
        Box::new(empty_import_list::EmptyImportList::new()),
        Box::new(new_on_lowercase_name::NewOnLowercaseName::new()),
        Box::new(for_counter_changed_in_body::ForCounterChangedInBody::new()),
        Box::new(closure_over_loop_variable::ClosureOverLoopVariable::new()),
        Box::new(unread_private_member::UnreadPrivateMember::new()),
        Box::new(anonymous_default_export::AnonymousDefaultExport::new()),
    ]
}

/// Naming, comments and module conventions.
fn conventions() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(class_naming::ClassNaming::new()),
        Box::new(function_naming::FunctionNaming::new()),
        Box::new(variable_naming::VariableNaming::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(blanket_lint_disable::BlanketLintDisable::new()),
        Box::new(disabled_code_comment::DisabledCodeComment::new()),
        Box::new(triple_slash_reference::TripleSlashReference::new()),
        Box::new(namespace_declaration::NamespaceDeclaration::new()),
        Box::new(require_in_module::RequireInModule::new()),
        Box::new(duplicate_string::DuplicateString::new()),
        Box::new(identical_function_bodies::IdenticalFunctionBodies::new()),
        Box::new(concat_instead_of_template::ConcatInsteadOfTemplate::new()),
        Box::new(blocking_dialog::BlockingDialog::new()),
    ]
}

/// Literals and built-ins written the long way or the old way.
fn builtins() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(legacy_octal_number::LegacyOctalNumber::new()),
        Box::new(redundant_escape::RedundantEscape::new()),
        Box::new(legacy_octal_escape::LegacyOctalEscape::new()),
        Box::new(line_continuation_string::LineContinuationString::new()),
        Box::new(rename_to_same_name::RenameToSameName::new()),
        Box::new(object_shorthand::ObjectShorthand::new()),
        Box::new(redundant_computed_key::RedundantComputedKey::new()),
        Box::new(array_literal_candidate::ArrayLiteralCandidate::new()),
        Box::new(object_constructor_call::ObjectConstructorCall::new()),
        Box::new(arguments_object::ArgumentsObject::new()),
        Box::new(call_with_same_this::CallWithSameThis::new()),
        Box::new(apply_for_spread::ApplyForSpread::new()),
        Box::new(object_assign_copy::ObjectAssignCopy::new()),
        Box::new(has_own_property_call::HasOwnPropertyCall::new()),
        Box::new(date_for_timestamp::DateForTimestamp::new()),
        Box::new(map_then_flat::MapThenFlat::new()),
        Box::new(trim_left_right::TrimLeftRight::new()),
        Box::new(global_number_function::GlobalNumberFunction::new()),
        Box::new(math_pow_call::MathPowCall::new()),
        Box::new(substr_call::SubstrCall::new()),
        Box::new(node_builtin_without_protocol::NodeBuiltinWithoutProtocol::new()),
        Box::new(for_as_while::ForAsWhile::new()),
    ]
}

/// Expressions and statements written the long way round.
fn style() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(else_after_return::ElseAfterReturn::new()),
        Box::new(quoted_member_access::QuotedMemberAccess::new()),
        Box::new(compound_assignment_candidate::CompoundAssignmentCandidate::new()),
        Box::new(chained_assignment::ChainedAssignment::new()),
        Box::new(reversed_equality_operands::ReversedEqualityOperands::new()),
        Box::new(missing_braces::MissingBraces::new()),
        Box::new(backtick_string_without_placeholder::BacktickStringWithoutPlaceholder::new()),
        Box::new(optional_chain_candidate::OptionalChainCandidate::new()),
        Box::new(index_of_existence::IndexOfExistence::new()),
        Box::new(filter_for_existence::FilterForExistence::new()),
        Box::new(console_call::ConsoleCall::new()),
        Box::new(setter_without_getter::SetterWithoutGetter::new()),
        Box::new(method_without_this::MethodWithoutThis::new()),
        Box::new(promise_wrap_in_async::PromiseWrapInAsync::new()),
        Box::new(promise_all_single::PromiseAllSingle::new()),
        Box::new(json_deep_clone::JsonDeepClone::new()),
        Box::new(min_max_ternary::MinMaxTernary::new()),
        Box::new(environment_specific_global::EnvironmentSpecificGlobal::new()),
        Box::new(typeof_on_declared_name::TypeofOnDeclaredName::new()),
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
