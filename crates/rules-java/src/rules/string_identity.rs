use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{EQ, FINAL_KW, LITERAL};
use tx0_rule::{Context, Rule};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use super::reference_comparison::comparisons;
use crate::scope::Scopes;
use crate::syntax::one_line;
use crate::types::STRING;

/// `name == "admin"` compares references, not characters: two strings with the same
/// characters are often different objects, as when one was read from input or built at
/// run time. `equals` compares the characters.
///
/// Both operands must be known to be strings, and not both constants: string literals and
/// `final` variables initialized with one are the same object wherever they have the same
/// characters. A comparison that is only a shortcut before
/// `equals` on the same operands, as in `a == b || a.equals(b)`, is left alone, and so are
/// comparisons in assertions.
pub(crate) struct StringIdentity(RuleInfo);

impl StringIdentity {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-identity",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "strings are compared with `==` or `!=`, which compare references",
        ))
    }
}

impl Default for StringIdentity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringIdentity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let scopes = Scopes::of(cx);
        for (expr, operator, left, right) in comparisons(&scopes, tree.root(), |t| t == STRING) {
            if constant(&scopes, left) && constant(&scopes, right) {
                continue;
            }
            let (left, right) = (one_line(cx, left), one_line(cx, right));
            cx.report(expr, format!("`{left} {operator} {right}` compares the references of two strings"))
                .note("`equals` compares their characters")
                .emit();
        }
    }
}

/// Whether an expression is a string literal or a `final` variable initialized with one.
fn constant(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    if expr.kind() == LITERAL {
        return true;
    }
    let Some(var) = scopes.variable_of(expr) else { return false };
    if !var.has_modifier(FINAL_KW) {
        return false;
    }
    let mut after_eq = false;
    var.node.elements().any(|e| match e {
        Element::Token(t) if t.kind() == EQ => {
            after_eq = true;
            false
        }
        Element::Node(n) => after_eq && n.kind() == LITERAL,
        Element::Token(_) => false,
    })
}
