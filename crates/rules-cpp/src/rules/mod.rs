//! The rules of the C++ pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`].

use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{BANG, BINARY_EXPR, EQ2, NEQ, PREFIX_EXPR};
use tx0_rule::Rule;
use tx0_syntax::SyntaxNode;

use crate::scope::{Decl, Scopes, Target};
use crate::syntax::{has_directive, in_macro_use, recovered};

mod accumulate_truncates_to_integer;
mod alloca_call;
mod allocation_function_without_pair;
mod allocation_size_product;
mod anonymous_namespace_in_header;
mod array_drops_terminator;
mod assert_always_true;
mod assert_side_effect;
mod assignment_in_condition;
mod assignment_operator_return_type;
mod async_result_discarded;
mod atomic_read_modify_write_split;
mod auto_from_brace_list;
mod auto_ptr;
mod bitwise_precedence;
mod bool_increment;
mod boolean_expression_complexity;
mod boolean_literal_comparison;
mod c_library_header;
mod c_memory_management;
mod c_random_generator;
mod c_style_cast;
mod catch_by_value;
mod catch_only_rethrows;
mod chained_comparison;
mod char_compared_with_eof;
mod check_after_dereference;
mod check_then_open;
mod chroot_without_chdir;
mod class_member_count;
mod collapsible_if;
mod comma_in_condition;
mod commented_out_code;
mod comparator_not_strict;
mod comparison_result_as_one;
mod condition_wait_without_predicate;
mod const_cast;
mod const_value_parameter_in_declaration;
mod const_value_return;
mod constant_assignment_condition;
mod constant_if_condition;
mod constant_index_out_of_bounds;
mod constant_overflow;
mod constant_size_exceeds_array;
mod container_changed_in_range_for;
mod continue_in_do_while_false;
mod copy_assignment_not_self_safe;
mod copy_constructor_skips_base;
mod copy_onto_itself;
mod count_for_membership;
mod ctype_plain_char;
mod cyclomatic_complexity;
mod declaration_in_namespace_std;
mod default_not_last;
mod delete_form_mismatch;
mod delete_of_smart_pointer_get;
mod delete_void_pointer;
mod destructor_without_copy_operations;
mod detached_thread_captures_by_reference;
mod discarded_allocation;
mod division_by_zero;
mod double_checked_lock_not_atomic;
mod double_close;
mod double_free;
mod duplicate_case;
mod duplicate_condition;
mod duplicate_include;
mod dynamic_exception_specification;
mod element_reference_after_growth;
mod else_after_jump;
mod emplace_of_temporary;
mod empty_block;
mod empty_catch;
mod empty_default_constructor;
mod empty_destructor;
mod empty_if_body;
mod empty_loop_body;
mod empty_result_discarded;
mod empty_string_initializer;
mod erase_invalidates_loop_iterator;
mod erase_one_after_remove;
mod erased_before_free;
mod errno_not_cleared;
mod exception_not_thrown;
mod exit_skips_destructors;
mod expression_without_effect;
mod fallthrough;
mod feof_loop;
mod file_length;
mod find_with_one_character_string;
mod floating_equality;
mod floating_loop_counter;
mod format_arguments;
mod format_from_variable;
mod free_non_heap;
mod free_pointer_offset;
mod function_length;
mod function_like_macro;
mod function_name_in_lambda;
mod generic_exception_thrown;
mod gets;
mod getwd;
mod goto_into_block;
mod goto_statement;
mod hardcoded_password;
mod heavy_parameter_copied;
mod hex_escape_swallows_digits;
mod identical_branches;
mod identical_operands;
mod ignored_privilege_change;
mod implicit_conversion_operator;
mod implicit_converting_constructor;
mod impossible_condition;
mod impossible_mask_comparison;
mod index_after_reserve;
mod inline_member_definition;
mod insecure_temporary_file;
mod integer_division_to_floating;
mod internal_library_header;
mod iterators_of_different_containers;
mod lambda_default_capture;
mod lambda_length;
mod lambda_returned_with_reference_captures;
mod leak_on_early_return;
mod linear_search_in_associative_container;
mod local_address_in_global;
mod local_mutex;
mod logical_operator_with_constant;
mod loop_condition_never_changes;
mod loop_counter_assigned;
mod loop_past_array_end;
mod loop_variable_too_small;
mod lowercase_long_suffix;
mod macro_body_unparenthesized;
mod macro_for_constant;
mod macro_parameter_unparenthesized;
mod malloc_strlen;
mod manual_mutex_locking;
mod maybe_uninitialized_read;
mod member_delete_form_mismatch;
mod member_initializer_order;
mod memset_on_class_object;
mod memset_swapped;
mod memset_value_truncated;
mod misleading_indentation;
mod missing_include_guard;
mod missing_return_value;
mod mixed_declarators;
mod move_of_const;
mod move_of_forwarding_reference;
mod move_operation_without_noexcept;
mod move_result_discarded;
mod multiple_inheritance;
mod mutable_global_variable;
mod mutex_locked_twice;
mod negative_left_shift;
mod nested_conditional;
mod nested_sizeof;
mod nesting_depth;
mod non_reentrant_function;
mod not_precedence;
mod null_check_after_new;
mod null_check_before_delete;
mod null_dereference;
mod null_macro;
mod null_on_some_path;
mod open_create_without_mode;
mod overflow_check_relies_on_wrap;
mod overloaded_logical_operator;
mod override_not_marked;
mod owning_raw_pointer;
mod parameter_count;
mod pointer_into_temporary_string;
mod pointer_to_local_string_returned;
mod polymorphic_parameter_by_value;
mod posix_error_compared_negative;
mod postfix_increment_of_iterator;
mod predictable_random_secret;
mod printf_style_output;
mod printf_writes_count;
mod protected_data_member;
mod putenv_local_buffer;
mod random_seeded_with_time;
mod range_for_copies_element;
mod realloc_same_pointer;
mod redundant_boolean_conditional;
mod redundant_c_str_copy;
mod reference_to_local_returned;
mod reference_to_temporary_from_min_max;
mod register_storage;
mod reinterpret_cast;
mod release_mismatch;
mod remainder_by_one;
mod remove_without_erase;
mod removed_library_function;
mod reserved_identifier;
mod rethrow_copy;
mod return_count;
mod return_freed_pointer;
mod return_local_address;
mod return_std_move;
mod reversed_compound_assignment;
mod scanf_unbounded_string;
mod self_assignment;
mod self_initialization;
mod self_move;
mod setjmp_longjmp;
mod shadowed_variable;
mod shared_ptr_from_this;
mod shell_command_from_variable;
mod shift_into_sign_bit;
mod shift_range;
mod signed_one_bit_field;
mod size_compared_with_zero;
mod sizeof_array_parameter;
mod sizeof_container;
mod sizeof_division_mismatch;
mod sizeof_pointer_allocation;
mod sizeof_pointer_length;
mod smart_pointer_array_mismatch;
mod smart_pointer_from_get;
mod smart_pointer_from_new;
mod smart_pointer_get_tested;
mod smart_pointer_of_c_allocation;
mod smart_pointer_to_local;
mod source_file_included;
mod sprintf_reads_destination;
mod sscanf_unbounded_string;
mod static_in_anonymous_namespace;
mod std_bind;
mod stray_semicolon;
mod stream_endl;
mod stream_not_closed;
mod string_append_by_concatenation;
mod string_compared_with_null;
mod string_comparison;
mod string_constructor_arguments_swapped;
mod string_find_as_condition;
mod string_from_null;
mod string_list_missing_comma;
mod string_literal_plus_integer;
mod string_literal_pointer;
mod string_literal_write;
mod string_position_in_int;
mod strlen_in_loop_condition;
mod strlen_of_c_str;
mod strncat_size;
mod strncmp_short_length;
mod strncpy_source_length;
mod switch_misses_enumerator;
mod switch_without_default;
mod this_compared_with_null;
mod thread_never_joined;
mod throw_in_destructor;
mod throw_in_noexcept;
mod throw_literal;
mod throw_new;
mod tls_verification_disabled;
mod todo_comment;
mod typedef_declaration;
mod unbounded_sprintf;
mod unbounded_string_copy;
mod unchecked_allocation_use;
mod unchecked_number_parse;
mod uninitialized_read;
mod unique_ptr_release_discarded;
mod unnamed_lock;
mod unreachable_code;
mod unreachable_handler;
mod unscoped_enum;
mod unsequenced_modification;
mod unsigned_zero_comparison;
mod unused_label;
mod unused_lambda_capture;
mod unused_local_variable;
mod unused_parameter;
mod unused_static_function;
mod use_after_close;
mod use_after_free;
mod use_after_move;
mod using_namespace_in_header;
mod variable_length_array;
mod view_of_temporary_string;
mod virtual_call_in_constructor;
mod virtual_default_argument;
mod virtual_functions_without_virtual_destructor;
mod virtual_with_override;
mod void_main;
mod void_parameter_list;
mod weak_cryptography;
mod world_writable_mode;

/// Every rule of the pack.
#[must_use]
#[allow(clippy::too_many_lines, reason = "a list of the rules, which reads best in one piece")]
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(throw_new::ThrowNew::new()),
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(duplicate_condition::DuplicateCondition::new()),
        Box::new(duplicate_case::DuplicateCase::new()),
        Box::new(identical_branches::IdenticalBranches::new()),
        Box::new(sizeof_array_parameter::SizeofArrayParameter::new()),
        Box::new(crate::unit::OnExpanded(sizeof_pointer_length::SizeofPointerLength::new())),
        Box::new(crate::unit::OnExpanded(memset_swapped::MemsetSwapped::new())),
        Box::new(crate::unit::OnExpanded(format_arguments::FormatArguments::new())),
        Box::new(crate::unit::OnExpanded(shift_range::ShiftRange::new())),
        Box::new(unsigned_zero_comparison::UnsignedZeroComparison::new()),
        Box::new(return_local_address::ReturnLocalAddress::new()),
        Box::new(gets::Gets::new()),
        Box::new(crate::unit::OnExpanded(free_non_heap::FreeNonHeap::new())),
        Box::new(double_free::DoubleFree::new()),
        Box::new(double_close::DoubleClose::new()),
        Box::new(use_after_close::UseAfterClose::new()),
        Box::new(return_freed_pointer::ReturnFreedPointer::new()),
        Box::new(null_on_some_path::NullOnSomePath::new()),
        Box::new(crate::unit::OnExpanded(string_comparison::StringComparison::new())),
        Box::new(empty_if_body::EmptyIfBody::new()),
        Box::new(constant_assignment_condition::ConstantAssignmentCondition::new()),
        Box::new(bitwise_precedence::BitwisePrecedence::new()),
        Box::new(crate::unit::OnExpanded(strncat_size::StrncatSize::new())),
        Box::new(fallthrough::Fallthrough::new()),
        Box::new(crate::unit::OnExpanded(malloc_strlen::MallocStrlen::new())),
        Box::new(not_precedence::NotPrecedence::new()),
        Box::new(assignment_in_condition::AssignmentInCondition::new()),
        Box::new(crate::unit::OnExpanded(strncpy_source_length::StrncpySourceLength::new())),
        Box::new(lowercase_long_suffix::LowercaseLongSuffix::new()),
        Box::new(use_after_free::UseAfterFree::new()),
        Box::new(crate::unit::OnExpanded(free_pointer_offset::FreePointerOffset::new())),
        Box::new(crate::unit::OnExpanded(realloc_same_pointer::ReallocSamePointer::new())),
        Box::new(crate::unit::OnExpanded(discarded_allocation::DiscardedAllocation::new())),
        Box::new(crate::unit::OnExpanded(sizeof_pointer_allocation::SizeofPointerAllocation::new())),
        Box::new(nested_sizeof::NestedSizeof::new()),
        Box::new(crate::unit::OnExpanded(allocation_size_product::AllocationSizeProduct::new())),
        Box::new(copy_onto_itself::CopyOntoItself::new()),
        Box::new(crate::unit::OnExpanded(sprintf_reads_destination::SprintfReadsDestination::new())),
        Box::new(crate::unit::OnExpanded(constant_size_exceeds_array::ConstantSizeExceedsArray::new())),
        Box::new(crate::unit::OnExpanded(constant_index_out_of_bounds::ConstantIndexOutOfBounds::new())),
        Box::new(loop_past_array_end::LoopPastArrayEnd::new()),
        Box::new(crate::unit::OnExpanded(string_literal_write::StringLiteralWrite::new())),
        Box::new(crate::unit::OnExpanded(array_drops_terminator::ArrayDropsTerminator::new())),
        Box::new(crate::unit::OnExpanded(scanf_unbounded_string::ScanfUnboundedString::new())),
        Box::new(crate::unit::OnExpanded(unbounded_string_copy::UnboundedStringCopy::new())),
        Box::new(crate::unit::OnExpanded(unbounded_sprintf::UnboundedSprintf::new())),
        Box::new(alloca_call::AllocaCall::new()),
        Box::new(crate::unit::OnExpanded(check_after_dereference::CheckAfterDereference::new())),
        Box::new(null_dereference::NullDereference::new()),
        Box::new(crate::unit::OnExpanded(unchecked_allocation_use::UncheckedAllocationUse::new())),
        Box::new(leak_on_early_return::LeakOnEarlyReturn::new()),
        Box::new(crate::unit::OnExpanded(release_mismatch::ReleaseMismatch::new())),
        Box::new(erased_before_free::ErasedBeforeFree::new()),
        Box::new(crate::unit::OnExpanded(sscanf_unbounded_string::SscanfUnboundedString::new())),
        Box::new(crate::unit::OnExpanded(division_by_zero::DivisionByZero::new())),
        Box::new(constant_overflow::ConstantOverflow::new()),
        Box::new(crate::unit::OnExpanded(shift_into_sign_bit::ShiftIntoSignBit::new())),
        Box::new(crate::unit::OnExpanded(negative_left_shift::NegativeLeftShift::new())),
        Box::new(integer_division_to_floating::IntegerDivisionToFloating::new()),
        Box::new(floating_equality::FloatingEquality::new()),
        Box::new(floating_loop_counter::FloatingLoopCounter::new()),
        Box::new(crate::unit::OnExpanded(remainder_by_one::RemainderByOne::new())),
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
        Box::new(boolean_literal_comparison::BooleanLiteralComparison::new()),
        Box::new(redundant_boolean_conditional::RedundantBooleanConditional::new()),
        Box::new(loop_counter_assigned::LoopCounterAssigned::new()),
        Box::new(misleading_indentation::MisleadingIndentation::new()),
        Box::new(signed_one_bit_field::SignedOneBitField::new()),
        Box::new(comparison_result_as_one::ComparisonResultAsOne::new()),
        Box::new(crate::unit::OnExpanded(char_compared_with_eof::CharComparedWithEof::new())),
        Box::new(feof_loop::FeofLoop::new()),
        Box::new(crate::unit::OnExpanded(ctype_plain_char::CtypePlainChar::new())),
        Box::new(assert_side_effect::AssertSideEffect::new()),
        Box::new(errno_not_cleared::ErrnoNotCleared::new()),
        Box::new(ignored_privilege_change::IgnoredPrivilegeChange::new()),
        Box::new(crate::unit::OnExpanded(chroot_without_chdir::ChrootWithoutChdir::new())),
        Box::new(shell_command_from_variable::ShellCommandFromVariable::new()),
        Box::new(crate::unit::OnExpanded(insecure_temporary_file::InsecureTemporaryFile::new())),
        Box::new(predictable_random_secret::PredictableRandomSecret::new()),
        Box::new(weak_cryptography::WeakCryptography::new()),
        Box::new(tls_verification_disabled::TlsVerificationDisabled::new()),
        Box::new(hardcoded_password::HardcodedPassword::new()),
        Box::new(crate::unit::OnExpanded(world_writable_mode::WorldWritableMode::new())),
        Box::new(check_then_open::CheckThenOpen::new()),
        Box::new(getwd::Getwd::new()),
        Box::new(non_reentrant_function::NonReentrantFunction::new()),
        Box::new(unchecked_number_parse::UncheckedNumberParse::new()),
        Box::new(format_from_variable::FormatFromVariable::new()),
        Box::new(crate::unit::OnExpanded(printf_writes_count::PrintfWritesCount::new())),
        Box::new(crate::unit::OnExpanded(strncmp_short_length::StrncmpShortLength::new())),
        Box::new(crate::unit::OnExpanded(open_create_without_mode::OpenCreateWithoutMode::new())),
        Box::new(crate::unit::OnExpanded(memset_value_truncated::MemsetValueTruncated::new())),
        Box::new(crate::unit::OnExpanded(putenv_local_buffer::PutenvLocalBuffer::new())),
        Box::new(strlen_in_loop_condition::StrlenInLoopCondition::new()),
        Box::new(function_length::FunctionLength::new()),
        Box::new(parameter_count::ParameterCount::new()),
        Box::new(nesting_depth::NestingDepth::new()),
        Box::new(cyclomatic_complexity::CyclomaticComplexity::new()),
        Box::new(boolean_expression_complexity::BooleanExpressionComplexity::new()),
        Box::new(file_length::FileLength::new()),
        Box::new(return_count::ReturnCount::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(commented_out_code::CommentedOutCode::new()),
        Box::new(unused_static_function::UnusedStaticFunction::new()),
        Box::new(unused_local_variable::UnusedLocalVariable::new()),
        Box::new(shadowed_variable::ShadowedVariable::new()),
        Box::new(register_storage::RegisterStorage::new()),
        Box::new(stray_semicolon::StraySemicolon::new()),
        Box::new(macro_body_unparenthesized::MacroBodyUnparenthesized::new()),
        Box::new(macro_parameter_unparenthesized::MacroParameterUnparenthesized::new()),
        Box::new(missing_include_guard::MissingIncludeGuard::new()),
        Box::new(string_literal_pointer::StringLiteralPointer::new()),
        Box::new(mixed_declarators::MixedDeclarators::new()),
        Box::new(setjmp_longjmp::SetjmpLongjmp::new()),
        Box::new(unnamed_lock::UnnamedLock::new()),
        Box::new(empty_result_discarded::EmptyResultDiscarded::new()),
        Box::new(remove_without_erase::RemoveWithoutErase::new()),
        Box::new(erase_one_after_remove::EraseOneAfterRemove::new()),
        Box::new(async_result_discarded::AsyncResultDiscarded::new()),
        Box::new(move_result_discarded::MoveResultDiscarded::new()),
        Box::new(catch_by_value::CatchByValue::new()),
        Box::new(rethrow_copy::RethrowCopy::new()),
        Box::new(throw_literal::ThrowLiteral::new()),
        Box::new(dynamic_exception_specification::DynamicExceptionSpecification::new()),
        Box::new(throw_in_destructor::ThrowInDestructor::new()),
        Box::new(throw_in_noexcept::ThrowInNoexcept::new()),
        Box::new(auto_ptr::AutoPtr::new()),
        Box::new(removed_library_function::RemovedLibraryFunction::new()),
        Box::new(using_namespace_in_header::UsingNamespaceInHeader::new()),
        Box::new(crate::unit::OnExpanded(delete_form_mismatch::DeleteFormMismatch::new())),
        Box::new(smart_pointer_array_mismatch::SmartPointerArrayMismatch::new()),
        Box::new(this_compared_with_null::ThisComparedWithNull::new()),
        Box::new(self_move::SelfMove::new()),
        Box::new(return_std_move::ReturnStdMove::new()),
        Box::new(move_of_const::MoveOfConst::new()),
        Box::new(
            virtual_functions_without_virtual_destructor::VirtualFunctionsWithoutVirtualDestructor::new(),
        ),
        Box::new(virtual_call_in_constructor::VirtualCallInConstructor::new()),
        Box::new(destructor_without_copy_operations::DestructorWithoutCopyOperations::new()),
        Box::new(assignment_operator_return_type::AssignmentOperatorReturnType::new()),
        Box::new(implicit_converting_constructor::ImplicitConvertingConstructor::new()),
        Box::new(implicit_conversion_operator::ImplicitConversionOperator::new()),
        Box::new(virtual_with_override::VirtualWithOverride::new()),
        Box::new(virtual_default_argument::VirtualDefaultArgument::new()),
        Box::new(protected_data_member::ProtectedDataMember::new()),
        Box::new(empty_destructor::EmptyDestructor::new()),
        Box::new(member_initializer_order::MemberInitializerOrder::new()),
        Box::new(const_value_return::ConstValueReturn::new()),
        Box::new(overloaded_logical_operator::OverloadedLogicalOperator::new()),
        Box::new(inline_member_definition::InlineMemberDefinition::new()),
        Box::new(void_parameter_list::VoidParameterList::new()),
        Box::new(unscoped_enum::UnscopedEnum::new()),
        Box::new(anonymous_namespace_in_header::AnonymousNamespaceInHeader::new()),
        Box::new(static_in_anonymous_namespace::StaticInAnonymousNamespace::new()),
        Box::new(goto_statement::GotoStatement::new()),
        Box::new(empty_catch::EmptyCatch::new()),
        Box::new(catch_only_rethrows::CatchOnlyRethrows::new()),
        Box::new(lambda_default_capture::LambdaDefaultCapture::new()),
        Box::new(unused_lambda_capture::UnusedLambdaCapture::new()),
        Box::new(null_check_before_delete::NullCheckBeforeDelete::new()),
        Box::new(reinterpret_cast::ReinterpretCast::new()),
        Box::new(const_cast::ConstCast::new()),
        Box::new(c_style_cast::CStyleCast::new()),
        Box::new(null_macro::NullMacro::new()),
        Box::new(typedef_declaration::TypedefDeclaration::new()),
        Box::new(c_library_header::CLibraryHeader::new()),
        Box::new(internal_library_header::InternalLibraryHeader::new()),
        Box::new(source_file_included::SourceFileIncluded::new()),
        Box::new(declaration_in_namespace_std::DeclarationInNamespaceStd::new()),
        Box::new(reserved_identifier::ReservedIdentifier::new()),
        Box::new(pointer_into_temporary_string::PointerIntoTemporaryString::new()),
        Box::new(view_of_temporary_string::ViewOfTemporaryString::new()),
        Box::new(reference_to_local_returned::ReferenceToLocalReturned::new()),
        Box::new(pointer_to_local_string_returned::PointerToLocalStringReturned::new()),
        Box::new(container_changed_in_range_for::ContainerChangedInRangeFor::new()),
        Box::new(iterators_of_different_containers::IteratorsOfDifferentContainers::new()),
        Box::new(accumulate_truncates_to_integer::AccumulateTruncatesToInteger::new()),
        Box::new(string_find_as_condition::StringFindAsCondition::new()),
        Box::new(string_literal_plus_integer::StringLiteralPlusInteger::new()),
        Box::new(crate::unit::OnExpanded(string_from_null::StringFromNull::new())),
        Box::new(sizeof_container::SizeofContainer::new()),
        Box::new(unique_ptr_release_discarded::UniquePtrReleaseDiscarded::new()),
        Box::new(delete_of_smart_pointer_get::DeleteOfSmartPointerGet::new()),
        Box::new(smart_pointer_to_local::SmartPointerToLocal::new()),
        Box::new(shared_ptr_from_this::SharedPtrFromThis::new()),
        Box::new(smart_pointer_from_new::SmartPointerFromNew::new()),
        Box::new(owning_raw_pointer::OwningRawPointer::new()),
        Box::new(c_memory_management::CMemoryManagement::new()),
        Box::new(thread_never_joined::ThreadNeverJoined::new()),
        Box::new(condition_wait_without_predicate::ConditionWaitWithoutPredicate::new()),
        Box::new(atomic_read_modify_write_split::AtomicReadModifyWriteSplit::new()),
        Box::new(lambda_returned_with_reference_captures::LambdaReturnedWithReferenceCaptures::new()),
        Box::new(size_compared_with_zero::SizeComparedWithZero::new()),
        Box::new(empty_string_initializer::EmptyStringInitializer::new()),
        Box::new(stream_endl::StreamEndl::new()),
        Box::new(find_with_one_character_string::FindWithOneCharacterString::new()),
        Box::new(string_append_by_concatenation::StringAppendByConcatenation::new()),
        Box::new(postfix_increment_of_iterator::PostfixIncrementOfIterator::new()),
        Box::new(emplace_of_temporary::EmplaceOfTemporary::new()),
        Box::new(heavy_parameter_copied::HeavyParameterCopied::new()),
        Box::new(range_for_copies_element::RangeForCopiesElement::new()),
        Box::new(mutable_global_variable::MutableGlobalVariable::new()),
        Box::new(macro_for_constant::MacroForConstant::new()),
        Box::new(function_like_macro::FunctionLikeMacro::new()),
        Box::new(multiple_inheritance::MultipleInheritance::new()),
        Box::new(exit_skips_destructors::ExitSkipsDestructors::new()),
        Box::new(printf_style_output::PrintfStyleOutput::new()),
        Box::new(c_random_generator::CRandomGenerator::new()),
        Box::new(random_seeded_with_time::RandomSeededWithTime::new()),
        Box::new(variable_length_array::VariableLengthArray::new()),
        Box::new(manual_mutex_locking::ManualMutexLocking::new()),
        Box::new(local_mutex::LocalMutex::new()),
        Box::new(detached_thread_captures_by_reference::DetachedThreadCapturesByReference::new()),
        Box::new(unused_parameter::UnusedParameter::new()),
        Box::new(const_value_parameter_in_declaration::ConstValueParameterInDeclaration::new()),
        Box::new(std_bind::StdBind::new()),
        Box::new(auto_from_brace_list::AutoFromBraceList::new()),
        Box::new(count_for_membership::CountForMembership::new()),
        Box::new(redundant_c_str_copy::RedundantCStrCopy::new()),
        Box::new(lambda_length::LambdaLength::new()),
        Box::new(class_member_count::ClassMemberCount::new()),
        Box::new(use_after_move::UseAfterMove::new()),
        Box::new(memset_on_class_object::MemsetOnClassObject::new()),
        Box::new(move_operation_without_noexcept::MoveOperationWithoutNoexcept::new()),
        Box::new(polymorphic_parameter_by_value::PolymorphicParameterByValue::new()),
        Box::new(erase_invalidates_loop_iterator::EraseInvalidatesLoopIterator::new()),
        Box::new(string_position_in_int::StringPositionInInt::new()),
        Box::new(bool_increment::BoolIncrement::new()),
        Box::new(null_check_after_new::NullCheckAfterNew::new()),
        Box::new(crate::unit::OnExpanded(delete_void_pointer::DeleteVoidPointer::new())),
        Box::new(move_of_forwarding_reference::MoveOfForwardingReference::new()),
        Box::new(empty_default_constructor::EmptyDefaultConstructor::new()),
        Box::new(unreachable_handler::UnreachableHandler::new()),
        Box::new(member_delete_form_mismatch::MemberDeleteFormMismatch::new()),
        Box::new(switch_misses_enumerator::SwitchMissesEnumerator::new()),
        Box::new(override_not_marked::OverrideNotMarked::new()),
        Box::new(allocation_function_without_pair::AllocationFunctionWithoutPair::new()),
        Box::new(string_compared_with_null::StringComparedWithNull::new()),
        Box::new(assert_always_true::AssertAlwaysTrue::new()),
        Box::new(strlen_of_c_str::StrlenOfCStr::new()),
        Box::new(smart_pointer_get_tested::SmartPointerGetTested::new()),
        Box::new(generic_exception_thrown::GenericExceptionThrown::new()),
        Box::new(exception_not_thrown::ExceptionNotThrown::new()),
        Box::new(posix_error_compared_negative::PosixErrorComparedNegative::new()),
        Box::new(string_constructor_arguments_swapped::StringConstructorArgumentsSwapped::new()),
        Box::new(chained_comparison::ChainedComparison::new()),
        Box::new(function_name_in_lambda::FunctionNameInLambda::new()),
        Box::new(smart_pointer_from_get::SmartPointerFromGet::new()),
        Box::new(loop_variable_too_small::LoopVariableTooSmall::new()),
        Box::new(continue_in_do_while_false::ContinueInDoWhileFalse::new()),
        Box::new(loop_condition_never_changes::LoopConditionNeverChanges::new()),
        Box::new(linear_search_in_associative_container::LinearSearchInAssociativeContainer::new()),
        Box::new(copy_constructor_skips_base::CopyConstructorSkipsBase::new()),
        Box::new(self_initialization::SelfInitialization::new()),
        Box::new(missing_return_value::MissingReturnValue::new()),
        Box::new(stream_not_closed::StreamNotClosed::new()),
        Box::new(maybe_uninitialized_read::MaybeUninitializedRead::new()),
        Box::new(hex_escape_swallows_digits::HexEscapeSwallowsDigits::new()),
        Box::new(impossible_mask_comparison::ImpossibleMaskComparison::new()),
        Box::new(logical_operator_with_constant::LogicalOperatorWithConstant::new()),
        Box::new(string_list_missing_comma::StringListMissingComma::new()),
        Box::new(sizeof_division_mismatch::SizeofDivisionMismatch::new()),
        Box::new(overflow_check_relies_on_wrap::OverflowCheckReliesOnWrap::new()),
        Box::new(smart_pointer_of_c_allocation::SmartPointerOfCAllocation::new()),
        Box::new(comparator_not_strict::ComparatorNotStrict::new()),
        Box::new(reference_to_temporary_from_min_max::ReferenceToTemporaryFromMinMax::new()),
        Box::new(element_reference_after_growth::ElementReferenceAfterGrowth::new()),
        Box::new(copy_assignment_not_self_safe::CopyAssignmentNotSelfSafe::new()),
        Box::new(double_checked_lock_not_atomic::DoubleCheckedLockNotAtomic::new()),
        Box::new(index_after_reserve::IndexAfterReserve::new()),
        Box::new(mutex_locked_twice::MutexLockedTwice::new()),
    ]
}

/// Metadata of a rule in the `tx0/c` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/cpp:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
        depth: tx0_config::Depth::Fast,
    }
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
        .filter(|n| n.kind() == tx0_cpp::kind::NAME_REF)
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
    if expr.kind() == tx0_cpp::kind::CAST_EXPR {
        return expr.children().last().is_some_and(|inner| is_null(scopes, inner));
    }
    (expr.kind() == tx0_cpp::kind::NAME_REF && expr.text() == b"NULL" && !scopes.mentions(b"NULL"))
        || crate::facts::constant(expr) == Some(0) && expr.kind() == tx0_cpp::kind::LITERAL
        || (expr.kind() == tx0_cpp::kind::LITERAL
            && expr.first_token().is_some_and(|t| t.kind() == tx0_cpp::kind::NULLPTR_KW))
}

/// Metadata of a rule with integer parameters, given as name, default and description.
fn info_with(name: &str, tier: Tier, tags: &[&str], summary: &str, params: &[(&str, i64, &str)]) -> RuleInfo {
    let mut info = info(name, tier, Level::Warning, tags, summary);
    info.params = params
        .iter()
        .map(|(name, default, description)| tx0_config::Param {
            name: (*name).to_owned(),
            default: tx0_config::ParamValue::Integer(*default),
            description: (*description).to_owned(),
        })
        .collect();
    info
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
fn has_extension(path: &str, extension: &str) -> bool {
    std::path::Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case(extension))
}
