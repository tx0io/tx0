use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{
    CREATE_FUNCTION_STMT, FUNCTION_KW, RETURN_STMT, RETURNS_CLAUSE, ROUTINE_BODY, SUBPROGRAM, TABLE_KW,
};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::flow::own_nodes;
use crate::syntax::{dialect, has_error, routine_name};

/// A function whose body has no `RETURN` cannot return its value: SQL Server rejects it,
/// and Oracle and MySQL fail at run time when the end of the body is reached. Functions
/// returning tables, and PostgreSQL functions, which can return through output
/// parameters, are left alone.
pub(crate) struct FunctionWithoutReturn(RuleInfo);

impl FunctionWithoutReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "function-without-return",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a function body has no `RETURN` statement",
        ))
    }
}

impl Default for FunctionWithoutReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionWithoutReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !matches!(dialect(cx.tree().root()), Dialect::TSql | Dialect::PlSql | Dialect::MySql) {
            return;
        }
        let candidates: Vec<SyntaxNode<'_>> =
            cx.nodes_of(CREATE_FUNCTION_STMT).chain(cx.nodes_of(SUBPROGRAM)).collect();
        for function in candidates {
            if function.kind() == SUBPROGRAM && function.child_token(FUNCTION_KW).is_none() {
                continue;
            }
            let Some(body) = function.child(ROUTINE_BODY) else { continue };
            let returns_table =
                function.child(RETURNS_CLAUSE).is_some_and(|r| r.child_token(TABLE_KW).is_some());
            let pipelined = cx.text_of(function).to_ascii_lowercase().contains("pipelined");
            let code = body
                .descendants()
                .any(|d| d.kind() == tx0_sql::kind::BLOCK || d.kind() == tx0_sql::kind::STMT_LIST);
            let string_body = body.first_token().is_some_and(|t| t.kind() == tx0_sql::kind::STRING);
            if returns_table || pipelined || has_error(function) || !code || string_body {
                continue;
            }
            if own_nodes(body)
                .iter()
                .any(|n| n.kind() == RETURN_STMT || n.kind() == tx0_sql::kind::RAISE_STMT)
            {
                continue;
            }
            let Some((name, at)) = routine_name(function) else { continue };
            super::report(cx, at, format!("the function `{name}` never returns a value")).emit();
        }
    }
}
