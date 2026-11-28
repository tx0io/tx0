use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{
    BREAK_STMT, CONTINUE_STMT, DO_STMT, EXPORT_ASSIGNMENT, EXPR_STMT, IMPORT_DECL, RETURN_STMT, SEMICOLON,
    THROW_STMT, VAR_DECL,
};

use super::info;

/// JavaScript inserts missing semicolons at line ends, but not where the next line could
/// continue the expression, as before `(`, `[` or a template. Code that writes every
/// semicolon does not depend on those rules. This is a convention, which is why the rule
/// is strict.
///
/// Reported are expression, variable, `return`, `throw`, `break`, `continue`, `import` and
/// `export` statements and `do...while` loops that do not end with a semicolon.
pub(crate) struct AsiDependentStatement(RuleInfo);

impl AsiDependentStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "asi-dependent-statement",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a statement ends without a semicolon and relies on automatic semicolon insertion",
        ))
    }
}

impl Default for AsiDependentStatement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsiDependentStatement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let kinds = [
            EXPR_STMT,
            VAR_DECL,
            RETURN_STMT,
            THROW_STMT,
            BREAK_STMT,
            CONTINUE_STMT,
            DO_STMT,
            IMPORT_DECL,
            EXPORT_ASSIGNMENT,
        ];
        let statements: Vec<_> = kinds.iter().flat_map(|k| cx.nodes_of(*k)).collect();
        for statement in statements {
            if statement.kind() == VAR_DECL && statement.parent().is_some_and(|p| matches!(p.kind(), k if k == tx0_ts::kind::FOR_STMT || k == tx0_ts::kind::FOR_IN_STMT || k == tx0_ts::kind::FOR_OF_STMT || k == tx0_ts::kind::EXPORT_DECL)) {
                continue;
            }
            if statement.child_token(SEMICOLON).is_some() || crate::syntax::recovered(statement) {
                continue;
            }
            let Some(last) = statement.last_token() else { continue };
            cx.report_span(
                crate::syntax::token_span(last),
                crate::symbol(statement),
                "this statement has no semicolon",
            )
            .emit();
        }
    }
}
