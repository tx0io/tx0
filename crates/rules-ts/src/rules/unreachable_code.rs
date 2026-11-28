use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxKind, SyntaxNode};
use tx0_ts::kind::{
    BLOCK, BREAK_STMT, CASE_CLAUSE, CONST_KW, CONTINUE_STMT, DECLARATOR, DECLARE_KW, DEFAULT_CLAUSE,
    EMPTY_STMT, ENUM_DECL, EQ, FUNCTION_DECL, INTERFACE_DECL, MODULE_BLOCK, RETURN_STMT, SOURCE_FILE,
    THROW_STMT, TYPE_ALIAS_DECL, VAR_DECL, VAR_KW,
};

use super::info;
use crate::syntax::{recovered, statements};

/// Statements after `return`, `throw`, `break` or `continue` in the same block never run.
///
/// Declarations that take effect before the code around them runs are not code that is
/// skipped: function declarations, which are hoisted and often placed after the `return`
/// they serve, `var` declarations without a value, and TypeScript's types, interfaces and
/// ambient declarations. They are passed over, and the first statement after them that
/// would have run is reported. Const enums are erased by the compiler and count as
/// declarations too. Blocks the parser could not read completely are skipped, and so are
/// statements it had to recover around, as when it reads a syntax it does not know.
pub(crate) struct UnreachableCode(RuleInfo);

impl UnreachableCode {
    pub(crate) fn new() -> Self {
        Self(info("unreachable-code", Tier::Default, Level::Warning, &["bug"], "code that can never run"))
    }
}

impl Default for UnreachableCode {
    fn default() -> Self {
        Self::new()
    }
}

const LISTS: [SyntaxKind; 5] = [SOURCE_FILE, BLOCK, MODULE_BLOCK, CASE_CLAUSE, DEFAULT_CLAUSE];

impl Rule for UnreachableCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut lists: Vec<SyntaxNode<'_>> = LISTS.iter().flat_map(|&k| cx.nodes_of(k)).collect();
        lists.sort_unstable_by_key(|n| n.id().0);
        for list in lists {
            // Only a list with a jump among its statements has code after one.
            if !statements(list).any(|s| JUMPS.contains(&s.kind())) {
                continue;
            }
            let statements: Vec<SyntaxNode<'_>> = statements(list).collect();
            if statements.iter().any(|s| s.kind() == SyntaxKind::ERROR) {
                continue;
            }
            let Some(jump) = statements.iter().position(|s| JUMPS.contains(&s.kind())) else { continue };
            let next = statements[jump + 1..].iter().find(|s| !hoisted(**s));
            if let Some(next) = next.filter(|n| !recovered(**n) && !recovered(statements[jump])) {
                cx.report(*next, "this code is never reached")
                    .label(statements[jump], "control leaves here")
                    .emit();
            }
        }
    }
}

const JUMPS: [SyntaxKind; 4] = [RETURN_STMT, THROW_STMT, BREAK_STMT, CONTINUE_STMT];

/// Whether a statement only declares something that exists before the code around it runs.
fn hoisted(stmt: SyntaxNode<'_>) -> bool {
    let kind = stmt.kind();
    if [FUNCTION_DECL, INTERFACE_DECL, TYPE_ALIAS_DECL, EMPTY_STMT].contains(&kind) {
        return true;
    }
    if stmt.child_token(DECLARE_KW).is_some() || (kind == ENUM_DECL && stmt.child_token(CONST_KW).is_some()) {
        return true;
    }
    kind == VAR_DECL
        && stmt.child_token(VAR_KW).is_some()
        && stmt.children().filter(|d| d.kind() == DECLARATOR).all(|d| d.child_token(EQ).is_none())
}
