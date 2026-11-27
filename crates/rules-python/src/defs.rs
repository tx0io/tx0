//! Questions about function and class definitions: decorators, parameters, and the
//! statements of a body that belong to the function itself.

use tx0_python::kind::{
    BLOCK, CALL_EXPR, CLASS_DEF, DECORATOR, DOUBLE_STAR_PARAM, EQ, EXPR_STMT, FUNCTION_DEF, IDENT,
    LAMBDA_EXPR, PARAM, PARAMETERS, SLASH, STAR, STAR_PARAM, STRING_LIT, YIELD_EXPR,
};
use tx0_syntax::{Element, SyntaxNode};

/// The decorators of a definition, without their arguments: `functools.lru_cache` for
/// `@functools.lru_cache(maxsize=None)`.
pub(crate) fn decorators(def: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> + '_ {
    def.children().filter(|c| c.kind() == DECORATOR).filter_map(|d| {
        let expr = d.first_child()?;
        Some(if expr.kind() == CALL_EXPR { expr.first_child()? } else { expr })
    })
}

/// The last name of each decorator of a definition: `property` for `@property`, `setter` for
/// `@x.setter`, `fixture` for `@pytest.fixture(scope="module")`.
pub(crate) fn decorator_names(def: SyntaxNode<'_>) -> impl Iterator<Item = &[u8]> + '_ {
    decorators(def).filter_map(crate::api::last_name)
}

/// Whether a definition has a decorator whose last name is one of `names`.
pub(crate) fn decorated_with(def: SyntaxNode<'_>, names: &[&str]) -> bool {
    decorator_names(def).any(|n| names.iter().any(|name| name.as_bytes() == n))
}

/// The class whose body holds a statement directly.
pub(crate) fn enclosing_class(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    stmt.parent().filter(|b| b.kind() == BLOCK)?.parent().filter(|c| c.kind() == CLASS_DEF)
}

/// The class a function is defined in directly, if it is a method.
pub(crate) fn class_of(def: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if def.kind() != FUNCTION_DEF {
        return None;
    }
    enclosing_class(def)
}

/// The name a `def` or `class` statement defines.
pub(crate) fn name(def: SyntaxNode<'_>) -> Option<&[u8]> {
    def.child_token(IDENT).map(tx0_syntax::SyntaxToken::text)
}

/// The parameters of a function, as the signature lists them.
#[derive(Debug, Default)]
pub(crate) struct Params<'a> {
    /// Parameters that can be passed by position, in order: positional-only and ordinary.
    pub(crate) positional: Vec<SyntaxNode<'a>>,
    /// How many of the positional parameters have defaults.
    pub(crate) defaults: usize,
    /// Parameters after `*` or `*args`, which are passed by keyword only.
    pub(crate) keyword_only: Vec<SyntaxNode<'a>>,
    pub(crate) star: Option<SyntaxNode<'a>>,
    pub(crate) double_star: Option<SyntaxNode<'a>>,
}

impl<'a> Params<'a> {
    /// The parameters of a `FUNCTION_DEF` or `LAMBDA_EXPR`.
    pub(crate) fn of(def: SyntaxNode<'a>) -> Option<Self> {
        let list = def.child(PARAMETERS);
        if list.is_none() && def.kind() == LAMBDA_EXPR {
            return Some(Self::default());
        }
        let mut params = Self::default();
        let mut keyword_only = false;
        for element in list?.elements() {
            match element {
                Element::Token(t) if t.kind() == STAR => keyword_only = true,
                Element::Token(t) if t.kind() == SLASH => {}
                Element::Node(n) if n.kind() == PARAM => {
                    if keyword_only {
                        params.keyword_only.push(n);
                    } else {
                        params.defaults += usize::from(has_default(n));
                        params.positional.push(n);
                    }
                }
                Element::Node(n) if n.kind() == STAR_PARAM => {
                    params.star = Some(n);
                    keyword_only = true;
                }
                Element::Node(n) if n.kind() == DOUBLE_STAR_PARAM => params.double_star = Some(n),
                _ => {}
            }
        }
        Some(params)
    }
}

/// Whether a parameter has a default value.
pub(crate) fn has_default(param: SyntaxNode<'_>) -> bool {
    param.child_token(EQ).is_some()
}

/// The statements of a function's body, without a leading docstring.
pub(crate) fn body(def: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let Some(block) = def.child(BLOCK) else { return Vec::new() };
    let mut statements: Vec<SyntaxNode<'_>> = block.children().collect();
    if statements.first().is_some_and(|s| is_docstring(*s)) {
        statements.remove(0);
    }
    statements
}

/// Whether a statement is a string literal on its own, as a docstring is.
pub(crate) fn is_docstring(stmt: SyntaxNode<'_>) -> bool {
    stmt.kind() == EXPR_STMT && stmt.first_child().is_some_and(|e| e.kind() == STRING_LIT)
}

/// The nodes of a function's body that run as part of it, not as part of a function,
/// class or lambda nested in it, in text order.
pub(crate) fn own_nodes(def: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> + '_ {
    def.child(BLOCK).into_iter().flat_map(|block| {
        std::iter::once(block).chain(nodes_within(block, &[FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR]))
    })
}

/// The nodes below `node` in text order, where nodes of the kinds in `stop` are given but
/// not entered.
pub(crate) fn nodes_within<'a>(
    node: SyntaxNode<'a>,
    stop: &'a [tx0_syntax::SyntaxKind],
) -> impl Iterator<Item = SyntaxNode<'a>> + 'a {
    let tree = node.tree();
    let end = tree.nodes()[node.id().index()].subtree_end;
    let mut next = node.id().0 + 1;
    std::iter::from_fn(move || {
        if next >= end {
            return None;
        }
        let current = tree.node(tx0_syntax::NodeId(next));
        next = if stop.contains(&current.kind()) {
            tree.nodes()[current.id().index()].subtree_end
        } else {
            next + 1
        };
        Some(current)
    })
}

/// Whether a function is a generator: its own body has a `yield`.
pub(crate) fn is_generator(def: SyntaxNode<'_>) -> bool {
    own_nodes(def).any(|n| n.kind() == YIELD_EXPR)
}
