use tx0_c::kind::{BINARY_EXPR, CHAR_KW, EQ2, NAME_REF, NEQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::facts::name_of;
use crate::scope::{Decl, Scopes};
use crate::syntax::{operation, unparen};
use crate::types::derivations;

/// `char c; while ((c = getchar()) != EOF)`: `getchar` returns an `int` so that `EOF`
/// differs from every character. Stored in a `char`, either the byte 0xFF reads as `EOF`
/// and ends the loop early, or, where `char` is unsigned, `EOF` never matches and the loop
/// does not end. The variable must be an `int`.
///
/// The variable must be declared in the file as `char`, `signed char` or `unsigned char`,
/// and `EOF` must come from the headers.
pub(crate) struct CharComparedWithEof(RuleInfo);

impl CharComparedWithEof {
    pub(crate) fn new() -> Self {
        Self(info(
            "char-compared-with-eof",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-197"],
            "a `char` variable is compared with `EOF`, which a `char` cannot tell apart from a real character",
        ))
    }
}

impl Default for CharComparedWithEof {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CharComparedWithEof {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if scopes.mentions(b"EOF") {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.op() == EQ2 || o.op() == NEQ) else { continue };
            let eof = |n: SyntaxNode<'_>| {
                let n = unparen(n);
                n.kind() == NAME_REF && n.text() == b"EOF"
            };
            let variable = if eof(op.right) {
                op.left
            } else if eof(op.left) {
                op.right
            } else {
                continue;
            };
            let variable = assigned_value(unparen(variable));
            let Some(decl) = scopes.decl_of(variable).filter(|d| is_char(d)) else { continue };
            if !as_written(&scopes, expr) {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(
                expr,
                format!("`{name}` is a `char`, which cannot hold `EOF` apart from the characters"),
            )
            .label(decl.node, "declared as a `char`")
            .note("store the result of `getchar` or `fgetc` in an `int`")
            .emit();
        }
    }
}

/// The target of an assignment used as a value, as in `(c = getchar()) != EOF`.
fn assigned_value(node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    if node.kind() == tx0_c::kind::ASSIGN_EXPR && node.child_token(tx0_c::kind::EQ).is_some() {
        return node.first_child().map_or(node, unparen);
    }
    node
}

/// Whether a variable is declared as one of the character types and nothing more.
fn is_char(decl: &Decl<'_>) -> bool {
    let Some(specifiers) = decl.specifiers else { return false };
    let only_char = specifiers.children().next().is_none()
        && specifiers.child_tokens().any(|t| t.kind() == CHAR_KW)
        && specifiers.child_tokens().all(|t| {
            t.kind() == CHAR_KW
                || t.kind() == tx0_c::kind::SIGNED_KW
                || t.kind() == tx0_c::kind::UNSIGNED_KW
                || tx0_c::kind::QUALIFIERS.contains(t.kind())
                || tx0_c::kind::STORAGE.contains(t.kind())
        });
    decl.certain()
        && decl.is_object()
        && only_char
        && decl.declarator.and_then(derivations).is_some_and(|d| d.is_empty())
}
