use tx0_c::kind::{
    BREAK_STMT, COMPOUND_STMT, CONTINUE_STMT, DECLARATION, EMPTY_STMT, EXPR_STMT, GOTO_STMT, LABELED_STMT,
    RETURN_STMT,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::scope::Scopes;
use crate::syntax::{Call, is_directive, is_statement};

/// `return err; cleanup(p);`: nothing can reach a statement right after a jump unless it
/// carries a label, so it is dead; often it was meant to come before the jump.
///
/// The statement must follow a `return`, `break`, `continue`, `goto`, or a call of the C
/// library's `exit` or `abort`, in the same block, with no directive between, and hold no
/// label anywhere inside, which a `switch` could jump to. Declarations, empty statements
/// and a `break` after a `return`, which some write out of habit, are left alone, and so
/// is code after a macro used as a statement without `;`, which may expand to `case` labels.
pub(crate) struct UnreachableCode(RuleInfo);

impl UnreachableCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "unreachable-code",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a statement follows a `return`, `break`, `continue` or `goto` in the same block and never runs",
        ))
    }
}

impl Default for UnreachableCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnreachableCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPOUND_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for block in cx.nodes_of(COMPOUND_STMT) {
            let mut after_jump: Option<SyntaxNode<'_>> = None;
            for child in block.children() {
                // A macro used as a statement without `;`, such as `INVALID_CASES(ptr, end)`,
                // may expand to `case` labels, which control reaches.
                if is_directive(child.kind()) || child.kind() == tx0_c::kind::MACRO_STMT {
                    after_jump = None;
                    continue;
                }
                if child.kind() == LABELED_STMT {
                    // `case 1: return 1;` jumps as its statement does.
                    after_jump =
                        child.children().last().filter(|s| is_statement(s.kind()) && jumps(&scopes, *s));
                    continue;
                }
                if let Some(jump) = after_jump {
                    let dead = is_statement(child.kind())
                        && child.kind() != EMPTY_STMT
                        && child.kind() != BREAK_STMT
                        && !child.descendants().any(|d| d.kind() == LABELED_STMT);
                    if dead && as_written(&scopes, child) && as_written(&scopes, jump) {
                        cx.report(child, "this statement is never reached")
                            .label(jump, "control leaves here")
                            .emit();
                    }
                    after_jump = None;
                    continue;
                }
                if child.kind() == DECLARATION {
                    continue;
                }
                if jumps(&scopes, child) {
                    after_jump = Some(child);
                }
            }
        }
    }
}

/// Whether a statement always leaves the block.
fn jumps(scopes: &Scopes<'_>, stmt: SyntaxNode<'_>) -> bool {
    let kind = stmt.kind();
    if [RETURN_STMT, BREAK_STMT, CONTINUE_STMT, GOTO_STMT].contains(&kind) {
        return true;
    }
    if kind != EXPR_STMT {
        return false;
    }
    stmt.first_child()
        .and_then(Call::of)
        .is_some_and(|c| (c.name() == b"exit" || c.name() == b"abort") && library_function(scopes, c.name()))
}
