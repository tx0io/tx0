use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    BINARY_EXPR, DICT_EXPR, FLOAT, INT, LIST_EXPR, LITERAL, MINUS, PLUS, SET_EXPR, SLASH, STAR, STRING_LIT,
    TUPLE_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::unparen;

/// `"total: " + 3`, `[1, 2] + (3,)`, `"ab" - "b"`: arithmetic between literals of types
/// that do not support it raises `TypeError` when the line runs. Usually a value was meant
/// to be converted, as in `"total: " + str(3)`, or an f-string was meant.
///
/// Checked are `+`, `-`, `*` and `/` between two operands written as literals or
/// displays, whose types Python knows not to combine.
pub(crate) struct IncompatibleLiteralOperands(RuleInfo);

impl IncompatibleLiteralOperands {
    pub(crate) fn new() -> Self {
        Self(info(
            "incompatible-literal-operands",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an operator combines two literals of types that do not support it",
        ))
    }
}

impl Default for IncompatibleLiteralOperands {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Str,
    Bytes,
    Int,
    Float,
    List,
    Tuple,
    Dict,
    Set,
}

fn kind_of(node: SyntaxNode<'_>) -> Option<Kind> {
    let node = unparen(node);
    Some(match node.kind() {
        k if k == STRING_LIT => {
            if crate::syntax::plain_string(node)? {
                Kind::Bytes
            } else {
                Kind::Str
            }
        }
        k if k == LIST_EXPR => Kind::List,
        k if k == TUPLE_EXPR => Kind::Tuple,
        k if k == DICT_EXPR => Kind::Dict,
        k if k == SET_EXPR => Kind::Set,
        k if k == LITERAL => match node.first_token()?.kind() {
            t if t == INT => Kind::Int,
            t if t == FLOAT => Kind::Float,
            _ => return None,
        },
        _ => return None,
    })
}

fn name(kind: Kind) -> &'static str {
    match kind {
        Kind::Str => "a string",
        Kind::Bytes => "bytes",
        Kind::Int => "an int",
        Kind::Float => "a float",
        Kind::List => "a list",
        Kind::Tuple => "a tuple",
        Kind::Dict => "a dict",
        Kind::Set => "a set",
    }
}

/// Whether Python can apply the operator to the two kinds.
fn supported(op: tx0_syntax::SyntaxKind, a: Kind, b: Kind) -> bool {
    use Kind::{Bytes, Float, Int, List, Str, Tuple};
    let number = |k: Kind| matches!(k, Int | Float);
    let sequence = |k: Kind| matches!(k, Str | Bytes | List | Tuple);
    match op {
        o if o == PLUS => (number(a) && number(b)) || (a == b && sequence(a)),
        o if o == MINUS => (number(a) && number(b)) || (a == b && a == Kind::Set),
        o if o == STAR => (number(a) && number(b)) || (sequence(a) && b == Int) || (a == Int && sequence(b)),
        o if o == SLASH => number(a) && number(b),
        _ => true,
    }
}

impl Rule for IncompatibleLiteralOperands {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = expr.child_tokens().find(|t| [PLUS, MINUS, STAR, SLASH].contains(&t.kind()))
            else {
                continue;
            };
            let mut parts = expr.children();
            let (Some(left), Some(right)) = (parts.next(), parts.next()) else { continue };
            let (Some(a), Some(b)) = (kind_of(left), kind_of(right)) else { continue };
            if supported(op.kind(), a, b) {
                continue;
            }
            let op_text = String::from_utf8_lossy(op.text()).into_owned();
            cx.report(expr, format!("`{op_text}` between {} and {} raises `TypeError`", name(a), name(b)))
                .emit();
        }
    }
}
