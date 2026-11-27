//! The rules of the Java pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;

mod abs_of_hash;
mod accessibility_override;
mod accessor_wrong_field;
mod any_origin_allowed;
mod array_equals;
mod array_to_string;
mod assert_side_effect;
mod assignment_as_condition;
mod atomic_equals;
mod bool_literal_comparison;
mod boolean_ternary;
mod boxed_identity;
mod boxing_constructor;
mod broad_throw;
mod catch_null_pointer;
mod catch_rethrow;
mod catch_throwable;
mod char_as_capacity;
mod class_name_comparison;
mod clone_without_super;
mod collapsible_if;
mod command_from_strings;
mod compare_min_value;
mod compare_subtraction;
mod compare_to_constant;
mod constant_iv;
mod constant_overflow;
mod cookie_protection_off;
mod default_typing_enabled;
mod diamond;
mod doubled_unary;
mod duplicate_condition;
mod duplicate_factory_element;
mod early_thread_start;
mod empty_block;
mod empty_catch;
mod equals_null;
mod equals_overload;
mod equals_unchecked_cast;
mod equals_unrelated_type;
mod equals_without_hashcode;
mod exposed_static_state;
mod externalizable_without_no_arg;
mod finalize_call;
mod finalize_override;
mod finalize_without_super;
mod finally_jump;
mod float_equality;
mod format_arguments;
mod generic_throws;
mod hardcoded_credential;
mod has_next_calls_next;
mod hashcode_without_equals;
mod identical_branches;
mod identical_operands;
mod ignored_read_count;
mod ignored_result;
mod ignored_serial_version;
mod ignored_serialization_hook;
mod impossible_mask;
mod inexact_bigdecimal_literal;
mod instantiable_utility_class;
mod int_bits_to_double;
mod integer_division;
mod inverted_clamp;
mod key_set_lookup;
mod lock_on_get_class;
mod lock_on_lock_object;
mod lock_on_value;
mod lost_exception_cause;
mod method_named_like_class;
mod mismatched_lookup_type;
mod missing_serial_version;
mod misspelled_object_method;
mod modified_while_iterating;
mod monitor_call_on_condition;
mod monitor_on_thread;
mod monitor_without_lock;
mod mutable_enum_field;
mod nan_check;
mod native_deserialization;
mod negative_size_check;
mod nested_conditional;
mod notify_one;
mod null_from_compute;
mod null_from_to_string;
mod null_where_empty_expected;
mod octal_literal;
mod odd_remainder;
mod optional_null_comparison;
mod overridable_call_in_constructor;
mod overwritten_entry;
mod overwritten_increment;
mod predictable_secret;
mod primitive_array_as_list;
mod print_stack_trace;
mod quadratic_string_building;
mod query_from_strings;
mod record_array_component;
mod reference_comparison;
mod reflective_class_load;
mod scale_sensitive_equals;
mod seeded_secure_random;
mod self_assignment;
mod self_bulk_operation;
mod shared_iterator_state;
mod shared_unsafe_instance;
mod shift_range;
mod short_crypto_key;
mod signed_byte_read;
mod single_pass_loop;
mod single_use_random;
mod sleep_while_locked;
mod split_metacharacter;
mod stray_semicolon_body;
mod string_identity;
mod swallowed_interrupt;
mod swapped_assign_operator;
mod switch_fallthrough;
mod switch_shape;
mod thread_run;
mod thread_without_task;
mod throw_in_finally;
mod truncated_random;
mod trust_all_certificates;
mod unchecked_optional_get;
mod unchecked_read_cast;
mod unclosed_resource;
mod unhardened_xml_parser;
mod unlock_outside_finally;
mod unsafe_lazy_init;
mod unthrown_exception;
mod untyped_to_array_cast;
mod unused_stream;
mod volatile_compound;
mod wait_outside_loop;
mod weak_crypto_algorithm;
mod week_year_pattern;
mod world_writable_file;
mod wrong_loop_direction;
mod zero_core_threads;

// Smells, metrics, conventions and security patterns.
mod bare_block;
mod boolean_return_if;
mod class_fan_out;
mod class_literal_is_instance;
mod cleartext_url;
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
mod method_naming;
mod metrics;
mod missing_braces;
mod modifier_order;
mod needless_import;
mod negated_equality;
mod nested_switch;
mod nested_try;
mod null_check_before_instanceof;
mod old_tls;
mod optional_parameter;
mod package_naming;
mod pattern;
mod polymorphic_typing;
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
mod string_to_string;
mod support;
mod task_comment;
mod too_many_fields;
mod too_many_methods;
mod too_many_parameters;
mod too_many_returns;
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
    let mut rules = Vec::new();
    rules.extend(basics());
    rules.extend(exceptions_and_contracts());
    rules.extend(concurrency());
    rules.extend(collections_and_numbers());
    rules.extend(security());
    rules.extend(design());
    rules.extend(api_misuse());
    rules.extend(smells_and_conventions());
    rules
}

/// The first rules of the pack: operands, conditions and common API mistakes.
fn basics() -> Vec<Box<dyn Rule>> {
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
        Box::new(unclosed_resource::UnclosedResource::new()),
        Box::new(ignored_read_count::IgnoredReadCount::new()),
        Box::new(shared_iterator_state::SharedIteratorState::new()),
        Box::new(overwritten_entry::OverwrittenEntry::new()),
        Box::new(mismatched_lookup_type::MismatchedLookupType::new()),
        Box::new(record_array_component::RecordArrayComponent::new()),
        Box::new(null_from_compute::NullFromCompute::new()),
        Box::new(signed_byte_read::SignedByteRead::new()),
        Box::new(unchecked_read_cast::UncheckedReadCast::new()),
        Box::new(monitor_call_on_condition::MonitorCallOnCondition::new()),
        Box::new(unchecked_optional_get::UncheckedOptionalGet::new()),
        Box::new(equals_unchecked_cast::EqualsUncheckedCast::new()),
        Box::new(accessor_wrong_field::AccessorWrongField::new()),
        Box::new(octal_literal::OctalLiteral::new()),
        Box::new(early_thread_start::EarlyThreadStart::new()),
    ]
}

/// Smells, metrics, names, conventions and security patterns.
fn smells_and_conventions() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(weak_hash::WeakHash::new()),
        Box::new(weak_cipher::WeakCipher::new()),
        Box::new(insecure_cipher_mode::InsecureCipherMode::new()),
        Box::new(static_iv::StaticIv::new()),
        Box::new(fixed_seed::FixedSeed::new()),
        Box::new(small_key::SmallKey::new()),
        Box::new(old_tls::OldTls::new()),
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
        Box::new(empty_method::EmptyMethod::new()),
        Box::new(stray_semicolon::StraySemicolon::new()),
        Box::new(bare_block::BareBlock::new()),
        Box::new(missing_braces::MissingBraces::new()),
        Box::new(negated_equality::NegatedEquality::new()),
        Box::new(boolean_return_if::BooleanReturnIf::new()),
        Box::new(return_fresh_local::ReturnFreshLocal::new()),
        Box::new(string_to_string::StringToString::new()),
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
        Box::new(raw_type::RawType::new()),
        Box::new(optional_parameter::OptionalParameter::new()),
        Box::new(constant_interface::ConstantInterface::new()),
        Box::new(raw_empty_collection::RawEmptyCollection::new()),
        Box::new(default_value_initializer::DefaultValueInitializer::new()),
        Box::new(utility_class_constructor::UtilityClassConstructor::new()),
    ]
}
/// Exceptions and the contracts of `Object` methods.
fn exceptions_and_contracts() -> Vec<Box<dyn Rule>> {
    vec![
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
    ]
}
/// Locks, monitors and threads.
fn concurrency() -> Vec<Box<dyn Rule>> {
    vec![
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
/// Collections, numbers, streams and loops.
fn collections_and_numbers() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(self_bulk_operation::SelfBulkOperation::new()),
        Box::new(untyped_to_array_cast::UntypedToArrayCast::new()),
        Box::new(primitive_array_as_list::PrimitiveArrayAsList::new()),
        Box::new(modified_while_iterating::ModifiedWhileIterating::new()),
        Box::new(truncated_random::TruncatedRandom::new()),
        Box::new(single_use_random::SingleUseRandom::new()),
        Box::new(float_equality::FloatEquality::new()),
        Box::new(odd_remainder::OddRemainder::new()),
        Box::new(week_year_pattern::WeekYearPattern::new()),
        Box::new(compare_min_value::CompareMinValue::new()),
        Box::new(compare_subtraction::CompareSubtraction::new()),
        Box::new(scale_sensitive_equals::ScaleSensitiveEquals::new()),
        Box::new(inverted_clamp::InvertedClamp::new()),
        Box::new(int_bits_to_double::IntBitsToDouble::new()),
        Box::new(overwritten_increment::OverwrittenIncrement::new()),
        Box::new(doubled_unary::DoubledUnary::new()),
        Box::new(assert_side_effect::AssertSideEffect::new()),
        Box::new(unused_stream::UnusedStream::new()),
        Box::new(single_pass_loop::SinglePassLoop::new()),
        Box::new(impossible_mask::ImpossibleMask::new()),
        Box::new(duplicate_factory_element::DuplicateFactoryElement::new()),
        Box::new(null_where_empty_expected::NullWhereEmptyExpected::new()),
        Box::new(class_name_comparison::ClassNameComparison::new()),
        Box::new(quadratic_string_building::QuadraticStringBuilding::new()),
        Box::new(key_set_lookup::KeySetLookup::new()),
    ]
}
/// Security patterns: injection, cryptography, certificates and permissions.
fn security() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(command_from_strings::CommandFromStrings::new()),
        Box::new(query_from_strings::QueryFromStrings::new()),
        Box::new(weak_crypto_algorithm::WeakCryptoAlgorithm::new()),
        Box::new(predictable_secret::PredictableSecret::new()),
        Box::new(hardcoded_credential::HardcodedCredential::new()),
        Box::new(unhardened_xml_parser::UnhardenedXmlParser::new()),
        Box::new(trust_all_certificates::TrustAllCertificates::new()),
        Box::new(constant_iv::ConstantIv::new()),
        Box::new(short_crypto_key::ShortCryptoKey::new()),
        Box::new(world_writable_file::WorldWritableFile::new()),
        Box::new(any_origin_allowed::AnyOriginAllowed::new()),
        Box::new(seeded_secure_random::SeededSecureRandom::new()),
        Box::new(default_typing_enabled::DefaultTypingEnabled::new()),
        Box::new(native_deserialization::NativeDeserialization::new()),
        Box::new(reflective_class_load::ReflectiveClassLoad::new()),
        Box::new(accessibility_override::AccessibilityOverride::new()),
        Box::new(cookie_protection_off::CookieProtectionOff::new()),
    ]
}
/// Class design, serialization, `switch` and control flow.
fn design() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(ignored_serial_version::IgnoredSerialVersion::new()),
        Box::new(missing_serial_version::MissingSerialVersion::new()),
        Box::new(ignored_serialization_hook::IgnoredSerializationHook::new()),
        Box::new(externalizable_without_no_arg::ExternalizableWithoutNoArg::new()),
        Box::new(exposed_static_state::ExposedStaticState::new()),
        Box::new(instantiable_utility_class::InstantiableUtilityClass::new()),
        Box::new(overridable_call_in_constructor::OverridableCallInConstructor::new()),
        Box::new(mutable_enum_field::MutableEnumField::new()),
        Box::new(method_named_like_class::MethodNamedLikeClass::new()),
        Box::new(switch_fallthrough::SwitchFallthrough::new()),
        Box::new(switch_shape::SwitchShape::new()),
        Box::new(stray_semicolon_body::StraySemicolonBody::new()),
        Box::new(assignment_as_condition::AssignmentAsCondition::new()),
        Box::new(boolean_ternary::BooleanTernary::new()),
        Box::new(nested_conditional::NestedConditional::new()),
        Box::new(collapsible_if::CollapsibleIf::new()),
        Box::new(empty_block::EmptyBlock::new()),
    ]
}

/// Misused APIs, leaked resources and broken accessors.
fn api_misuse() -> Vec<Box<dyn Rule>> {
    vec![]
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
