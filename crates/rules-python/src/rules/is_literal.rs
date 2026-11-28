use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_python::kind::{
    COMPARE_EXPR, DICT_COMP, DICT_EXPR, FLOAT, IMAG, INT, IS_KW, LIST_COMP, LIST_EXPR, LITERAL, MINUS,
    NOT_KW, PLUS, SET_COMP, SET_EXPR, STRING_LIT, TUPLE_EXPR, UNARY_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use crate::syntax::{plain_string, unparen};

/// `x is 1`, `name is not "main"`: `is` compares identity, and whether two equal strings,
/// numbers or tuples are the same object depends on the interpreter and on how the values
/// were made. `CPython` warns about such comparisons when it compiles them. A list, dict or
/// set written in place, as in `x is []`, is a new object and never identical to anything,
/// so the comparison has a fixed result.
///
/// The fix for a literal replaces `is` with `==` and `is not` with `!=`. It is offered as
/// unsafe, since the other operand may define equality in its own way.
pub(crate) struct IsLiteral(RuleInfo);

impl IsLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "is-literal",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`is` or `is not` compares with a literal",
        ))
    }
}

impl Default for IsLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IsLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPARE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for compare in cx.nodes_of(COMPARE_EXPR) {
            if !compare.child_tokens().any(|t| t.kind() == IS_KW) {
                continue;
            }
            let elements: Vec<Element<'_>> = compare.elements().collect();
            for (at, element) in elements.iter().enumerate() {
                let Element::Token(is) = *element else { continue };
                if is.kind() != IS_KW {
                    continue;
                }
                let not = elements.get(at + 1).and_then(|e| e.into_token()).filter(|t| t.kind() == NOT_KW);
                let left = elements[..at].iter().rev().find_map(|e| e.into_node());
                let right = elements[at + 1..].iter().find_map(|e| e.into_node());
                let (Some(left), Some(right)) = (left, right) else { continue };
                let Some((operand, kind)) =
                    [right, left].into_iter().find_map(|n| literal(unparen(n)).map(|kind| (n, kind)))
                else {
                    continue;
                };
                let (operator, equality) = if not.is_some() { ("is not", "!=") } else { ("is", "==") };
                let literal = cx.text_of(operand).to_owned();
                match kind {
                    Literal::Value(kind) => {
                        let span = Span::new(is.text_range().start, not.unwrap_or(is).text_range().end);
                        let edit = Edit { span, replacement: equality.to_owned() };
                        cx.report(compare, format!("`{operator}` compares identity; use `{equality}` to compare with the {kind} `{literal}`"))
                            .note("whether equal values are the same object depends on the interpreter")
                            .fix(Applicability::Unsafe, format!("write `{equality}`"), vec![edit])
                            .emit();
                    }
                    Literal::New(kind) => {
                        let result = if not.is_some() { "true" } else { "false" };
                        cx.report(
                            compare,
                            format!("this comparison is always {result}, since `{literal}` is a new {kind}"),
                        )
                        .emit();
                    }
                }
            }
        }
    }
}

enum Literal {
    /// A constant of the named type, which may or may not be shared with equal values.
    Value(&'static str),
    /// A new object of the named type.
    New(&'static str),
}

fn literal(node: SyntaxNode<'_>) -> Option<Literal> {
    if let Some(name) = constant(node) {
        return Some(Literal::Value(name));
    }
    let new = match node.kind() {
        k if k == LIST_EXPR || k == LIST_COMP => "list",
        k if k == DICT_EXPR || k == DICT_COMP => "dict",
        k if k == SET_EXPR || k == SET_COMP => "set",
        _ => return None,
    };
    Some(Literal::New(new))
}

/// The type of a number or string literal, signed numbers and tuples of such included.
fn constant(node: SyntaxNode<'_>) -> Option<&'static str> {
    let kind = node.kind();
    if kind == UNARY_EXPR {
        let sign = node.first_token().is_some_and(|t| t.kind() == MINUS || t.kind() == PLUS);
        let number = node.first_child().filter(|n| n.kind() == LITERAL).and_then(constant);
        return number.filter(|_| sign);
    }
    if kind == TUPLE_EXPR {
        return node.children().all(|n| constant(unparen(n)).is_some()).then_some("tuple");
    }
    if kind == STRING_LIT {
        return plain_string(node).map(|bytes| if bytes { "bytes" } else { "string" });
    }
    if kind != LITERAL {
        return None;
    }
    match node.first_token()?.kind() {
        k if k == INT => Some("int"),
        k if k == FLOAT => Some("float"),
        k if k == IMAG => Some("complex number"),
        _ => None,
    }
}
