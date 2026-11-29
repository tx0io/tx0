//! The rules of the SQL pack, one module per rule.
//!
//! A rule is added by writing its module, with its example in the tests, and listing it in
//! [`all`]. Every rule runs on every dialect; a rule that concerns one dialect checks the
//! dialect of the tree first.

use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Report, Rule};
use tx0_sql::kind::NAME_REF;
use tx0_syntax::{SyntaxNode, SyntaxToken};

mod ad_hoc_remote_query;
mod aggregate_in_where;
mod aggregate_without_group_by;
mod ambiguous_column;
mod ambiguous_date_literal;
mod ansi_nulls_off;
mod application_error_range;
mod arithmetic_with_null;
mod automation_procedure;
mod between_reversed_bounds;
mod blocking_index_creation;
mod boolean_expression_complexity;
mod boolean_literal_comparison;
mod bulk_collect_without_limit;
mod case_statement_without_else;
mod case_when_null;
mod case_without_else;
mod char_variable;
mod coalesce_null_argument;
mod coalesce_single_argument;
mod column_count;
mod column_drop_or_rename;
mod comma_join;
mod commented_out_code;
mod commit_in_loop;
mod commit_in_trigger;
mod console_output;
mod constant_assigned;
mod constant_condition;
mod conversion_without_format;
mod count_for_existence;
mod count_in_exists;
mod cross_database_reference;
mod cursor_loop;
mod cursor_not_closed;
mod cyclomatic_complexity;
mod declaration_order;
mod delete_without_where;
mod deprecated_large_type;
mod distinct_in_subquery;
mod distinct_with_group_by;
mod division_by_zero;
mod double_negation;
mod drop_without_if_exists;
mod duplicate_column_definition;
mod duplicate_cte_name;
mod duplicate_exception_handler;
mod duplicate_if_condition;
mod duplicate_insert_column;
mod duplicate_select_alias;
mod duplicate_set_column;
mod duplicate_table_alias;
mod duplicate_when_branch;
mod dynamic_sql_injection;
mod empty_catch_block;
mod empty_string_comparison;
mod empty_then_branch;
mod end_name_mismatch;
mod enum_column;
mod error_variable_check;
mod exception_swallowed;
mod exec_string_variable;
mod executesql_non_unicode;
mod explicit_table_lock;
mod file_length;
mod float_for_money;
mod foreign_keys_disabled;
mod format_argument_count;
mod format_unquoted_value;
mod function_on_column;
mod function_without_return;
mod global_cursor;
mod global_temp_table;
mod goto_statement;
mod grant_all_privileges;
mod grant_to_public;
mod grant_with_grant_option;
mod group_by_nonaggregated;
mod hardcoded_password;
mod having_without_aggregate;
mod identical_case_results;
mod identical_if_branches;
mod identical_operands;
mod identity_global;
mod implicit_alias;
mod implicit_conversion;
mod in_null_literal;
mod in_parameter_assigned;
mod in_subquery_outer_column;
mod inconsistent_not_equal;
mod insert_select_column_count;
mod insert_select_star;
mod insert_value_count;
mod insert_without_columns;
mod isnumeric_function;
mod join_condition_one_sided;
mod join_count;
mod join_without_condition;
mod keyword_case_mixed;
mod label_mismatch;
mod large_in_list;
mod leading_wildcard_like;
mod left_join_filtered_in_where;
mod legacy_outer_join;
mod legacy_raiserror;
mod like_matches_everything;
mod like_without_wildcard;
mod limit_without_order;
mod limit_without_order_in_change;
mod line_length;
mod loop_index_assigned;
mod loop_without_exit;
mod merge_without_terminator;
mod missing_end_name;
mod missing_nocount;
mod mixed_and_or;
mod multiple_statements_per_line;
mod mysql_display_width;
mod mysql_storage_engine;
mod mysql_utf8_charset;
mod negated_comparison;
mod nested_aggregate;
mod nested_case;
mod nesting_depth;
mod nolock_hint;
mod not_in_null_literal;
mod not_in_nullable_subquery;
mod not_null_column_without_default;
mod not_null_variable_without_value;
mod null_comparison;
mod null_test_on_not_null_column;
mod nullif_identical_arguments;
mod or_in_join_condition;
mod order_by_in_subquery;
mod others_handler_not_last;
mod parameter_count;
mod plaintext_password_column;
mod positional_reference;
mod postgres_type_choice;
mod query_hint;
mod random_order;
mod redundant_alias;
mod redundant_boolean_case;
mod reraise_outside_handler;
mod return_count;
mod return_value_in_procedure;
mod reverse_loop_bounds;
mod routine_length;
mod row_reference_in_statement_trigger;
mod rownum_before_order;
mod rownum_never_matches;
mod rule_object;
mod schema_unqualified_procedure_call;
mod security_definer_search_path;
mod select_into_count_mismatch;
mod select_star;
mod select_without_from_oracle;
mod self_assignment;
mod set_operation_column_count;
mod set_rowcount;
mod shell_command_procedure;
mod single_value_in_list;
mod sqlite_autoincrement;
mod statement_without_terminator;
mod string_addition;
mod string_literal_alias;
mod string_type_without_length;
mod subquery_column_count;
mod subquery_depth;
mod system_procedure_prefix;
mod table_without_primary_key;
mod todo_comment;
mod top_percent_order;
mod transaction_control_in_function;
mod transaction_not_committed;
mod trigger_returns_results;
mod trigger_single_row;
mod truncate_cascade;
mod trustworthy_database;
mod uncorrelated_exists;
mod undeclared_variable;
mod unguarded_rollback;
mod unicode_literal_without_prefix;
mod unknown_table_reference;
mod unqualified_column_in_join;
mod unreachable_code;
mod unread_variable;
mod unterminated_before_with;
mod unused_cte;
mod unused_cursor;
mod unused_exception;
mod unused_label;
mod unused_parameter;
mod unused_variable;
mod update_without_where;
mod values_row_length;
mod view_select_star;
mod waitfor_delay;
mod weak_hash;
mod when_others_then_null;
mod window_function_in_where;

/// Every rule of the pack.
#[must_use]
#[allow(clippy::too_many_lines, reason = "a list of the rules, which reads best in one piece")]
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(ad_hoc_remote_query::AdHocRemoteQuery::new()),
        Box::new(aggregate_in_where::AggregateInWhere::new()),
        Box::new(aggregate_without_group_by::AggregateWithoutGroupBy::new()),
        Box::new(ambiguous_column::AmbiguousColumn::new()),
        Box::new(ambiguous_date_literal::AmbiguousDateLiteral::new()),
        Box::new(ansi_nulls_off::AnsiNullsOff::new()),
        Box::new(application_error_range::ApplicationErrorRange::new()),
        Box::new(arithmetic_with_null::ArithmeticWithNull::new()),
        Box::new(automation_procedure::AutomationProcedure::new()),
        Box::new(between_reversed_bounds::BetweenReversedBounds::new()),
        Box::new(blocking_index_creation::BlockingIndexCreation::new()),
        Box::new(boolean_expression_complexity::BooleanExpressionComplexity::new()),
        Box::new(boolean_literal_comparison::BooleanLiteralComparison::new()),
        Box::new(bulk_collect_without_limit::BulkCollectWithoutLimit::new()),
        Box::new(case_statement_without_else::CaseStatementWithoutElse::new()),
        Box::new(case_when_null::CaseWhenNull::new()),
        Box::new(case_without_else::CaseWithoutElse::new()),
        Box::new(char_variable::CharVariable::new()),
        Box::new(coalesce_null_argument::CoalesceNullArgument::new()),
        Box::new(coalesce_single_argument::CoalesceSingleArgument::new()),
        Box::new(column_count::ColumnCount::new()),
        Box::new(column_drop_or_rename::ColumnDropOrRename::new()),
        Box::new(comma_join::CommaJoin::new()),
        Box::new(commented_out_code::CommentedOutCode::new()),
        Box::new(commit_in_loop::CommitInLoop::new()),
        Box::new(commit_in_trigger::CommitInTrigger::new()),
        Box::new(console_output::ConsoleOutput::new()),
        Box::new(constant_assigned::ConstantAssigned::new()),
        Box::new(constant_condition::ConstantCondition::new()),
        Box::new(conversion_without_format::ConversionWithoutFormat::new()),
        Box::new(count_for_existence::CountForExistence::new()),
        Box::new(count_in_exists::CountInExists::new()),
        Box::new(cross_database_reference::CrossDatabaseReference::new()),
        Box::new(cursor_loop::CursorLoop::new()),
        Box::new(cursor_not_closed::CursorNotClosed::new()),
        Box::new(cyclomatic_complexity::CyclomaticComplexity::new()),
        Box::new(declaration_order::DeclarationOrder::new()),
        Box::new(delete_without_where::DeleteWithoutWhere::new()),
        Box::new(deprecated_large_type::DeprecatedLargeType::new()),
        Box::new(distinct_in_subquery::DistinctInSubquery::new()),
        Box::new(distinct_with_group_by::DistinctWithGroupBy::new()),
        Box::new(division_by_zero::DivisionByZero::new()),
        Box::new(double_negation::DoubleNegation::new()),
        Box::new(drop_without_if_exists::DropWithoutIfExists::new()),
        Box::new(duplicate_column_definition::DuplicateColumnDefinition::new()),
        Box::new(duplicate_cte_name::DuplicateCteName::new()),
        Box::new(duplicate_exception_handler::DuplicateExceptionHandler::new()),
        Box::new(duplicate_if_condition::DuplicateIfCondition::new()),
        Box::new(duplicate_insert_column::DuplicateInsertColumn::new()),
        Box::new(duplicate_select_alias::DuplicateSelectAlias::new()),
        Box::new(duplicate_set_column::DuplicateSetColumn::new()),
        Box::new(duplicate_table_alias::DuplicateTableAlias::new()),
        Box::new(duplicate_when_branch::DuplicateWhenBranch::new()),
        Box::new(dynamic_sql_injection::DynamicSqlInjection::new()),
        Box::new(empty_catch_block::EmptyCatchBlock::new()),
        Box::new(empty_string_comparison::EmptyStringComparison::new()),
        Box::new(empty_then_branch::EmptyThenBranch::new()),
        Box::new(end_name_mismatch::EndNameMismatch::new()),
        Box::new(enum_column::EnumColumn::new()),
        Box::new(error_variable_check::ErrorVariableCheck::new()),
        Box::new(exception_swallowed::ExceptionSwallowed::new()),
        Box::new(exec_string_variable::ExecStringVariable::new()),
        Box::new(executesql_non_unicode::ExecutesqlNonUnicode::new()),
        Box::new(explicit_table_lock::ExplicitTableLock::new()),
        Box::new(file_length::FileLength::new()),
        Box::new(float_for_money::FloatForMoney::new()),
        Box::new(foreign_keys_disabled::ForeignKeysDisabled::new()),
        Box::new(format_argument_count::FormatArgumentCount::new()),
        Box::new(format_unquoted_value::FormatUnquotedValue::new()),
        Box::new(function_on_column::FunctionOnColumn::new()),
        Box::new(function_without_return::FunctionWithoutReturn::new()),
        Box::new(global_cursor::GlobalCursor::new()),
        Box::new(global_temp_table::GlobalTempTable::new()),
        Box::new(goto_statement::GotoStatement::new()),
        Box::new(grant_all_privileges::GrantAllPrivileges::new()),
        Box::new(grant_to_public::GrantToPublic::new()),
        Box::new(grant_with_grant_option::GrantWithGrantOption::new()),
        Box::new(group_by_nonaggregated::GroupByNonaggregated::new()),
        Box::new(hardcoded_password::HardcodedPassword::new()),
        Box::new(having_without_aggregate::HavingWithoutAggregate::new()),
        Box::new(identical_case_results::IdenticalCaseResults::new()),
        Box::new(identical_if_branches::IdenticalIfBranches::new()),
        Box::new(identical_operands::IdenticalOperands::new()),
        Box::new(identity_global::IdentityGlobal::new()),
        Box::new(implicit_alias::ImplicitAlias::new()),
        Box::new(implicit_conversion::ImplicitConversion::new()),
        Box::new(in_null_literal::InNullLiteral::new()),
        Box::new(in_parameter_assigned::InParameterAssigned::new()),
        Box::new(in_subquery_outer_column::InSubqueryOuterColumn::new()),
        Box::new(inconsistent_not_equal::InconsistentNotEqual::new()),
        Box::new(insert_select_column_count::InsertSelectColumnCount::new()),
        Box::new(insert_select_star::InsertSelectStar::new()),
        Box::new(insert_value_count::InsertValueCount::new()),
        Box::new(insert_without_columns::InsertWithoutColumns::new()),
        Box::new(isnumeric_function::IsnumericFunction::new()),
        Box::new(join_condition_one_sided::JoinConditionOneSided::new()),
        Box::new(join_count::JoinCount::new()),
        Box::new(join_without_condition::JoinWithoutCondition::new()),
        Box::new(keyword_case_mixed::KeywordCaseMixed::new()),
        Box::new(label_mismatch::LabelMismatch::new()),
        Box::new(large_in_list::LargeInList::new()),
        Box::new(leading_wildcard_like::LeadingWildcardLike::new()),
        Box::new(left_join_filtered_in_where::LeftJoinFilteredInWhere::new()),
        Box::new(legacy_outer_join::LegacyOuterJoin::new()),
        Box::new(legacy_raiserror::LegacyRaiserror::new()),
        Box::new(like_matches_everything::LikeMatchesEverything::new()),
        Box::new(like_without_wildcard::LikeWithoutWildcard::new()),
        Box::new(limit_without_order::LimitWithoutOrder::new()),
        Box::new(limit_without_order_in_change::LimitWithoutOrderInChange::new()),
        Box::new(line_length::LineLength::new()),
        Box::new(loop_index_assigned::LoopIndexAssigned::new()),
        Box::new(loop_without_exit::LoopWithoutExit::new()),
        Box::new(merge_without_terminator::MergeWithoutTerminator::new()),
        Box::new(missing_end_name::MissingEndName::new()),
        Box::new(missing_nocount::MissingNocount::new()),
        Box::new(mixed_and_or::MixedAndOr::new()),
        Box::new(multiple_statements_per_line::MultipleStatementsPerLine::new()),
        Box::new(mysql_display_width::MysqlDisplayWidth::new()),
        Box::new(mysql_storage_engine::MysqlStorageEngine::new()),
        Box::new(mysql_utf8_charset::MysqlUtf8Charset::new()),
        Box::new(negated_comparison::NegatedComparison::new()),
        Box::new(nested_aggregate::NestedAggregate::new()),
        Box::new(nested_case::NestedCase::new()),
        Box::new(nesting_depth::NestingDepth::new()),
        Box::new(nolock_hint::NolockHint::new()),
        Box::new(not_in_null_literal::NotInNullLiteral::new()),
        Box::new(not_in_nullable_subquery::NotInNullableSubquery::new()),
        Box::new(not_null_column_without_default::NotNullColumnWithoutDefault::new()),
        Box::new(not_null_variable_without_value::NotNullVariableWithoutValue::new()),
        Box::new(null_comparison::NullComparison::new()),
        Box::new(null_test_on_not_null_column::NullTestOnNotNullColumn::new()),
        Box::new(nullif_identical_arguments::NullifIdenticalArguments::new()),
        Box::new(or_in_join_condition::OrInJoinCondition::new()),
        Box::new(order_by_in_subquery::OrderByInSubquery::new()),
        Box::new(others_handler_not_last::OthersHandlerNotLast::new()),
        Box::new(parameter_count::ParameterCount::new()),
        Box::new(plaintext_password_column::PlaintextPasswordColumn::new()),
        Box::new(positional_reference::PositionalReference::new()),
        Box::new(postgres_type_choice::PostgresTypeChoice::new()),
        Box::new(query_hint::QueryHint::new()),
        Box::new(random_order::RandomOrder::new()),
        Box::new(redundant_alias::RedundantAlias::new()),
        Box::new(redundant_boolean_case::RedundantBooleanCase::new()),
        Box::new(reraise_outside_handler::ReraiseOutsideHandler::new()),
        Box::new(return_count::ReturnCount::new()),
        Box::new(return_value_in_procedure::ReturnValueInProcedure::new()),
        Box::new(reverse_loop_bounds::ReverseLoopBounds::new()),
        Box::new(routine_length::RoutineLength::new()),
        Box::new(row_reference_in_statement_trigger::RowReferenceInStatementTrigger::new()),
        Box::new(rownum_before_order::RownumBeforeOrder::new()),
        Box::new(rownum_never_matches::RownumNeverMatches::new()),
        Box::new(rule_object::RuleObject::new()),
        Box::new(schema_unqualified_procedure_call::SchemaUnqualifiedProcedureCall::new()),
        Box::new(security_definer_search_path::SecurityDefinerSearchPath::new()),
        Box::new(select_into_count_mismatch::SelectIntoCountMismatch::new()),
        Box::new(select_star::SelectStar::new()),
        Box::new(select_without_from_oracle::SelectWithoutFromOracle::new()),
        Box::new(self_assignment::SelfAssignment::new()),
        Box::new(set_operation_column_count::SetOperationColumnCount::new()),
        Box::new(set_rowcount::SetRowcount::new()),
        Box::new(shell_command_procedure::ShellCommandProcedure::new()),
        Box::new(single_value_in_list::SingleValueInList::new()),
        Box::new(sqlite_autoincrement::SqliteAutoincrement::new()),
        Box::new(statement_without_terminator::StatementWithoutTerminator::new()),
        Box::new(string_addition::StringAddition::new()),
        Box::new(string_literal_alias::StringLiteralAlias::new()),
        Box::new(string_type_without_length::StringTypeWithoutLength::new()),
        Box::new(subquery_column_count::SubqueryColumnCount::new()),
        Box::new(subquery_depth::SubqueryDepth::new()),
        Box::new(system_procedure_prefix::SystemProcedurePrefix::new()),
        Box::new(table_without_primary_key::TableWithoutPrimaryKey::new()),
        Box::new(todo_comment::TodoComment::new()),
        Box::new(top_percent_order::TopPercentOrder::new()),
        Box::new(transaction_control_in_function::TransactionControlInFunction::new()),
        Box::new(transaction_not_committed::TransactionNotCommitted::new()),
        Box::new(trigger_returns_results::TriggerReturnsResults::new()),
        Box::new(trigger_single_row::TriggerSingleRow::new()),
        Box::new(truncate_cascade::TruncateCascade::new()),
        Box::new(trustworthy_database::TrustworthyDatabase::new()),
        Box::new(uncorrelated_exists::UncorrelatedExists::new()),
        Box::new(undeclared_variable::UndeclaredVariable::new()),
        Box::new(unguarded_rollback::UnguardedRollback::new()),
        Box::new(unicode_literal_without_prefix::UnicodeLiteralWithoutPrefix::new()),
        Box::new(unknown_table_reference::UnknownTableReference::new()),
        Box::new(unqualified_column_in_join::UnqualifiedColumnInJoin::new()),
        Box::new(unreachable_code::UnreachableCode::new()),
        Box::new(unread_variable::UnreadVariable::new()),
        Box::new(unterminated_before_with::UnterminatedBeforeWith::new()),
        Box::new(unused_cte::UnusedCte::new()),
        Box::new(unused_cursor::UnusedCursor::new()),
        Box::new(unused_exception::UnusedException::new()),
        Box::new(unused_label::UnusedLabel::new()),
        Box::new(unused_parameter::UnusedParameter::new()),
        Box::new(unused_variable::UnusedVariable::new()),
        Box::new(update_without_where::UpdateWithoutWhere::new()),
        Box::new(values_row_length::ValuesRowLength::new()),
        Box::new(view_select_star::ViewSelectStar::new()),
        Box::new(waitfor_delay::WaitforDelay::new()),
        Box::new(weak_hash::WeakHash::new()),
        Box::new(when_others_then_null::WhenOthersThenNull::new()),
        Box::new(window_function_in_where::WindowFunctionInWhere::new()),
    ]
}

/// Metadata of a rule in the `tx0/sql` package, at version 1 and without parameters.
fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/sql:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
        depth: tx0_config::Depth::Fast,
    }
}

/// Metadata of a rule with integer parameters, given as name, default and description.
fn info_with(name: &str, tier: Tier, tags: &[&str], summary: &str, params: &[(&str, i64, &str)]) -> RuleInfo {
    let mut info = info(name, tier, Level::Warning, tags, summary);
    info.params = params
        .iter()
        .map(|(name, default, description)| Param {
            name: (*name).to_owned(),
            default: ParamValue::Integer(*default),
            description: (*description).to_owned(),
        })
        .collect();
    info
}

/// Whether an exception handler catches every error: `WHEN OTHERS`.
fn handles_others(handler: SyntaxNode<'_>) -> bool {
    handler.children().any(|n| n.kind() == NAME_REF && n.text().eq_ignore_ascii_case(b"others"))
}

/// Starts a finding at a node, spanning its tokens on the line where it starts. A finding
/// on a statement of many lines is then identified by its first line, which stays the same
/// when lines are added or changed inside the statement.
fn report<'c, 'a>(
    cx: &'c mut Context<'a>,
    node: SyntaxNode<'_>,
    message: impl Into<String>,
) -> Report<'c, 'a> {
    let range = node.text_range();
    let text = cx.text().as_bytes();
    let start = range.start as usize;
    let line_end = text
        .get(start..range.end as usize)
        .and_then(|t| t.iter().position(|&b| b == b'\n'))
        .map_or(range.end, |n| u32::try_from(start + n).unwrap_or(u32::MAX));
    let end = node
        .tokens()
        .take_while(|t| t.text_range().start < line_end)
        .last()
        .map_or(range.end, |t| t.text_range().end.min(line_end));
    cx.report_span(Span::new(range.start, end.max(range.start)), crate::symbol(node), message)
}

/// Starts a finding at one token.
fn report_token<'c, 'a>(
    cx: &'c mut Context<'a>,
    token: SyntaxToken<'_>,
    message: impl Into<String>,
) -> Report<'c, 'a> {
    let range = token.text_range();
    cx.report_span(Span::new(range.start, range.end), crate::symbol(token.parent()), message)
}
