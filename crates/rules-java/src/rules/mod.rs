//! The rules of the Java pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod abs_of_hash;
mod array_equals;
mod array_to_string;
mod bigdecimal_double;
mod bool_literal_comparison;
mod boxed_identity;
mod boxing_constructor;
mod compare_to_constant;
mod constant_overflow;
mod diamond;
mod duplicate_condition;
mod equals_null;
mod equals_unrelated_type;
mod equals_without_hashcode;
mod finally_jump;
mod format_arguments;
mod identical_branches;
mod identical_operands;
mod ignored_result;
mod integer_division;
mod nan_check;
mod negative_size_check;
mod optional_null_comparison;
mod reference_comparison;
mod self_assignment;
mod shift_range;
mod split_metacharacter;
mod string_identity;
mod swallowed_interrupt;
mod swapped_assign_operator;
mod thread_run;
mod unthrown_exception;
mod wrong_loop_direction;

// Smells, metrics, conventions and security patterns.
mod accessibility_override;
mod bare_block;
mod boolean_return_if;
mod class_fan_out;
mod class_literal_is_instance;
mod cleartext_url;
mod collapsible_if;
mod command_concatenation;
mod commented_out_code;
mod concat_in_append;
mod console_output;
mod constant_interface;
mod constant_naming;
mod cookie_not_secure;
mod cookie_script_readable;
mod cors_any_origin;
mod csrf_disabled;
mod cyclomatic_complexity;
mod deep_nesting;
mod default_value_initializer;
mod dynamic_class_loading;
mod empty_block;
mod empty_method;
mod exception_name_mismatch;
mod explicit_gc;
mod field_naming;
mod fixed_seed;
mod float_counter;
mod for_as_while;
mod hardcoded_ip;
mod hardcoded_password;
mod hostname_unchecked;
mod insecure_cipher_mode;
mod internal_api_import;
mod key_set_lookup;
mod keyword_as_name;
mod lambda_param_parens;
mod lambda_return_block;
mod ldap_unsafe_options;
mod legacy_synchronized_class;
mod local_naming;
mod long_anonymous_class;
mod long_case;
mod long_condition;
mod long_file;
mod long_lambda;
mod long_line;
mod long_method;
mod loop_exits;
mod loop_inequality;
mod magic_number;
mod member_names_differ_by_case;
mod method_named_like_class;
mod method_naming;
mod metrics;
mod missing_braces;
mod modifier_order;
mod needless_import;
mod negated_equality;
mod nested_conditional;
mod nested_switch;
mod nested_try;
mod null_check_before_instanceof;
mod old_tls;
mod optional_parameter;
mod package_naming;
mod pattern;
mod polymorphic_typing;
mod predictable_secret;
mod process_exit;
mod raw_empty_collection;
mod raw_type;
mod redundant_modifier;
mod regex_replace_literal;
mod repeated_string;
mod return_fresh_local;
mod shared_temp_file;
mod small_key;
mod sql_concatenation;
mod static_iv;
mod stray_semicolon;
mod string_concat_in_loop;
mod string_to_string;
mod support;
mod switch_fallthrough;
mod switch_shape;
mod task_comment;
mod too_many_fields;
mod too_many_methods;
mod too_many_parameters;
mod too_many_returns;
mod trust_all_certificates;
mod type_naming;
mod type_parameter_naming;
mod unfiltered_deserialization;
mod unused_import;
mod unused_label;
mod unused_local;
mod unused_parameter;
mod unused_private_field;
mod unused_private_method;
mod unused_private_type;
mod utility_class_constructor;
mod weak_cipher;
mod weak_hash;
mod weighted_complexity;
mod wildcard_import;
mod world_writable;
mod xml_external_entities;

/// Every rule of the pack.
#[must_use]
#[allow(clippy::too_many_lines, reason = "one line per rule")]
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
        Box::new(bigdecimal_double::BigDecimalDouble::new()),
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
        // Smells, metrics, conventions and security patterns.
        Box::new(weak_hash::WeakHash::new()),
        Box::new(weak_cipher::WeakCipher::new()),
        Box::new(insecure_cipher_mode::InsecureCipherMode::new()),
        Box::new(static_iv::StaticIv::new()),
        Box::new(fixed_seed::FixedSeed::new()),
        Box::new(small_key::SmallKey::new()),
        Box::new(old_tls::OldTls::new()),
        Box::new(predictable_secret::PredictableSecret::new()),
        Box::new(trust_all_certificates::TrustAllCertificates::new()),
        Box::new(hostname_unchecked::HostnameUnchecked::new()),
        Box::new(xml_external_entities::XmlExternalEntities::new()),
        Box::new(unfiltered_deserialization::UnfilteredDeserialization::new()),
        Box::new(sql_concatenation::SqlConcatenation::new()),
        Box::new(command_concatenation::CommandConcatenation::new()),
        Box::new(hardcoded_password::HardcodedPassword::new()),
        Box::new(world_writable::WorldWritable::new()),
        Box::new(cookie_not_secure::CookieNotSecure::new()),
        Box::new(cookie_script_readable::CookieScriptReadable::new()),
        Box::new(csrf_disabled::CsrfDisabled::new()),
        Box::new(cors_any_origin::CorsAnyOrigin::new()),
        Box::new(polymorphic_typing::PolymorphicTyping::new()),
        Box::new(ldap_unsafe_options::LdapUnsafeOptions::new()),
        Box::new(shared_temp_file::SharedTempFile::new()),
        Box::new(accessibility_override::AccessibilityOverride::new()),
        Box::new(dynamic_class_loading::DynamicClassLoading::new()),
        Box::new(cleartext_url::CleartextUrl::new()),
        Box::new(long_method::LongMethod::new()),
        Box::new(too_many_parameters::TooManyParameters::new()),
        Box::new(deep_nesting::DeepNesting::new()),
        Box::new(cyclomatic_complexity::CyclomaticComplexity::new()),
        Box::new(weighted_complexity::WeightedComplexity::new()),
        Box::new(long_condition::LongCondition::new()),
        Box::new(too_many_returns::TooManyReturns::new()),
        Box::new(long_file::LongFile::new()),
        Box::new(too_many_fields::TooManyFields::new()),
        Box::new(too_many_methods::TooManyMethods::new()),
        Box::new(long_lambda::LongLambda::new()),
        Box::new(long_anonymous_class::LongAnonymousClass::new()),
        Box::new(long_case::LongCase::new()),
        Box::new(class_fan_out::ClassFanOut::new()),
        Box::new(long_line::LongLine::new()),
        Box::new(nested_conditional::NestedConditional::new()),
        Box::new(nested_switch::NestedSwitch::new()),
        Box::new(nested_try::NestedTry::new()),
        Box::new(loop_exits::LoopExits::new()),
        Box::new(method_naming::MethodNaming::new()),
        Box::new(type_naming::TypeNaming::new()),
        Box::new(constant_naming::ConstantNaming::new()),
        Box::new(field_naming::FieldNaming::new()),
        Box::new(local_naming::LocalNaming::new()),
        Box::new(type_parameter_naming::TypeParameterNaming::new()),
        Box::new(package_naming::PackageNaming::new()),
        Box::new(method_named_like_class::MethodNamedLikeClass::new()),
        Box::new(member_names_differ_by_case::MemberNamesDifferByCase::new()),
        Box::new(keyword_as_name::KeywordAsName::new()),
        Box::new(exception_name_mismatch::ExceptionNameMismatch::new()),
        Box::new(modifier_order::ModifierOrder::new()),
        Box::new(redundant_modifier::RedundantModifier::new()),
        Box::new(unused_import::UnusedImport::new()),
        Box::new(needless_import::NeedlessImport::new()),
        Box::new(wildcard_import::WildcardImport::new()),
        Box::new(internal_api_import::InternalApiImport::new()),
        Box::new(unused_private_field::UnusedPrivateField::new()),
        Box::new(unused_private_method::UnusedPrivateMethod::new()),
        Box::new(unused_private_type::UnusedPrivateType::new()),
        Box::new(unused_local::UnusedLocal::new()),
        Box::new(unused_parameter::UnusedParameter::new()),
        Box::new(unused_label::UnusedLabel::new()),
        Box::new(empty_block::EmptyBlock::new()),
        Box::new(empty_method::EmptyMethod::new()),
        Box::new(stray_semicolon::StraySemicolon::new()),
        Box::new(bare_block::BareBlock::new()),
        Box::new(missing_braces::MissingBraces::new()),
        Box::new(collapsible_if::CollapsibleIf::new()),
        Box::new(switch_shape::SwitchShape::new()),
        Box::new(switch_fallthrough::SwitchFallthrough::new()),
        Box::new(negated_equality::NegatedEquality::new()),
        Box::new(boolean_return_if::BooleanReturnIf::new()),
        Box::new(return_fresh_local::ReturnFreshLocal::new()),
        Box::new(string_to_string::StringToString::new()),
        Box::new(string_concat_in_loop::StringConcatInLoop::new()),
        Box::new(concat_in_append::ConcatInAppend::new()),
        Box::new(legacy_synchronized_class::LegacySynchronizedClass::new()),
        Box::new(process_exit::ProcessExit::new()),
        Box::new(explicit_gc::ExplicitGc::new()),
        Box::new(console_output::ConsoleOutput::new()),
        Box::new(magic_number::MagicNumber::new()),
        Box::new(repeated_string::RepeatedString::new()),
        Box::new(hardcoded_ip::HardcodedIp::new()),
        Box::new(task_comment::TaskComment::new()),
        Box::new(commented_out_code::CommentedOutCode::new()),
        Box::new(float_counter::FloatCounter::new()),
        Box::new(loop_inequality::LoopInequality::new()),
        Box::new(for_as_while::ForAsWhile::new()),
        Box::new(lambda_return_block::LambdaReturnBlock::new()),
        Box::new(lambda_param_parens::LambdaParamParens::new()),
        Box::new(class_literal_is_instance::ClassLiteralIsInstance::new()),
        Box::new(null_check_before_instanceof::NullCheckBeforeInstanceof::new()),
        Box::new(regex_replace_literal::RegexReplaceLiteral::new()),
        Box::new(key_set_lookup::KeySetLookup::new()),
        Box::new(raw_type::RawType::new()),
        Box::new(optional_parameter::OptionalParameter::new()),
        Box::new(constant_interface::ConstantInterface::new()),
        Box::new(raw_empty_collection::RawEmptyCollection::new()),
        Box::new(default_value_initializer::DefaultValueInitializer::new()),
        Box::new(utility_class_constructor::UtilityClassConstructor::new()),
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
