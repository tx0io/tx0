use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    CALL_EXPR, COMPARE_EXPR, DICT_COMP, DICT_EXPR, FALSE_KW, FLOAT, IMAG, IN_KW, INT, LIST_COMP, LIST_EXPR,
    LITERAL, NONE_KW, SET_COMP, SET_EXPR, STRING_LIT, SUBSCRIPT_EXPR, TRUE_KW, TUPLE_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use crate::syntax::unparen;

/// `("a", 1) ("b", 2)` in a list, `x in 5`, `None[0]`: a literal is called, searched or
/// indexed although its type does not allow it, and Python raises `TypeError`. A call
/// of a tuple or string literal usually means a comma is missing between two items of a
/// list.
///
/// Reported are calls of string, number, `None`, tuple, list, dict and set literals and
/// displays, `in` and `not in` with a number, `None`, `True` or `False` on the right, and
/// subscripts of numbers and `None`.
pub(crate) struct LiteralMisuse(RuleInfo);

impl LiteralMisuse {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-misuse",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a literal is called, searched with `in` or indexed, which its type does not support",
        ))
    }
}

impl Default for LiteralMisuse {
    fn default() -> Self {
        Self::new()
    }
}

/// The type of a literal or display, by name.
fn literal_type(node: SyntaxNode<'_>) -> Option<&'static str> {
    let node = unparen(node);
    Some(match node.kind() {
        k if k == STRING_LIT => "string",
        k if k == TUPLE_EXPR => "tuple",
        k if k == LIST_EXPR || k == LIST_COMP => "list",
        k if k == DICT_EXPR || k == DICT_COMP => "dict",
        k if k == SET_EXPR || k == SET_COMP => "set",
        k if k == LITERAL => scalar(node)?,
        _ => return None,
    })
}

/// The type of a number, `None` or boolean literal.
fn scalar(node: SyntaxNode<'_>) -> Option<&'static str> {
    let node = unparen(node);
    if node.kind() != LITERAL {
        return None;
    }
    Some(match node.first_token()?.kind() {
        k if k == INT => "int",
        k if k == FLOAT => "float",
        k if k == IMAG => "complex number",
        k if k == NONE_KW => "`None`",
        k if k == TRUE_KW || k == FALSE_KW => "bool",
        _ => return None,
    })
}

impl Rule for LiteralMisuse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR, COMPARE_EXPR, SUBSCRIPT_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found: Vec<(SyntaxNode<'_>, String)> = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child() else { continue };
            if let Some(kind) = literal_type(callee) {
                let hint = if kind == "string" || kind == "tuple" {
                    "; a comma may be missing before the parentheses"
                } else {
                    ""
                };
                found.push((callee, format!("{} is called, which raises `TypeError`{hint}", article(kind))));
            }
        }
        for compare in cx.nodes_of(COMPARE_EXPR) {
            let elements: Vec<Element<'_>> = compare.elements().collect();
            for (at, element) in elements.iter().enumerate() {
                let Element::Token(op) = *element else { continue };
                if op.kind() != IN_KW {
                    continue;
                }
                let Some(right) = elements[at + 1..].iter().find_map(|e| e.into_node()) else { continue };
                if let Some(kind) = scalar(right) {
                    found.push((
                        compare,
                        format!("{} cannot be searched with `in`, so this raises `TypeError`", article(kind)),
                    ));
                }
            }
        }
        for subscript in cx.nodes_of(SUBSCRIPT_EXPR) {
            let Some(base) = subscript.first_child() else { continue };
            if let Some(kind) = scalar(base).filter(|k| *k != "bool") {
                found.push((
                    subscript,
                    format!("{} cannot be indexed, so this raises `TypeError`", article(kind)),
                ));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

/// The name of a type with its article: `an int`, `a tuple`, and `None` alone.
fn article(kind: &str) -> String {
    if kind.starts_with('`') {
        kind.to_owned()
    } else if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
        format!("an {kind}")
    } else {
        format!("a {kind}")
    }
}
