use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ANONYMOUS_METHOD, BINARY_EXPR, BREAK_STMT, DO_STMT, GOTO_STMT, LAMBDA_EXPR, LITERAL, LOCAL_FUNCTION,
    NAME_REF, PAREN_EXPR, PREFIX_EXPR, RETURN_STMT, THROW_EXPR, THROW_STMT, WHILE_STMT, YIELD_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{condition, enclosing_body, is_local, mentions, writes};

use super::info;

/// When the condition of a loop reads only local variables and constants, and the body
/// neither changes any of those variables nor leaves the loop with `break`, `return`,
/// `throw`, `goto` or `yield`, the condition has the same value on every round: the loop
/// either never runs or never ends. Usually an increment or a reassignment is missing. A
/// variable that a lambda or local function captures counts as changed.
pub(crate) struct LoopConditionUnchanged(RuleInfo);

impl LoopConditionUnchanged {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-condition-unchanged",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `while` loop tests only local variables that its body never changes, and has no other exit",
        ))
    }
}

impl Default for LoopConditionUnchanged {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopConditionUnchanged {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["while"]) {
            return;
        }
        for kind in [WHILE_STMT, DO_STMT] {
            for stmt in cx.nodes_of(kind) {
                let Some(cond) = condition(stmt) else { continue };
                let names: Vec<SyntaxNode<'_>> =
                    cond.descendants().filter(|n| n.kind() == NAME_REF).collect();
                if names.is_empty() || !simple(cond) || !names.iter().all(|n| is_local(*n)) {
                    continue;
                }
                let Some(body) =
                    (if kind == WHILE_STMT { stmt.children().nth(1) } else { stmt.first_child() })
                else {
                    continue;
                };
                if body.descendants().any(|n| EXITS.contains(&n.kind())) {
                    continue;
                }
                if names.iter().any(|n| writes(body, n.text()) || captured(stmt, n.text())) {
                    continue;
                }
                let shown: Vec<String> =
                    names.iter().map(|n| format!("`{}`", String::from_utf8_lossy(n.text()))).collect();
                cx.report(
                    cond,
                    format!(
                        "nothing in the loop changes {}, and the loop has no other exit",
                        shown.join(", ")
                    ),
                )
                .emit();
            }
        }
    }
}

const EXITS: [tx0_syntax::SyntaxKind; 7] =
    [BREAK_STMT, RETURN_STMT, THROW_STMT, THROW_EXPR, GOTO_STMT, YIELD_STMT, LOCAL_FUNCTION];

/// Whether a condition is made of names, literals and operators only.
fn simple(cond: SyntaxNode<'_>) -> bool {
    cond.descendants().all(|n| {
        [NAME_REF, LITERAL, BINARY_EXPR, PAREN_EXPR, PREFIX_EXPR].contains(&n.kind())
            && n.child_tokens().all(|t| t.text() != b"++" && t.text() != b"--")
    })
}

/// Whether a lambda, anonymous method or local function in the member mentions the name.
fn captured(stmt: SyntaxNode<'_>, name: &[u8]) -> bool {
    let mut outer = stmt;
    while let Some(body) = enclosing_body(outer) {
        outer = body;
    }
    outer
        .descendants()
        .filter(|n| [LAMBDA_EXPR, ANONYMOUS_METHOD, LOCAL_FUNCTION].contains(&n.kind()))
        .any(|f| mentions(f, name))
}
