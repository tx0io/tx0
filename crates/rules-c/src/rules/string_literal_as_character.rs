use tx0_c::kind::{ASSIGN_EXPR, BINARY_EXPR, EQ, EQ2, INIT_DECLARATOR, NEQ, STRING_LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::{Base, type_of};

/// `if (c == "x")` or `char sep = ",";`: a string literal is an array that converts to a
/// pointer, so the character is compared with an address, or gets part of one. The
/// character literal `'x'` was meant.
///
/// The variable must be declared in the file with a character type.
pub(crate) struct StringLiteralAsCharacter(RuleInfo);

impl StringLiteralAsCharacter {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-literal-as-character",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a character variable is compared with or assigned a string literal rather than a character literal",
        ))
    }
}

impl Default for StringLiteralAsCharacter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringLiteralAsCharacter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let string = |n: tx0_syntax::SyntaxNode<'_>| {
            let n = unparen(n);
            n.kind() == tx0_c::kind::LITERAL && n.first_token().is_some_and(|t| t.kind() == STRING_LITERAL)
        };
        let is_char = |t: &crate::types::Type<'_>| t.derived.is_empty() && matches!(t.base, Base::Char);
        let mut found = Vec::new();
        for kind in [ASSIGN_EXPR, BINARY_EXPR] {
            for expr in cx.nodes_of(kind) {
                let Some(op) = operation(expr) else { continue };
                if ![EQ, EQ2, NEQ].contains(&op.op()) {
                    continue;
                }
                let (variable, literal) = if string(op.right) {
                    (op.left, op.right)
                } else if string(op.left) && op.op() != EQ {
                    (op.right, op.left)
                } else {
                    continue;
                };
                if type_of(&scopes, variable).is_some_and(|t| is_char(&t)) && as_written(&scopes, expr) {
                    found.push((expr, literal));
                }
            }
        }
        for init in cx.nodes_of(INIT_DECLARATOR) {
            if init.child_token(EQ).is_none() {
                continue;
            }
            let Some(value) = init.children().last().filter(|v| string(*v)) else { continue };
            let Some(name) = init.first_child().and_then(crate::syntax::declarator_name) else { continue };
            let Some(decl) = scopes.declared(name) else { continue };
            if crate::types::decl_type(&scopes, &decl).is_some_and(|t| is_char(&t)) {
                found.push((init, value));
            }
        }
        found.sort_by_key(|(e, _)| e.text_range().start);
        for (expr, literal) in found {
            let shown = crate::syntax::one_line(cx, literal);
            cx.report(expr, format!("a character is used with the string {shown}, which is an address"))
                .emit();
        }
    }
}
