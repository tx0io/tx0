use tx0_c::kind::{ASSIGN_EXPR, BINARY_EXPR, CHAR_LITERAL, EQ, EQ2, INIT_DECLARATOR, NEQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{literal_token, operation, unparen};
use crate::types::type_of;

/// `if (p == '\0')` or `p = '\0';`: `'\0'` is a null pointer constant, so this tests or
/// sets the pointer rather than the character it points to, which `*p == '\0'` does.
/// Other character literals make an integer a pointer.
///
/// The pointer must be a variable or field whose type the file shows.
pub(crate) struct CharLiteralAsPointer(RuleInfo);

impl CharLiteralAsPointer {
    pub(crate) fn new() -> Self {
        Self(info(
            "char-literal-as-pointer",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a pointer is assigned or compared with a character literal, where the character it points to was meant",
        ))
    }
}

impl Default for CharLiteralAsPointer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CharLiteralAsPointer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let character = |n: tx0_syntax::SyntaxNode<'_>| {
            literal_token(unparen(n)).is_some_and(|t| t.kind() == CHAR_LITERAL)
        };
        let mut found = Vec::new();
        for kind in [ASSIGN_EXPR, BINARY_EXPR] {
            for expr in cx.nodes_of(kind) {
                let Some(op) = operation(expr) else { continue };
                if ![EQ, EQ2, NEQ].contains(&op.op()) {
                    continue;
                }
                let (pointer, literal) = if character(op.right) {
                    (op.left, op.right)
                } else if character(op.left) && op.op() != EQ {
                    (op.right, op.left)
                } else {
                    continue;
                };
                if type_of(&scopes, pointer).is_some_and(|t| t.is_pointer()) && as_written(&scopes, expr) {
                    found.push((expr, pointer, literal));
                }
            }
        }
        for init in cx.nodes_of(INIT_DECLARATOR) {
            if init.child_token(EQ).is_none() {
                continue;
            }
            let Some(value) = init.children().last().filter(|v| character(*v)) else { continue };
            let Some(name) = init.first_child().and_then(crate::syntax::declarator_name) else { continue };
            let Some(decl) = scopes.declared(name) else { continue };
            if crate::types::decl_type(&scopes, &decl).is_some_and(|t| t.is_pointer()) {
                found.push((init, init, value));
            }
        }
        found.sort_by_key(|(e, _, _)| e.text_range().start);
        for (expr, pointer, literal) in found {
            let shown = crate::syntax::one_line(cx, literal);
            let target = if pointer == expr {
                "the pointer".to_owned()
            } else {
                format!("`{}`", crate::syntax::one_line(cx, pointer))
            };
            cx.report(expr, format!("{target} is a pointer but is used with the character {shown}"))
                .note("the character it points to was likely meant")
                .emit();
        }
    }
}
