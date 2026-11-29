//! Facts about expressions, declarations and statements that several rules ask for: the
//! value of an integer constant written with literals only, the length of an array a
//! declaration shows, whether an expression mentions, changes or dereferences a variable,
//! and the calls of a file by the name of their callee.

use tx0_cpp::kind::{
    AMP, AMP2, ARRAY_DECLARATOR, ARROW, ASSIGN_EXPR, BANG, BINARY_EXPR, CALL_EXPR, CARET, CHAR_KW,
    CONDITIONAL_EXPR, EQ2, FIELD_EXPR, FUNCTION_DEF, GT, GT_EQ, INDEX_EXPR, LT, LT_EQ, LT2, MINUS, MINUS2,
    NAME_REF, NEQ, PAREN_EXPR, PERCENT, PIPE, PIPE2, PLUS, PLUS2, POSTFIX_EXPR, PREFIX_EXPR, SIGNED_KW,
    SIZEOF_EXPR, SLASH, STAR, TILDE, UNSIGNED_KW,
};
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxToken, SyntaxTree};

use crate::scope::{Decl, Scopes, Target};
use crate::syntax::{Call, GT2, int_literal, literal_token, operation, unparen};
use crate::types::derivations;

/// The text of a token, for messages.
pub(crate) fn name_of(token: SyntaxToken<'_>) -> String {
    String::from_utf8_lossy(token.text()).into_owned()
}

/// The function definition a node is in.
pub(crate) fn function_of(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|a| a.kind() == FUNCTION_DEF)
}

/// The value of an integer constant expression written with integer and character
/// literals, parentheses and arithmetic only, `~` aside. `None` if anything else takes part, a name
/// above all, which may be a macro, or if the value is not defined, as for a division by
/// zero.
pub(crate) fn constant(node: SyntaxNode<'_>) -> Option<i128> {
    constant_within(node, 0)
}

/// Operators a constant expression may nest. A chain of operators is a tree as deep as it is
/// long, and the recursion must not exhaust the stack; deeper expressions have no value.
const CONSTANT_DEPTH: u32 = 64;

fn constant_within(node: SyntaxNode<'_>, depth: u32) -> Option<i128> {
    if depth > CONSTANT_DEPTH {
        return None;
    }
    let node = unparen(node);
    if let Some(token) = literal_token(node) {
        return if token.kind() == tx0_cpp::kind::INT_LITERAL {
            int_literal(token.text()).map(|(v, _, _)| i128::from(v))
        } else {
            crate::syntax::char_literal(token.text()).map(i128::from)
        };
    }
    if node.kind() == PREFIX_EXPR {
        let operand = constant_within(node.first_child()?, depth + 1)?;
        let op = node.first_token()?.kind();
        return match op {
            k if k == MINUS => Some(-operand),
            k if k == PLUS => Some(operand),
            // `~` depends on the width and signedness of the type.
            k if k == TILDE => None,
            k if k == BANG => Some(i128::from(operand == 0)),
            _ => None,
        };
    }
    let op = operation(node).filter(|_| node.kind() == BINARY_EXPR)?;
    let (a, b) = (constant_within(op.left, depth + 1)?, constant_within(op.right, depth + 1)?);
    let k = op.op();
    let value = if k == PLUS {
        a.checked_add(b)?
    } else if k == MINUS {
        a.checked_sub(b)?
    } else if k == STAR {
        a.checked_mul(b)?
    } else if k == SLASH {
        a.checked_div(b)?
    } else if k == PERCENT {
        a.checked_rem(b)?
    } else if k == LT2 {
        if !(0..64).contains(&b) {
            return None;
        }
        a.checked_shl(u32::try_from(b).ok()?)?
    } else if k == GT2 {
        if !(0..64).contains(&b) {
            return None;
        }
        a >> b
    } else if k == AMP {
        a & b
    } else if k == PIPE {
        a | b
    } else if k == CARET {
        a ^ b
    } else if k == EQ2 {
        i128::from(a == b)
    } else if k == NEQ {
        i128::from(a != b)
    } else if k == LT {
        i128::from(a < b)
    } else if k == GT {
        i128::from(a > b)
    } else if k == LT_EQ {
        i128::from(a <= b)
    } else if k == GT_EQ {
        i128::from(a >= b)
    } else if k == AMP2 {
        i128::from(a != 0 && b != 0)
    } else if k == PIPE2 {
        i128::from(a != 0 || b != 0)
    } else {
        return None;
    };
    Some(value)
}

/// The length a declaration gives an array in its own declarator with a literal, as `10`
/// in `char buf[10]`: the first dimension of a multidimensional array. `None` for
/// anything but an array, and for a length written otherwise, which may be a macro.
pub(crate) fn array_length(decl: &Decl<'_>) -> Option<u64> {
    if !decl.certain() {
        return None;
    }
    let declarator = decl.declarator?;
    if derivations(declarator)?.first() != Some(&crate::types::Derived::Array) {
        return None;
    }
    let name = crate::syntax::declarator_name_node(declarator)?;
    let array = name.parent().filter(|p| p.kind() == ARRAY_DECLARATOR)?;
    let size = array.children().find(|c| *c != name)?;
    let token = literal_token(size)?;
    let (value, _, _) = int_literal(token.text())?;
    Some(value)
}

/// Whether a declaration declares an array of one dimension whose elements are of a
/// character type, so that its length counts bytes: `char buf[16]`, `unsigned char b[4]`.
pub(crate) fn char_array(decl: &Decl<'_>) -> bool {
    let Some(specifiers) = decl.specifiers else { return false };
    let only_char = specifiers.child_tokens().any(|t| t.kind() == CHAR_KW)
        && specifiers.children().next().is_none()
        && specifiers.child_tokens().all(|t| {
            t.kind() == CHAR_KW
                || t.kind() == UNSIGNED_KW
                || t.kind() == SIGNED_KW
                || tx0_cpp::kind::QUALIFIERS.contains(t.kind())
                || tx0_cpp::kind::STORAGE.contains(t.kind())
        });
    only_char && decl.declarator.and_then(derivations).is_some_and(|d| d == [crate::types::Derived::Array])
}

/// Whether a name in an expression is the variable: it resolves to the declaration.
pub(crate) fn refers_to(scopes: &Scopes<'_>, node: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    node.kind() == NAME_REF && matches!(scopes.resolve(node), Target::Decl(d) if d == decl)
}

/// Whether a node mentions a variable: some name in it resolves to the declaration or is
/// spelled like it, as a macro that stands for it might be.
pub(crate) fn mentions(scopes: &Scopes<'_>, node: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    node.descendants().any(|n| {
        (n.kind() == NAME_REF && (refers_to(scopes, n, decl) || n.text() == decl.name.text()))
            || (n.kind() == tx0_cpp::kind::TOKEN_TREE || n.kind() == tx0_cpp::kind::MACRO_ARG)
                && n.tokens().any(|t| t.text() == decl.name.text())
    })
}

/// The first place in a node that reads memory through a pointer variable: `*p`, `p->x`
/// or `p[i]`, outside `sizeof` and outside an address taken with `&`, as in `&p->x`.
pub(crate) fn dereference<'a>(
    scopes: &Scopes<'_>,
    node: SyntaxNode<'a>,
    decl: Decl<'_>,
) -> Option<SyntaxNode<'a>> {
    node.descendants().find(|n| {
        let base = match n.kind() {
            k if k == PREFIX_EXPR && n.child_token(STAR).is_some() => n.first_child(),
            k if k == FIELD_EXPR && n.child_token(ARROW).is_some() => n.first_child(),
            k if k == INDEX_EXPR => n.first_child(),
            _ => None,
        };
        base.map(unparen).is_some_and(|b| refers_to(scopes, b, decl))
            && !unevaluated_or_address(*n, node)
            && !crate::syntax::in_macro_use(*n, |name| crate::rules::known_function(scopes, name))
    })
}

/// The variables a node dereferences, as [`dereference`] finds them, each once, with the
/// first place.
pub(crate) fn dereferences<'a, 's>(
    scopes: &Scopes<'s>,
    node: SyntaxNode<'a>,
) -> Vec<(Decl<'s>, SyntaxNode<'a>)> {
    let mut out: Vec<(Decl<'s>, SyntaxNode<'a>)> = Vec::new();
    for n in node.descendants() {
        let base = match n.kind() {
            k if k == PREFIX_EXPR && n.child_token(STAR).is_some() => n.first_child(),
            k if k == FIELD_EXPR && n.child_token(ARROW).is_some() => n.first_child(),
            k if k == INDEX_EXPR => n.first_child(),
            _ => None,
        };
        let Some(decl) = base.and_then(|b| scopes.decl_of(b)) else { continue };
        if out.iter().any(|(d, _)| *d == decl)
            || unevaluated_or_address(n, node)
            || crate::syntax::in_macro_use(n, |name| crate::rules::known_function(scopes, name))
        {
            continue;
        }
        out.push((decl, n));
    }
    out
}

/// Whether a node is inside `sizeof` or under an `&`, up to `top`.
fn unevaluated_or_address(node: SyntaxNode<'_>, top: SyntaxNode<'_>) -> bool {
    if node == top {
        return false;
    }
    let mut place = node;
    while let Some(parent) = place.parent() {
        // `&p->a.b` and `&p->items[i]` compute an address; whether `items` is an array
        // or a pointer that is read, the code means the address.
        let object = parent.kind() == PAREN_EXPR
            || (parent.kind() == FIELD_EXPR && parent.child_token(tx0_cpp::kind::DOT).is_some())
            || (parent.kind() == INDEX_EXPR && parent.first_child() == Some(place));
        if !object || place == top {
            break;
        }
        place = parent;
    }
    let under_amp = place != top
        && place.parent().is_some_and(|p| p.kind() == PREFIX_EXPR && p.child_token(AMP).is_some());
    under_amp
        || node.ancestors().take_while(|a| *a != top).any(|a| a.kind() == SIZEOF_EXPR)
        || top.kind() == SIZEOF_EXPR
}

/// Whether a node changes a variable or lets something else change it: assigns to it,
/// increments or decrements it, or takes its address.
pub(crate) fn changes(scopes: &Scopes<'_>, node: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    node.descendants().any(|n| {
        let target = match n.kind() {
            k if k == ASSIGN_EXPR => n.first_child(),
            k if k == POSTFIX_EXPR || k == PREFIX_EXPR => n
                .child_tokens()
                .any(|t| [PLUS2, MINUS2, AMP].contains(&t.kind()))
                .then(|| n.first_child())
                .flatten(),
            _ => None,
        };
        target.map(unparen).is_some_and(|t| refers_to(scopes, t, decl) || t.text() == decl.name.text())
    })
}

/// Whether the address of a variable is taken anywhere in a node, so that it may change
/// through a pointer.
pub(crate) fn address_taken(scopes: &Scopes<'_>, node: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    node.descendants().any(|n| {
        n.kind() == PREFIX_EXPR
            && n.child_token(AMP).is_some()
            && n.first_child().map(unparen).is_some_and(|o| refers_to(scopes, o, decl))
    })
}

/// Whether an expression may branch, so that not all of it runs: it holds `&&`, `||` or
/// a conditional expression.
pub(crate) fn branches(node: SyntaxNode<'_>) -> bool {
    node.descendants().any(|n| {
        n.kind() == CONDITIONAL_EXPR
            || (n.kind() == BINARY_EXPR && operation(n).is_some_and(|o| o.op() == AMP2 || o.op() == PIPE2))
    })
}

/// The calls of a file whose callee is a plain name, by name, so that a rule that looks
/// for a few functions does not visit every call.
#[derive(Debug, Default)]
pub(crate) struct Calls {
    by_name: Vec<(Vec<u8>, NodeId)>,
}

impl Calls {
    fn new(tree: &SyntaxTree) -> Self {
        let mut by_name: Vec<(Vec<u8>, NodeId)> = tree
            .root()
            .descendants()
            .filter(|n| n.kind() == CALL_EXPR)
            .filter_map(|n| Call::of(n).map(|c| (c.name().to_vec(), n.id())))
            .collect();
        by_name.sort();
        Self { by_name }
    }

    /// The calls of a file to any of the names, in text order.
    pub(crate) fn named<'a>(cx: &Context<'a>, names: &[&[u8]]) -> Vec<Call<'a>> {
        let calls = cx.shared(Self::new);
        let tree = cx.tree();
        let mut ids: Vec<NodeId> = Vec::new();
        for name in names {
            let start = calls.by_name.partition_point(|(n, _)| n.as_slice() < *name);
            ids.extend(calls.by_name[start..].iter().take_while(|(n, _)| n.as_slice() == *name).map(|e| e.1));
        }
        ids.sort();
        ids.into_iter().filter_map(|id| Call::of(tree.node(id))).collect()
    }

    /// The calls of a file to names that start with any of the prefixes, in text order.
    pub(crate) fn prefixed<'a>(cx: &Context<'a>, prefixes: &[&[u8]]) -> Vec<Call<'a>> {
        let calls = cx.shared(Self::new);
        let tree = cx.tree();
        let mut ids: Vec<NodeId> = Vec::new();
        for prefix in prefixes {
            let start = calls.by_name.partition_point(|(n, _)| n.as_slice() < *prefix);
            ids.extend(calls.by_name[start..].iter().take_while(|(n, _)| n.starts_with(prefix)).map(|e| e.1));
        }
        ids.sort();
        ids.dedup();
        ids.into_iter().filter_map(|id| Call::of(tree.node(id))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::constant;
    use tx0_cpp::kind::EXPR_STMT;

    fn value(expr: &str) -> Option<i128> {
        let text = format!("void f(void) {{ {expr}; }}\n");
        let tree = tx0_cpp::parse(text.as_bytes());
        let stmt = tree.root().descendants().find(|n| n.kind() == EXPR_STMT).expect("a statement");
        constant(stmt.first_child().expect("an expression"))
    }

    #[test]
    fn constants_of_literals() {
        assert_eq!(value("1 + 2 * 3"), Some(7));
        assert_eq!(value("(1 << 4) | 1"), Some(17));
        assert_eq!(value("-'a'"), Some(-97));
        assert_eq!(value("10 / 0"), None);
        assert_eq!(value("1 + n"), None);
        assert_eq!(value("1 << 70"), None);
        assert_eq!(value("3 > 2 && 0"), Some(0));
    }
}
