use tx0_c::kind::{COMPOUND_STMT, DECLARATION, EXPR_STMT, IF_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::facts::{address_taken, branches, changes, dereferences, function_of, name_of};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::is_directive;

/// `n = p->len; if (p == NULL) return;`: the test comes too late, since `p->len` has
/// already crashed if `p` is NULL; either the test is not needed or it belongs before the
/// dereference.
///
/// The dereference must be in an expression statement or declaration of a block that
/// always runs, the test, `!p` or `p == NULL`, in an `if` among the next eight statements
/// of the same block, and the statements in between may not change `p`, branch or jump. `p` must
/// be a local variable or parameter whose address is never taken.
pub(crate) struct CheckAfterDereference(RuleInfo);

impl CheckAfterDereference {
    pub(crate) fn new() -> Self {
        Self(info(
            "check-after-dereference",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-476"],
            "a pointer is tested for NULL after it was already dereferenced",
        ))
    }
}

impl Default for CheckAfterDereference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CheckAfterDereference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPOUND_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for block in cx.nodes_of(COMPOUND_STMT) {
            let statements: Vec<_> = block.children().collect();
            let mut reported: Vec<(Decl<'_>, tx0_syntax::NodeId)> = Vec::new();
            for (i, first) in statements.iter().enumerate() {
                if !(first.kind() == EXPR_STMT || first.kind() == DECLARATION)
                    || !may_test(&statements[i + 1..])
                    || branches(*first)
                {
                    continue;
                }
                for (decl, place) in dereferences(&scopes, *first) {
                    if !matches!(decl.kind, DeclKind::Local | DeclKind::Parameter) || !decl.certain() {
                        continue;
                    }
                    if changes(&scopes, *first, decl) {
                        continue;
                    }
                    let Some(test) = later_test(&scopes, &statements[i + 1..], decl) else { continue };
                    let function = function_of(block).unwrap_or(block);
                    if address_taken(&scopes, function, decl)
                        || !as_written(&scopes, *first)
                        || !as_written(&scopes, test)
                    {
                        continue;
                    }
                    if reported.contains(&(decl, test.id())) {
                        continue;
                    }
                    reported.push((decl, test.id()));
                    let name = name_of(decl.name);
                    cx.report(test, format!("`{name}` is tested for NULL after it was dereferenced"))
                        .label(place, "dereferenced here")
                        .note("if it can be NULL, the dereference crashes first; test it earlier or drop the test")
                        .emit();
                }
            }
        }
    }
}

/// Whether [`later_test`] can find a test in these statements at all: an `if` within reach,
/// with only expression statements and declarations before it.
fn may_test(rest: &[SyntaxNode<'_>]) -> bool {
    for stmt in rest.iter().take(LOOKAHEAD) {
        let kind = stmt.kind();
        if kind == IF_STMT {
            return true;
        }
        if is_directive(kind) || !(kind == EXPR_STMT || kind == DECLARATION) {
            return false;
        }
    }
    false
}

/// How many statements after the dereference are searched for the test.
const LOOKAHEAD: usize = 8;

/// The condition of a later `if` that tests the variable for NULL, with only straight-line
/// statements that leave it alone in between.
fn later_test<'a>(scopes: &Scopes<'_>, rest: &[SyntaxNode<'a>], decl: Decl<'_>) -> Option<SyntaxNode<'a>> {
    for stmt in rest.iter().take(LOOKAHEAD) {
        if is_directive(stmt.kind()) {
            return None;
        }
        if stmt.kind() == IF_STMT {
            let condition = stmt.first_child()?;
            return super::null_test(scopes, condition, decl).then_some(condition);
        }
        if !(stmt.kind() == EXPR_STMT || stmt.kind() == DECLARATION) || changes(scopes, *stmt, decl) {
            return None;
        }
        if stmt.descendants().skip(1).any(|d| crate::syntax::is_statement(d.kind())) {
            return None;
        }
    }
    None
}
