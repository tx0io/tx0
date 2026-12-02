use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, EQ_EQ, GT_EQ, LT, MINUS, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, int_value, operator, unparen};

/// `strings.Index(s, sub) != -1` asks for a position and throws it away; `strings.Contains(s,
/// sub)` says what is meant. The same holds for `IndexByte`, `IndexRune` and `IndexAny`,
/// whose counterparts are `ContainsRune` and `ContainsAny`, and for `bytes`.
///
/// The call must be one of those functions of `strings` or `bytes`, resolved through the
/// imports, compared as `!= -1`, `>= 0`, `== -1` or `< 0`. The fix writes the matching
/// `Contains` call, negated where needed, and is safe. `IndexByte` becomes `ContainsRune`,
/// which looks for a rune: the two agree only for an ASCII byte, so only an `IndexByte`
/// whose byte is an integer or rune literal below 0x80 is reported.
pub(crate) struct IndexForContains(RuleInfo);

impl IndexForContains {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "index-for-contains",
            Tier::All,
            Level::Warning,
            &["style"],
            "the result of `Index` is compared with -1 or 0 only to learn whether a text contains another",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for IndexForContains {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IndexForContains {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR]).imports(&["strings", "bytes"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"strings") && !scope::imports(tree, b"bytes") {
            return;
        }
        let scopes = Scopes::of(cx);
        for compare in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(compare) else { continue };
            let operands: Vec<_> = compare.children().map(unparen).collect();
            let [call, bound] = operands.as_slice() else { continue };
            let contains = match (op, minus_one(*bound), int_value(*bound) == Some(0)) {
                (k, true, _) if k == BANG_EQ => true,
                (k, true, _) if k == EQ_EQ => false,
                (k, _, true) if k == GT_EQ => true,
                (k, _, true) if k == LT => false,
                _ => continue,
            };
            let Some((b"strings" | b"bytes", function)) = called(&scopes, *call) else { continue };
            // `IndexByte` finds a byte where `ContainsRune` looks for a rune; they agree for an
            // ASCII byte given as a constant, which converts to either type.
            if function == b"IndexByte"
                && !arguments(*call).get(1).is_some_and(|b| ascii_constant(unparen(*b)))
            {
                continue;
            }
            let replacement = match function {
                b"Index" => "Contains",
                b"IndexByte" | b"IndexRune" => "ContainsRune",
                b"IndexAny" => "ContainsAny",
                _ => continue,
            };
            let Some(qualifier) = call.first_child().and_then(SyntaxNode::first_child) else { continue };
            let Some(args) = call.child(tx0_go::kind::ARG_LIST) else { continue };
            let rewritten = format!(
                "{}{}.{replacement}{}",
                if contains { "" } else { "!" },
                cx.text_of(qualifier),
                cx.text_of(args)
            );
            cx.report(compare, format!("this can be written as `{rewritten}`"))
                .fix(
                    Applicability::Safe,
                    format!("call `{replacement}`"),
                    vec![replace(compare, rewritten.as_str())],
                )
                .emit();
        }
    }
}

/// Whether an expression is the literal `-1`.
fn minus_one(expr: SyntaxNode<'_>) -> bool {
    expr.kind() == UNARY_EXPR
        && expr.child_token(MINUS).is_some()
        && expr.first_child().and_then(int_value) == Some(1)
}

/// Whether an expression is an integer or rune literal of an ASCII character.
fn ascii_constant(expr: SyntaxNode<'_>) -> bool {
    if let Some(value) = int_value(expr) {
        return value < 0x80;
    }
    let Some(token) =
        expr.first_token().filter(|t| expr.kind() == tx0_go::kind::LITERAL && t.kind() == tx0_go::kind::RUNE)
    else {
        return false;
    };
    let text = token.text();
    let inner = text.strip_prefix(b"'").and_then(|t| t.strip_suffix(b"'")).unwrap_or_default();
    match inner {
        [c] => c.is_ascii(),
        [b'\\', c] => b"abfnrtv\\'\"".contains(c) || *c == b'0',
        _ => false,
    }
}
