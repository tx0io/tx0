//! What the maintainability metrics share: the functions they measure and how lines and
//! branches are counted.

use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::{SyntaxNode, TokenId};

use crate::syntax::{CLASSES, FUNCTIONS};

/// The functions, methods and closures of a file with a name to report them by and the
/// node to report at.
pub(crate) fn functions<'a>(cx: &Context<'a>) -> Vec<(SyntaxNode<'a>, String, SyntaxNode<'a>)> {
    let mut out = Vec::new();
    for kind in [FUNCTION_DECL, METHOD_DECL, CLOSURE, ARROW_FN] {
        for node in cx.nodes_of(kind) {
            let (name, at) = match node.child(NAME) {
                Some(n) => (format!("`{}`", String::from_utf8_lossy(n.text())), n),
                None if kind == ARROW_FN => {
                    ("this arrow function".to_owned(), node.child(PARAM_LIST).unwrap_or(node))
                }
                None => ("this closure".to_owned(), node.child(PARAM_LIST).unwrap_or(node)),
            };
            out.push((node, name, at));
        }
    }
    out.sort_by_key(|(n, _, _)| n.id());
    out
}

/// The number of lines that hold code in a node: lines on which a token starts or that a
/// token, such as a heredoc, spans.
pub(crate) fn code_lines(cx: &Context<'_>, node: SyntaxNode<'_>) -> usize {
    let text = cx.text().as_bytes();
    let tree = cx.tree();
    let mut lines = 0;
    let mut line = 0usize;
    let mut last_counted: Option<usize> = None;
    let mut pos: Option<usize> = None;
    for id in node.token_ids() {
        let token = tree.token(TokenId(id));
        let range = token.text_range();
        let (start, end) = (range.start as usize, range.end as usize);
        if start == end {
            continue;
        }
        if let Some(p) = pos {
            line += newlines(&text[p..start]);
        }
        if last_counted != Some(line) {
            lines += 1;
        }
        let spanned = newlines(&text[start..end]);
        lines += spanned;
        line += spanned;
        last_counted = Some(line);
        pos = Some(end);
    }
    lines
}

fn newlines(text: &[u8]) -> usize {
    text.split(|&b| b == b'\n').count() - 1
}

/// Whether `node` belongs to `function` and not to a function or class nested in it.
pub(crate) fn owned_by(node: SyntaxNode<'_>, function: SyntaxNode<'_>) -> bool {
    node.ancestors()
        .find(|a| FUNCTIONS.contains(&a.kind()) || CLASSES.contains(&a.kind()))
        .is_some_and(|a| a == function)
}

/// The nodes of a function's body that belong to it, without nested functions and
/// classes.
pub(crate) fn own_nodes(function: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    // Node ids are in preorder, and a subtree is the range up to its end: one pass over the
    // range, jumping over nested functions and classes.
    let tree = function.tree();
    let end = tree.nodes()[function.id().index()].subtree_end;
    let mut out = Vec::new();
    let mut next = function.id().0 + 1;
    while next < end {
        let node = tree.node(tx0_syntax::NodeId(next));
        if FUNCTIONS.contains(&node.kind()) || CLASSES.contains(&node.kind()) {
            next = tree.nodes()[node.id().index()].subtree_end;
            continue;
        }
        out.push(node);
        next += 1;
    }
    out
}
