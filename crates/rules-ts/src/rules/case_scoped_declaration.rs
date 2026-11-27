use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CASE_CLAUSE, CLASS_DECL, CONST_KW, DEFAULT_CLAUSE, FUNCTION_DECL, LET_KW, VAR_DECL};

use super::info;
use crate::syntax::{recovered, statements};

/// `case "a": const value = 1; ... case "b": value;`: all the clauses of a `switch` share
/// one block, so a `let`, `const`, class or function declared directly in one clause is
/// visible in the others, where it is not initialized when their code runs, and reading it
/// throws. The same name declared in two clauses is a syntax error.
///
/// Braces around the clause's statements give the declaration a block of its own.
pub(crate) struct CaseScopedDeclaration(RuleInfo);

impl CaseScopedDeclaration {
    pub(crate) fn new() -> Self {
        Self(info(
            "case-scoped-declaration",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `let`, `const`, function or class is declared directly in a `case` and is visible in every other one",
        ))
    }
}

impl Default for CaseScopedDeclaration {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CaseScopedDeclaration {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [CASE_CLAUSE, DEFAULT_CLAUSE] {
            for clause in cx.nodes_of(kind) {
                for stmt in statements(clause) {
                    let lexical = (stmt.kind() == VAR_DECL
                        && (stmt.child_token(LET_KW).is_some() || stmt.child_token(CONST_KW).is_some()))
                        || stmt.kind() == CLASS_DECL
                        || stmt.kind() == FUNCTION_DECL;
                    if !lexical || recovered(stmt) {
                        continue;
                    }
                    let Some(keyword) = stmt.first_token() else { continue };
                    cx.report_span(
                        crate::syntax::token_span(keyword),
                        crate::symbol(stmt),
                        "this declaration belongs to the whole `switch`; wrap the clause in braces",
                    )
                    .emit();
                }
            }
        }
    }
}
