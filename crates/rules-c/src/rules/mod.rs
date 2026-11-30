//! The rules of the C pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_c::kind::{BANG, BINARY_EXPR, EQ2, NEQ, PREFIX_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::Rule;
use tx0_syntax::SyntaxNode;

use crate::scope::{Decl, Scopes, Target};
use crate::syntax::{has_directive, in_macro_use, recovered};

mod abs_argument_type;
mod across_calls;
mod address_as_condition;
mod alloca_call;
mod allocation_of_zero_bytes;
mod allocation_result_cast;
mod allocation_size_product;
mod append_to_uninitialized_buffer;
mod array_compared_with_null;
mod array_drops_terminator;
mod array_parameter_with_size;
mod assert_side_effect;
mod assert_string_literal;
mod assignment_in_argument;
mod assignment_in_condition;
mod auto_storage_class;
mod bit_field_of_narrow_type;
mod bitwise_operator_on_truth_values;
mod bitwise_precedence;
mod block_address_escapes;
mod bool_literal_comparison;
mod boolean_returned_through_if;
mod boolean_ternary;
mod build_time_macro;
mod byte_size_as_loop_count;
mod calloc_size_first;
mod case_label_in_nested_block;
mod case_range;
mod cast_drops_const;
mod chained_assignment;
mod chained_comparison;
mod char_array_index;
mod char_compared_with_eof;
mod char_literal_as_pointer;
mod character_compared_with_null;
mod check_after_dereference;
mod check_then_open;
mod chroot_without_chdir;
mod code_before_first_case;
mod collapsible_if;
mod comma_in_condition;
mod comma_operator;
mod comment_opens_inside_comment;
mod commented_out_code;
mod comparator_subtracts;
mod compare_result_as_condition;
mod compare_with_empty_string;
mod comparison_assigned_to_result;
mod comparison_outside_type_range;
mod comparison_result_as_one;
mod complex_condition;
mod condition_wait_without_loop;
mod conditional_directive_depth;
mod conditional_without_middle;
mod confusable_name;
mod const_value_parameter_in_declaration;
mod constant_assignment_condition;
mod constant_if_condition;
mod constant_index_out_of_bounds;
mod constant_overflow;
mod constant_size_exceeds_array;
mod continue_statement;
mod copy_onto_itself;
mod cplusplus_keyword_as_name;
mod ctype_plain_char;
mod cyclomatic_complexity;
mod dead_store;
mod deep_nesting;
mod deep_pointer_nesting;
mod default_not_last;
mod defined_in_macro_body;
mod descriptor_tested_positive;
mod diagnostic_pragma_not_restored;
mod direct_recursion;
mod directive_extra_tokens;
mod directive_in_macro_arguments;
mod discarded_allocation;
mod division_by_zero;
mod double_close;
mod double_free;
mod duplicate_case;
mod duplicate_condition;
mod duplicate_include;
mod ecb_cipher_mode;
mod else_after_jump;
mod else_if_without_else;
mod empty_block;
mod empty_function_body;
mod empty_if_body;
mod empty_loop_body;
mod empty_parameter_list;
mod empty_struct;
mod endif_comment_mismatch;
mod endless_loop_without_exit;
mod enum_compared_with_other_enum;
mod enum_partly_initialized;
mod enumerator_value_repeated;
mod erased_before_free;
mod errno_declared_by_hand;
mod errno_not_cleared;
mod exit_status_out_of_range;
mod expression_without_effect;
mod extern_declaration_in_source;
mod extern_in_block;
mod fallthrough;
mod feof_loop;
mod fgets_result_ignored;
mod fixed_temporary_path;
mod floating_equality;
mod floating_loop_counter;
mod flush_input_stream;
mod for_without_init_or_step;
mod format_arguments;
mod format_from_variable;
mod free_non_heap;
mod free_pointer_offset;
mod function_count;
mod function_declared_in_block;
mod function_declared_twice;
mod function_like_macro;
mod gets;
mod getwd;
mod goto_backward;
mod goto_into_block;
mod goto_statement;
mod group_dropped_after_user;
mod hardcoded_credential;
mod hardcoded_ip_address;
mod header_defines_function;
mod header_defines_variable;
mod header_name_undefined_character;
mod hex_escape_swallows_digits;
mod identical_branches;
mod identical_case_bodies;
mod identical_operands;
mod ignored_error_result;
mod ignored_privilege_change;
mod implicit_int_function;
mod impossible_condition;
mod impossible_mask_comparison;
mod include_absolute_path;
mod include_after_code;
mod include_count;
mod include_guard_defines_other_name;
mod index_at_allocation_size;
mod index_at_array_size;
mod index_at_declared_length;
mod infinite_recursion;
mod inline_assembly;
mod inline_without_storage_class;
mod insecure_temporary_file;
mod integer_cast_to_pointer;
mod integer_division_to_floating;
mod invalid_open_mode;
mod label_address;
mod large_stack_array;
mod last_character_of_empty_string;
mod leak_on_early_return;
mod library_function_defined;
mod line_comment_continued;
mod literal_copy_overflows_array;
mod literal_cryptographic_key;
mod literal_given_to_writing_function;
mod local_address_in_global;
mod local_hides_global;
mod lock_order_inversion;
mod logical_operator_with_constant;
mod long_file;
mod long_function;
mod long_line;
mod loop_condition_never_changes;
mod loop_counter_assigned;
mod loop_index_plus_one_past_end;
mod loop_past_array_end;
mod loop_runs_once;
mod loop_steps_other_variable;
mod loop_with_several_breaks;
mod lowercase_long_suffix;
mod lowercase_object_macro;
mod macro_body_unparenthesized;
mod macro_defined_in_function;
mod macro_named_like_keyword;
mod macro_parameter_unparenthesized;
mod macro_parameter_unused;
mod macro_redefined;
mod macro_repeats_side_effect;
mod macro_statements_unwrapped;
mod macro_trailing_semicolon;
mod magic_number;
mod main_parameters_unusual;
mod malloc_strlen;
mod maybe_uninitialized_read;
mod memset_character_zero;
mod memset_swapped;
mod memset_value_truncated;
mod misleading_indentation;
mod missing_final_newline;
mod missing_include_guard;
mod missing_return_value;
mod mixed_declarators;
mod mixed_logical_operators;
mod multi_character_constant;
mod mutable_global_variable;
mod mutex_locked_twice;
mod mutex_never_unlocked;
mod mutex_unlocked_twice;
mod narrow_loop_counter;
mod narrow_product_widened;
mod negative_left_shift;
mod negative_to_unsigned;
mod nested_conditional;
mod nested_function;
mod nested_loop_same_counter;
mod nested_sizeof;
mod nested_switch;
mod nesting_weighted_complexity;
mod neutral_arithmetic;
mod non_reentrant_function;
mod not_precedence;
mod null_as_integer;
mod null_check_before_free;
mod null_dereference;
mod null_on_some_path;
mod obsolete_header;
mod obsolete_posix_function;
mod octal_literal;
mod odd_test_on_signed;
mod old_style_definition;
mod one_element_trailing_array;
mod open_create_without_mode;
mod outdated_tls_protocol;
mod overflow_check_relies_on_wrap;
mod pack_pragma_not_restored;
mod parameter_names_differ;
mod parameter_reassigned;
mod parts;
mod plain_int_bit_field;
mod pointer_offset_scaled_twice;
mod pointer_ordered_with_zero;
mod pointer_parameter_could_be_const;
mod pointer_to_narrow_integer;
mod predictable_secret;
mod printf_of_plain_string;
mod printf_writes_count;
mod putenv_local_buffer;
mod qualified_return_type;
mod range_designator;
mod read_length_unchecked;
mod realloc_same_pointer;
mod realloc_to_zero;
mod redundant_continue;
mod redundant_return;
mod register_storage;
mod release_mismatch;
mod remainder_by_one;
mod reserved_identifier;
mod result_only_call_discarded;
mod return_freed_pointer;
mod return_local_address;
mod return_value_in_void_function;
mod return_with_mutex_locked;
mod reversed_compound_assignment;
mod scanf_result_ignored;
mod scanf_unbounded_string;
mod self_assignment;
mod self_initialization;
mod setjmp_longjmp;
mod several_declarators;
mod shadowed_variable;
mod shell_command_call;
mod shell_command_from_variable;
mod shift_into_sign_bit;
mod shift_mixed_with_arithmetic;
mod shift_range;
mod short_asymmetric_key;
mod signal_function;
mod signal_handler_unsafe_call;
mod signal_handler_writes_plain_global;
mod signed_one_bit_field;
mod signed_unsigned_comparison;
mod single_case_switch;
mod size_of_larger_buffer;
mod sizeof_array_parameter;
mod sizeof_char_factor;
mod sizeof_division_mismatch;
mod sizeof_literal;
mod sizeof_pointer_allocation;
mod sizeof_pointer_length;
mod sizeof_side_effect;
mod snprintf_result_accumulated;
mod source_file_included;
mod sprintf_reads_destination;
mod sscanf_unbounded_string;
mod statement_expression;
mod statements_on_one_line;
mod static_declared_defined_without;
mod static_function_in_header;
mod stray_semicolon;
mod stream_character_in_char;
mod stream_not_closed;
mod string_comparison;
mod string_copy_overlaps;
mod string_list_missing_comma;
mod string_literal_as_character;
mod string_literal_pointer;
mod string_literal_write;
mod stringize_with_paste;
mod strlen_emptiness_test;
mod strlen_in_loop_condition;
mod strlen_offset_allocation;
mod strncat_size;
mod strncmp_short_length;
mod strncpy_fills_whole_array;
mod strncpy_source_length;
mod struct_compared_bytewise;
mod switch_body_not_block;
mod switch_missing_enumerator;
mod switch_on_boolean;
mod switch_without_case;
mod switch_without_default;
mod terminator_past_full_read;
mod thread_gets_loop_variable_address;
mod time_in_narrow_integer;
mod tls_verification_disabled;
mod todo_comment;
mod too_many_cases;
mod too_many_fields;
mod too_many_locals;
mod too_many_parameters;
mod too_many_returns;
mod trailing_whitespace;
mod trigraph_in_string;
mod truncation_test_off_by_one;
mod typedef_hides_pointer;
mod umask_zero;
mod unbounded_sprintf;
mod unbounded_string_copy;
mod unbraced_body;
mod unchecked_allocation_use;
mod unchecked_null_result_used;
mod unchecked_number_parse;
mod undef_directive;
mod uninitialized_const_local;
mod uninitialized_read;
mod unknown_escape_sequence;
mod unreachable_code;
mod unsequenced_modification;
mod unsigned_negation;
mod unsigned_zero_comparison;
mod unused_label;
mod unused_local_typedef;
mod unused_macro;
mod unused_parameter;
mod unused_static_function;
mod unused_static_variable;
mod unused_variable;
mod use_after_close;
mod use_after_free;
mod va_arg_promoted_type;
mod va_start_not_last_parameter;
mod va_start_without_end;
mod variable_length_array;
mod vfork_call;
mod void_main;
mod void_pointer_arithmetic;
mod weak_cryptography;
mod world_writable_mode;
mod wrong_loop_direction;
mod zero_as_null_pointer;
mod zero_length_array;

/// Every rule of the pack.
#[must_use]
#[allow(clippy::too_many_lines, reason = "a list of the rules, which reads best in one piece")]
pub fn all() -> Vec<Box<dyn Rule>> {
    let mut rules: Vec<Box<dyn Rule>> = vec![
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(duplicate_condition::DuplicateCondition::new()),
        Box::new(duplicate_case::DuplicateCase::new()),
        Box::new(identical_branches::IdenticalBranches::new()),
        Box::new(sizeof_array_parameter::SizeofArrayParameter::new()),
        Box::new(sizeof_pointer_length::SizeofPointerLength::new()),
        Box::new(memset_swapped::MemsetSwapped::new()),
        Box::new(format_arguments::FormatArguments::new()),
        Box::new(shift_range::ShiftRange::new()),
        Box::new(unsigned_zero_comparison::UnsignedZeroComparison::new()),
        Box::new(return_local_address::ReturnLocalAddress::new()),
        Box::new(gets::Gets::new()),
        Box::new(free_non_heap::FreeNonHeap::new()),
        Box::new(double_free::DoubleFree::new()),
        Box::new(string_comparison::StringComparison::new()),
        Box::new(empty_if_body::EmptyIfBody::new()),
        Box::new(constant_assignment_condition::ConstantAssignmentCondition::new()),
        Box::new(bitwise_precedence::BitwisePrecedence::new()),
        Box::new(strncat_size::StrncatSize::new()),
        Box::new(fallthrough::Fallthrough::new()),
        Box::new(malloc_strlen::MallocStrlen::new()),
        Box::new(not_precedence::NotPrecedence::new()),
        Box::new(assignment_in_condition::AssignmentInCondition::new()),
        Box::new(strncpy_source_length::StrncpySourceLength::new()),
        Box::new(empty_parameter_list::EmptyParameterList::new()),
        Box::new(lowercase_long_suffix::LowercaseLongSuffix::new()),
        Box::new(use_after_free::UseAfterFree::new()),
        Box::new(free_pointer_offset::FreePointerOffset::new()),
        Box::new(realloc_same_pointer::ReallocSamePointer::new()),
        Box::new(discarded_allocation::DiscardedAllocation::new()),
        Box::new(sizeof_pointer_allocation::SizeofPointerAllocation::new()),
        Box::new(nested_sizeof::NestedSizeof::new()),
        Box::new(allocation_size_product::AllocationSizeProduct::new()),
        Box::new(copy_onto_itself::CopyOntoItself::new()),
        Box::new(sprintf_reads_destination::SprintfReadsDestination::new()),
        Box::new(constant_size_exceeds_array::ConstantSizeExceedsArray::new()),
        Box::new(constant_index_out_of_bounds::ConstantIndexOutOfBounds::new()),
        Box::new(loop_past_array_end::LoopPastArrayEnd::new()),
        Box::new(string_literal_write::StringLiteralWrite::new()),
        Box::new(array_drops_terminator::ArrayDropsTerminator::new()),
        Box::new(scanf_unbounded_string::ScanfUnboundedString::new()),
        Box::new(unbounded_string_copy::UnboundedStringCopy::new()),
        Box::new(unbounded_sprintf::UnboundedSprintf::new()),
        Box::new(alloca_call::AllocaCall::new()),
        Box::new(check_after_dereference::CheckAfterDereference::new()),
        Box::new(null_dereference::NullDereference::new()),
        Box::new(unchecked_allocation_use::UncheckedAllocationUse::new()),
        Box::new(leak_on_early_return::LeakOnEarlyReturn::new()),
        Box::new(release_mismatch::ReleaseMismatch::new()),
        Box::new(erased_before_free::ErasedBeforeFree::new()),
        Box::new(sscanf_unbounded_string::SscanfUnboundedString::new()),
        Box::new(division_by_zero::DivisionByZero::new()),
        Box::new(constant_overflow::ConstantOverflow::new()),
        Box::new(shift_into_sign_bit::ShiftIntoSignBit::new()),
        Box::new(negative_left_shift::NegativeLeftShift::new()),
        Box::new(integer_division_to_floating::IntegerDivisionToFloating::new()),
        Box::new(floating_equality::FloatingEquality::new()),
        Box::new(floating_loop_counter::FloatingLoopCounter::new()),
        Box::new(remainder_by_one::RemainderByOne::new()),
        Box::new(unsequenced_modification::UnsequencedModification::new()),
        Box::new(reversed_compound_assignment::ReversedCompoundAssignment::new()),
        Box::new(local_address_in_global::LocalAddressInGlobal::new()),
        Box::new(uninitialized_read::UninitializedRead::new()),
        Box::new(void_main::VoidMain::new()),
        Box::new(unreachable_code::UnreachableCode::new()),
        Box::new(empty_loop_body::EmptyLoopBody::new()),
        Box::new(comma_in_condition::CommaInCondition::new()),
        Box::new(expression_without_effect::ExpressionWithoutEffect::new()),
        Box::new(impossible_condition::ImpossibleCondition::new()),
        Box::new(goto_into_block::GotoIntoBlock::new()),
        Box::new(unused_label::UnusedLabel::new()),
        Box::new(duplicate_include::DuplicateInclude::new()),
        Box::new(switch_without_default::SwitchWithoutDefault::new()),
        Box::new(default_not_last::DefaultNotLast::new()),
        Box::new(nested_conditional::NestedConditional::new()),
        Box::new(empty_block::EmptyBlock::new()),
        Box::new(collapsible_if::CollapsibleIf::new()),
        Box::new(else_after_jump::ElseAfterJump::new()),
        Box::new(constant_if_condition::ConstantIfCondition::new()),
        Box::new(bool_literal_comparison::BoolLiteralComparison::new()),
        Box::new(boolean_ternary::BooleanTernary::new()),
        Box::new(loop_counter_assigned::LoopCounterAssigned::new()),
        Box::new(misleading_indentation::MisleadingIndentation::new()),
        Box::new(signed_one_bit_field::SignedOneBitField::new()),
        Box::new(comparison_result_as_one::ComparisonResultAsOne::new()),
        Box::new(char_compared_with_eof::CharComparedWithEof::new()),
        Box::new(feof_loop::FeofLoop::new()),
        Box::new(ctype_plain_char::CtypePlainChar::new()),
        Box::new(assert_side_effect::AssertSideEffect::new()),
        Box::new(errno_not_cleared::ErrnoNotCleared::new()),
        Box::new(ignored_privilege_change::IgnoredPrivilegeChange::new()),
        Box::new(chroot_without_chdir::ChrootWithoutChdir::new()),
        Box::new(shell_command_from_variable::ShellCommandFromVariable::new()),
        Box::new(insecure_temporary_file::InsecureTemporaryFile::new()),
        Box::new(predictable_secret::PredictableSecret::new()),
        Box::new(weak_cryptography::WeakCryptography::new()),
        Box::new(tls_verification_disabled::TlsVerificationDisabled::new()),
        Box::new(hardcoded_credential::HardcodedCredential::new()),
        Box::new(world_writable_mode::WorldWritableMode::new()),
        Box::new(check_then_open::CheckThenOpen::new()),
        Box::new(getwd::Getwd::new()),
        Box::new(non_reentrant_function::NonReentrantFunction::new()),
        Box::new(unchecked_number_parse::UncheckedNumberParse::new()),
        Box::new(format_from_variable::FormatFromVariable::new()),
        Box::new(printf_writes_count::PrintfWritesCount::new()),
        Box::new(strncmp_short_length::StrncmpShortLength::new()),
        Box::new(open_create_without_mode::OpenCreateWithoutMode::new()),
        Box::new(memset_value_truncated::MemsetValueTruncated::new()),
        Box::new(putenv_local_buffer::PutenvLocalBuffer::new()),
        Box::new(strlen_in_loop_condition::StrlenInLoopCondition::new()),
        Box::new(long_function::LongFunction::new()),
        Box::new(too_many_parameters::TooManyParameters::new()),
        Box::new(deep_nesting::DeepNesting::new()),
        Box::new(cyclomatic_complexity::CyclomaticComplexity::new()),
        Box::new(complex_condition::ComplexCondition::new()),
        Box::new(long_file::LongFile::new()),
        Box::new(too_many_returns::TooManyReturns::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(commented_out_code::CommentedOutCode::new()),
        Box::new(unused_static_function::UnusedStaticFunction::new()),
        Box::new(unused_variable::UnusedVariable::new()),
        Box::new(shadowed_variable::ShadowedVariable::new()),
        Box::new(old_style_definition::OldStyleDefinition::new()),
        Box::new(register_storage::RegisterStorage::new()),
        Box::new(stray_semicolon::StraySemicolon::new()),
        Box::new(macro_body_unparenthesized::MacroBodyUnparenthesized::new()),
        Box::new(macro_parameter_unparenthesized::MacroParameterUnparenthesized::new()),
        Box::new(missing_include_guard::MissingIncludeGuard::new()),
        Box::new(string_literal_pointer::StringLiteralPointer::new()),
        Box::new(mixed_declarators::MixedDeclarators::new()),
        Box::new(setjmp_longjmp::SetjmpLongjmp::new()),
        Box::new(double_close::DoubleClose::new()),
        Box::new(stream_not_closed::StreamNotClosed::new()),
        Box::new(null_on_some_path::NullOnSomePath::new()),
        Box::new(maybe_uninitialized_read::MaybeUninitializedRead::new()),
        Box::new(use_after_close::UseAfterClose::new()),
        Box::new(return_freed_pointer::ReturnFreedPointer::new()),
        Box::new(macro_repeats_side_effect::MacroRepeatsSideEffect::new()),
        Box::new(dead_store::DeadStore::new()),
        Box::new(infinite_recursion::InfiniteRecursion::new()),
        Box::new(missing_return_value::MissingReturnValue::new()),
        Box::new(sizeof_side_effect::SizeofSideEffect::new()),
        Box::new(pointer_to_narrow_integer::PointerToNarrowInteger::new()),
        Box::new(char_array_index::CharArrayIndex::new()),
        Box::new(abs_argument_type::AbsArgumentType::new()),
        Box::new(loop_steps_other_variable::LoopStepsOtherVariable::new()),
        Box::new(wrong_loop_direction::WrongLoopDirection::new()),
        Box::new(nested_loop_same_counter::NestedLoopSameCounter::new()),
        Box::new(strlen_offset_allocation::StrlenOffsetAllocation::new()),
        Box::new(memset_character_zero::MemsetCharacterZero::new()),
        Box::new(address_as_condition::AddressAsCondition::new()),
        Box::new(assert_string_literal::AssertStringLiteral::new()),
        Box::new(multi_character_constant::MultiCharacterConstant::new()),
        Box::new(comment_opens_inside_comment::CommentOpensInsideComment::new()),
        Box::new(line_comment_continued::LineCommentContinued::new()),
        Box::new(comparison_outside_type_range::ComparisonOutsideTypeRange::new()),
        Box::new(sizeof_division_mismatch::SizeofDivisionMismatch::new()),
        Box::new(sizeof_literal::SizeofLiteral::new()),
        Box::new(invalid_open_mode::InvalidOpenMode::new()),
        Box::new(chained_comparison::ChainedComparison::new()),
        Box::new(code_before_first_case::CodeBeforeFirstCase::new()),
        Box::new(pointer_ordered_with_zero::PointerOrderedWithZero::new()),
        Box::new(character_compared_with_null::CharacterComparedWithNull::new()),
        Box::new(impossible_mask_comparison::ImpossibleMaskComparison::new()),
        Box::new(time_in_narrow_integer::TimeInNarrowInteger::new()),
        Box::new(stream_character_in_char::StreamCharacterInChar::new()),
        Box::new(calloc_size_first::CallocSizeFirst::new()),
        Box::new(flush_input_stream::FlushInputStream::new()),
        Box::new(scanf_result_ignored::ScanfResultIgnored::new()),
        Box::new(narrow_product_widened::NarrowProductWidened::new()),
        Box::new(self_initialization::SelfInitialization::new()),
        Box::new(string_list_missing_comma::StringListMissingComma::new()),
        Box::new(cast_drops_const::CastDropsConst::new()),
        Box::new(switch_missing_enumerator::SwitchMissingEnumerator::new()),
        Box::new(signal_handler_unsafe_call::SignalHandlerUnsafeCall::new()),
        Box::new(implicit_int_function::ImplicitIntFunction::new()),
        Box::new(header_defines_variable::HeaderDefinesVariable::new()),
        Box::new(macro_trailing_semicolon::MacroTrailingSemicolon::new()),
        Box::new(macro_statements_unwrapped::MacroStatementsUnwrapped::new()),
        Box::new(large_stack_array::LargeStackArray::new()),
        Box::new(compare_result_as_condition::CompareResultAsCondition::new()),
        Box::new(vfork_call::VforkCall::new()),
        Box::new(group_dropped_after_user::GroupDroppedAfterUser::new()),
        Box::new(hardcoded_ip_address::HardcodedIpAddress::new()),
        Box::new(obsolete_posix_function::ObsoletePosixFunction::new()),
        Box::new(octal_literal::OctalLiteral::new()),
        Box::new(variable_length_array::VariableLengthArray::new()),
        Box::new(unused_static_variable::UnusedStaticVariable::new()),
        Box::new(unused_macro::UnusedMacro::new()),
        Box::new(source_file_included::SourceFileIncluded::new()),
        Box::new(reserved_identifier::ReservedIdentifier::new()),
        Box::new(null_check_before_free::NullCheckBeforeFree::new()),
        Box::new(single_case_switch::SingleCaseSwitch::new()),
        Box::new(else_if_without_else::ElseIfWithoutElse::new()),
        Box::new(strlen_emptiness_test::StrlenEmptinessTest::new()),
        Box::new(unsigned_negation::UnsignedNegation::new()),
        Box::new(trigraph_in_string::TrigraphInString::new()),
        Box::new(static_function_in_header::StaticFunctionInHeader::new()),
        Box::new(nesting_weighted_complexity::NestingWeightedComplexity::new()),
        Box::new(long_line::LongLine::new()),
        Box::new(conditional_directive_depth::ConditionalDirectiveDepth::new()),
        Box::new(too_many_fields::TooManyFields::new()),
        Box::new(too_many_cases::TooManyCases::new()),
        Box::new(too_many_locals::TooManyLocals::new()),
        Box::new(unused_parameter::UnusedParameter::new()),
        Box::new(parameter_reassigned::ParameterReassigned::new()),
        Box::new(include_guard_defines_other_name::IncludeGuardDefinesOtherName::new()),
        Box::new(undef_directive::UndefDirective::new()),
        Box::new(macro_defined_in_function::MacroDefinedInFunction::new()),
        Box::new(stringize_with_paste::StringizeWithPaste::new()),
        Box::new(directive_in_macro_arguments::DirectiveInMacroArguments::new()),
        Box::new(include_after_code::IncludeAfterCode::new()),
        Box::new(header_name_undefined_character::HeaderNameUndefinedCharacter::new()),
        Box::new(include_absolute_path::IncludeAbsolutePath::new()),
        Box::new(macro_named_like_keyword::MacroNamedLikeKeyword::new()),
        Box::new(lowercase_object_macro::LowercaseObjectMacro::new()),
        Box::new(defined_in_macro_body::DefinedInMacroBody::new()),
        Box::new(directive_extra_tokens::DirectiveExtraTokens::new()),
        Box::new(macro_redefined::MacroRedefined::new()),
        Box::new(endif_comment_mismatch::EndifCommentMismatch::new()),
        Box::new(macro_parameter_unused::MacroParameterUnused::new()),
        Box::new(goto_statement::GotoStatement::new()),
        Box::new(goto_backward::GotoBackward::new()),
        Box::new(case_label_in_nested_block::CaseLabelInNestedBlock::new()),
        Box::new(switch_on_boolean::SwitchOnBoolean::new()),
        Box::new(switch_without_case::SwitchWithoutCase::new()),
        Box::new(switch_body_not_block::SwitchBodyNotBlock::new()),
        Box::new(loop_runs_once::LoopRunsOnce::new()),
        Box::new(continue_statement::ContinueStatement::new()),
        Box::new(loop_with_several_breaks::LoopWithSeveralBreaks::new()),
        Box::new(redundant_continue::RedundantContinue::new()),
        Box::new(redundant_return::RedundantReturn::new()),
        Box::new(boolean_returned_through_if::BooleanReturnedThroughIf::new()),
        Box::new(empty_function_body::EmptyFunctionBody::new()),
        Box::new(direct_recursion::DirectRecursion::new()),
        Box::new(case_range::CaseRange::new()),
        Box::new(conditional_without_middle::ConditionalWithoutMiddle::new()),
        Box::new(statement_expression::StatementExpression::new()),
        Box::new(comma_operator::CommaOperator::new()),
        Box::new(chained_assignment::ChainedAssignment::new()),
        Box::new(assignment_in_argument::AssignmentInArgument::new()),
        Box::new(statements_on_one_line::StatementsOnOneLine::new()),
        Box::new(unbraced_body::UnbracedBody::new()),
        Box::new(missing_final_newline::MissingFinalNewline::new()),
        Box::new(trailing_whitespace::TrailingWhitespace::new()),
        Box::new(function_count::FunctionCount::new()),
        Box::new(logical_operator_with_constant::LogicalOperatorWithConstant::new()),
        Box::new(bitwise_operator_on_truth_values::BitwiseOperatorOnTruthValues::new()),
        Box::new(shift_mixed_with_arithmetic::ShiftMixedWithArithmetic::new()),
        Box::new(odd_test_on_signed::OddTestOnSigned::new()),
        Box::new(neutral_arithmetic::NeutralArithmetic::new()),
        Box::new(qualified_return_type::QualifiedReturnType::new()),
        Box::new(zero_as_null_pointer::ZeroAsNullPointer::new()),
        Box::new(null_as_integer::NullAsInteger::new()),
        Box::new(void_pointer_arithmetic::VoidPointerArithmetic::new()),
        Box::new(mixed_logical_operators::MixedLogicalOperators::new()),
        Box::new(several_declarators::SeveralDeclarators::new()),
        Box::new(function_declared_in_block::FunctionDeclaredInBlock::new()),
        Box::new(extern_in_block::ExternInBlock::new()),
        Box::new(extern_declaration_in_source::ExternDeclarationInSource::new()),
        Box::new(inline_without_storage_class::InlineWithoutStorageClass::new()),
        Box::new(uninitialized_const_local::UninitializedConstLocal::new()),
        Box::new(typedef_hides_pointer::TypedefHidesPointer::new()),
        Box::new(plain_int_bit_field::PlainIntBitField::new()),
        Box::new(bit_field_of_narrow_type::BitFieldOfNarrowType::new()),
        Box::new(zero_length_array::ZeroLengthArray::new()),
        Box::new(one_element_trailing_array::OneElementTrailingArray::new()),
        Box::new(enum_partly_initialized::EnumPartlyInitialized::new()),
        Box::new(enumerator_value_repeated::EnumeratorValueRepeated::new()),
        Box::new(array_parameter_with_size::ArrayParameterWithSize::new()),
        Box::new(deep_pointer_nesting::DeepPointerNesting::new()),
        Box::new(auto_storage_class::AutoStorageClass::new()),
        Box::new(result_only_call_discarded::ResultOnlyCallDiscarded::new()),
        Box::new(realloc_to_zero::ReallocToZero::new()),
        Box::new(allocation_of_zero_bytes::AllocationOfZeroBytes::new()),
        Box::new(errno_declared_by_hand::ErrnoDeclaredByHand::new()),
        Box::new(main_parameters_unusual::MainParametersUnusual::new()),
        Box::new(unchecked_null_result_used::UncheckedNullResultUsed::new()),
        Box::new(umask_zero::UmaskZero::new()),
        Box::new(outdated_tls_protocol::OutdatedTlsProtocol::new()),
        Box::new(short_asymmetric_key::ShortAsymmetricKey::new()),
        Box::new(fixed_temporary_path::FixedTemporaryPath::new()),
        Box::new(struct_compared_bytewise::StructComparedBytewise::new()),
        Box::new(string_copy_overlaps::StringCopyOverlaps::new()),
        Box::new(index_at_array_size::IndexAtArraySize::new()),
        Box::new(sizeof_char_factor::SizeofCharFactor::new()),
        Box::new(fgets_result_ignored::FgetsResultIgnored::new()),
        Box::new(size_of_larger_buffer::SizeOfLargerBuffer::new()),
        Box::new(cplusplus_keyword_as_name::CplusplusKeywordAsName::new()),
        Box::new(library_function_defined::LibraryFunctionDefined::new()),
        Box::new(parameter_names_differ::ParameterNamesDiffer::new()),
        Box::new(function_declared_twice::FunctionDeclaredTwice::new()),
        Box::new(static_declared_defined_without::StaticDeclaredDefinedWithout::new()),
        Box::new(local_hides_global::LocalHidesGlobal::new()),
        Box::new(unused_local_typedef::UnusedLocalTypedef::new()),
        Box::new(signal_function::SignalFunction::new()),
        Box::new(shell_command_call::ShellCommandCall::new()),
        Box::new(return_value_in_void_function::ReturnValueInVoidFunction::new()),
        Box::new(array_compared_with_null::ArrayComparedWithNull::new()),
        Box::new(pack_pragma_not_restored::PackPragmaNotRestored::new()),
        Box::new(hex_escape_swallows_digits::HexEscapeSwallowsDigits::new()),
        Box::new(unknown_escape_sequence::UnknownEscapeSequence::new()),
        Box::new(function_like_macro::FunctionLikeMacro::new()),
        Box::new(magic_number::MagicNumber::new()),
        Box::new(nested_switch::NestedSwitch::new()),
        Box::new(for_without_init_or_step::ForWithoutInitOrStep::new()),
        Box::new(build_time_macro::BuildTimeMacro::new()),
        Box::new(inline_assembly::InlineAssembly::new()),
        Box::new(diagnostic_pragma_not_restored::DiagnosticPragmaNotRestored::new()),
        Box::new(confusable_name::ConfusableName::new()),
        Box::new(exit_status_out_of_range::ExitStatusOutOfRange::new()),
        Box::new(ignored_error_result::IgnoredErrorResult::new()),
        Box::new(overflow_check_relies_on_wrap::OverflowCheckReliesOnWrap::new()),
        Box::new(narrow_loop_counter::NarrowLoopCounter::new()),
        Box::new(signed_unsigned_comparison::SignedUnsignedComparison::new()),
        Box::new(block_address_escapes::BlockAddressEscapes::new()),
        Box::new(empty_struct::EmptyStruct::new()),
        Box::new(const_value_parameter_in_declaration::ConstValueParameterInDeclaration::new()),
        Box::new(loop_condition_never_changes::LoopConditionNeverChanges::new()),
        Box::new(nested_function::NestedFunction::new()),
        Box::new(label_address::LabelAddress::new()),
        Box::new(range_designator::RangeDesignator::new()),
        Box::new(obsolete_header::ObsoleteHeader::new()),
        Box::new(va_arg_promoted_type::VaArgPromotedType::new()),
        Box::new(va_start_without_end::VaStartWithoutEnd::new()),
        Box::new(va_start_not_last_parameter::VaStartNotLastParameter::new()),
        Box::new(identical_case_bodies::IdenticalCaseBodies::new()),
        Box::new(include_count::IncludeCount::new()),
        Box::new(integer_cast_to_pointer::IntegerCastToPointer::new()),
        Box::new(negative_to_unsigned::NegativeToUnsigned::new()),
        Box::new(enum_compared_with_other_enum::EnumComparedWithOtherEnum::new()),
        Box::new(literal_cryptographic_key::LiteralCryptographicKey::new()),
        Box::new(ecb_cipher_mode::EcbCipherMode::new()),
        Box::new(signal_handler_writes_plain_global::SignalHandlerWritesPlainGlobal::new()),
        Box::new(mutable_global_variable::MutableGlobalVariable::new()),
        Box::new(pointer_parameter_could_be_const::PointerParameterCouldBeConst::new()),
        Box::new(mutex_locked_twice::MutexLockedTwice::new()),
        Box::new(mutex_never_unlocked::MutexNeverUnlocked::new()),
        Box::new(descriptor_tested_positive::DescriptorTestedPositive::new()),
        Box::new(snprintf_result_accumulated::SnprintfResultAccumulated::new()),
        Box::new(comparator_subtracts::ComparatorSubtracts::new()),
        Box::new(header_defines_function::HeaderDefinesFunction::new()),
        Box::new(char_literal_as_pointer::CharLiteralAsPointer::new()),
        Box::new(string_literal_as_character::StringLiteralAsCharacter::new()),
        Box::new(allocation_result_cast::AllocationResultCast::new()),
        Box::new(compare_with_empty_string::CompareWithEmptyString::new()),
        Box::new(printf_of_plain_string::PrintfOfPlainString::new()),
        Box::new(literal_given_to_writing_function::LiteralGivenToWritingFunction::new()),
        Box::new(endless_loop_without_exit::EndlessLoopWithoutExit::new()),
        Box::new(literal_copy_overflows_array::LiteralCopyOverflowsArray::new()),
        Box::new(terminator_past_full_read::TerminatorPastFullRead::new()),
        Box::new(byte_size_as_loop_count::ByteSizeAsLoopCount::new()),
        Box::new(condition_wait_without_loop::ConditionWaitWithoutLoop::new()),
        Box::new(index_at_allocation_size::IndexAtAllocationSize::new()),
        Box::new(last_character_of_empty_string::LastCharacterOfEmptyString::new()),
        Box::new(pointer_offset_scaled_twice::PointerOffsetScaledTwice::new()),
        Box::new(return_with_mutex_locked::ReturnWithMutexLocked::new()),
        Box::new(strncpy_fills_whole_array::StrncpyFillsWholeArray::new()),
        Box::new(thread_gets_loop_variable_address::ThreadGetsLoopVariableAddress::new()),
        Box::new(append_to_uninitialized_buffer::AppendToUninitializedBuffer::new()),
        Box::new(truncation_test_off_by_one::TruncationTestOffByOne::new()),
        Box::new(comparison_assigned_to_result::ComparisonAssignedToResult::new()),
        Box::new(lock_order_inversion::LockOrderInversion::new()),
        Box::new(loop_index_plus_one_past_end::LoopIndexPlusOnePastEnd::new()),
        Box::new(mutex_unlocked_twice::MutexUnlockedTwice::new()),
        Box::new(read_length_unchecked::ReadLengthUnchecked::new()),
        Box::new(index_at_declared_length::IndexAtDeclaredLength::new()),
    ];
    rules.extend(across_calls::rules());
    rules
}

/// Metadata of a rule in the `tx0/c` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo::new("c", name, tier, level, tags, summary)
}

/// Functions of the C library that the rules know by name. A file that defines one of
/// them as a macro, or declares something else of the name, has its own.
const LIBRARY: &[&[u8]] = &[
    b"memset",
    b"memcpy",
    b"memmove",
    b"memcmp",
    b"memchr",
    b"bzero",
    b"strcpy",
    b"strncpy",
    b"strcat",
    b"strncat",
    b"strcmp",
    b"strncmp",
    b"strcasecmp",
    b"strncasecmp",
    b"strlen",
    b"strnlen",
    b"strchr",
    b"strrchr",
    b"strstr",
    b"strdup",
    b"strndup",
    b"strtol",
    b"strtoul",
    b"strtoll",
    b"strtoull",
    b"strtod",
    b"atoi",
    b"atol",
    b"printf",
    b"fprintf",
    b"sprintf",
    b"snprintf",
    b"dprintf",
    b"vprintf",
    b"vfprintf",
    b"vsprintf",
    b"vsnprintf",
    b"puts",
    b"fputs",
    b"fwrite",
    b"fread",
    b"fopen",
    b"fclose",
    b"malloc",
    b"calloc",
    b"realloc",
    b"free",
    b"abs",
    b"labs",
    b"exit",
    b"abort",
    b"qsort",
    b"bsearch",
    b"gets",
    b"fgets",
    b"strlcpy",
    b"strlcat",
];

/// Whether a name certainly calls a function rather than a macro that may treat its
/// arguments differently: a function of the C library, or one the file declares, and in
/// either case not a macro defined in the file.
pub(crate) fn known_function(scopes: &Scopes<'_>, name: &[u8]) -> bool {
    if scopes.is_macro(name) {
        return false;
    }
    scopes.declares_function(name) || (LIBRARY.contains(&name) && !scopes.mentions(name))
}

/// Whether a call by this name is the C library's function of that name: the file neither
/// defines it as a macro nor declares anything of the name.
pub(crate) fn library_function(scopes: &Scopes<'_>, name: &[u8]) -> bool {
    !scopes.mentions(name)
}

/// Whether code can be judged as written: it is not given to a macro, it has no directive
/// inside, and the parser did not have to recover around it.
pub(crate) fn as_written(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> bool {
    !in_macro_use(node, |name| known_function(scopes, name)) && !has_directive(node) && !recovered(node)
}

/// Whether every name in an expression refers to a declaration in the file, and none to a
/// macro or to something declared elsewhere.
pub(crate) fn names_resolve(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    std::iter::once(expr)
        .chain(expr.descendants())
        .filter(|n| n.kind() == tx0_c::kind::NAME_REF)
        .all(|n| matches!(scopes.resolve(n), Target::Decl(_)))
}

/// The variable a condition tests for NULL, as `!p`, `p == NULL` or `0 == p` do, or with
/// `null` false, for not being NULL, as `p` and `p != NULL` do.
pub(crate) fn null_tested<'a>(
    scopes: &Scopes<'a>,
    condition: SyntaxNode<'_>,
    null: bool,
) -> Option<Decl<'a>> {
    let condition = crate::syntax::unparen(condition);
    if condition.kind() == PREFIX_EXPR && condition.child_token(BANG).is_some() {
        return null_tested(scopes, condition.first_child()?, !null);
    }
    if condition.kind() == BINARY_EXPR {
        let op = crate::syntax::operation(condition)?;
        let equal = match op.op() {
            k if k == EQ2 => true,
            k if k == NEQ => false,
            _ => return None,
        };
        let variable = if is_null(scopes, op.right) {
            op.left
        } else if is_null(scopes, op.left) {
            op.right
        } else {
            return None;
        };
        return (equal == null).then(|| scopes.decl_of(variable)).flatten();
    }
    if null {
        return None;
    }
    scopes.decl_of(condition)
}

/// Whether a condition tests the variable for NULL.
pub(crate) fn null_test(scopes: &Scopes<'_>, condition: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    null_tested(scopes, condition, true) == Some(decl)
}

/// Whether an expression is a null pointer constant: `NULL` from the headers, `0`, or
/// either cast to a pointer type.
fn is_null(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = crate::syntax::unparen(expr);
    if expr.kind() == tx0_c::kind::CAST_EXPR {
        return expr.children().last().is_some_and(|inner| is_null(scopes, inner));
    }
    (expr.kind() == tx0_c::kind::NAME_REF && expr.text() == b"NULL" && !scopes.mentions(b"NULL"))
        || crate::facts::constant(expr) == Some(0) && expr.kind() == tx0_c::kind::LITERAL
}

/// Metadata of a rule with integer parameters, given as name, default and description.
fn info_with(name: &str, tier: Tier, tags: &[&str], summary: &str, params: &[(&str, i64, &str)]) -> RuleInfo {
    info(name, tier, Level::Warning, tags, summary).with_params(
        params.iter().map(|&(name, default, description)| {
            (name, tx0_config::ParamValue::Integer(default), description)
        }),
    )
}

/// Whether a node certainly has at most `max` lines of code, judged by its newlines alone:
/// each line of code but the last ends in one.
// A plain loop: it is vectorized, and the workspace takes no crate for it.
#[allow(clippy::naive_bytecount)]
fn surely_within(text: &str, node: SyntaxNode<'_>, max: i64) -> bool {
    let range = node.text_range();
    let bytes = text.as_bytes().get(range.start as usize..range.end as usize).unwrap_or_default();
    let newlines = bytes.iter().filter(|&&b| b == b'\n').count();
    i64::try_from(newlines).unwrap_or(i64::MAX) < max
}

/// The number of lines that hold code in a node: lines on which a token starts.
fn code_lines(text: &str, node: SyntaxNode<'_>) -> usize {
    let bytes = text.as_bytes();
    let tokens = node.tree().tokens();
    let mut lines = 0;
    let mut previous: Option<usize> = None;
    for i in node.token_ids() {
        let start = tokens[i as usize].start as usize;
        if start >= bytes.len() || tokens.get(i as usize + 1).is_some_and(|next| next.start as usize == start)
        {
            // An empty token, such as the end of the file.
            continue;
        }
        if previous.is_none_or(|p| bytes[p..start].contains(&b'\n')) {
            lines += 1;
        }
        previous = Some(start);
    }
    lines
}

/// The name of the function a definition defines, and its node, for reports.
fn defined_name(def: SyntaxNode<'_>) -> Option<(String, SyntaxNode<'_>)> {
    let declarator = def.children().find(|c| crate::syntax::DECLARATORS.contains(&c.kind()))?;
    let name = crate::syntax::declarator_name_node(declarator)?;
    Some((String::from_utf8_lossy(name.text()).into_owned(), name))
}

/// Whether a path ends in the extension, in any case.
pub(crate) fn has_extension(path: &str, extension: &str) -> bool {
    std::path::Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case(extension))
}
