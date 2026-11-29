//! Shapes of code that the maintainability rules measure: the functions of a file and
//! where they start, the lines a piece of code covers, and parameters of the rules.

use tx0_config::{Param, ParamValue};
use tx0_diagnostics::Span;
use tx0_rule::Context;
use tx0_syntax::{SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree, TokenId};
use tx0_ts::kind::{
    ARROW, ARROW_FUNCTION, ASYNC_KW, BLOCK, CONSTRUCTOR, FUNCTION_DECL, FUNCTION_EXPR, FUNCTION_KW,
    GET_ACCESSOR, METHOD, NAME, PARAM_LIST, PROPERTY, SET_ACCESSOR,
};

use crate::syntax::member_name_token;

/// Functions with a body of their own, which the metrics measure one by one.
pub(super) const MEASURED: [SyntaxKind; 7] =
    [FUNCTION_DECL, FUNCTION_EXPR, ARROW_FUNCTION, METHOD, CONSTRUCTOR, GET_ACCESSOR, SET_ACCESSOR];

/// Every function of the file that has a body, in no particular order.
pub(super) fn functions<'a>(cx: &Context<'a>) -> impl Iterator<Item = SyntaxNode<'a>> + 'a {
    let lists: Vec<_> = MEASURED.iter().map(|k| cx.nodes_of(*k)).collect();
    lists.into_iter().flatten().filter(|f| body(*f).is_some())
}

/// The body of a function: its block, or the expression of an arrow function.
pub(super) fn body(function: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if function.kind() == ARROW_FUNCTION {
        return function.children().last().filter(|b| b.kind() != PARAM_LIST && b.kind() != NAME);
    }
    function.child(BLOCK)
}

/// The token a finding about a whole function points at: its name, or for an anonymous
/// one the `function` keyword or the arrow, so that the finding stays put while the body
/// changes.
pub(super) fn head(function: SyntaxNode<'_>) -> Option<SyntaxToken<'_>> {
    if let Some(name) = function.child(NAME) {
        return name.first_token();
    }
    match function.kind() {
        k if k == ARROW_FUNCTION => function.child_token(ARROW),
        k if k == FUNCTION_EXPR || k == FUNCTION_DECL => {
            function.child_token(FUNCTION_KW).or_else(|| function.child_token(ASYNC_KW))
        }
        _ => member_name_token(function).or_else(|| function.first_token()),
    }
}

/// The span of a token.
pub(super) fn span_of(token: SyntaxToken<'_>) -> Span {
    let range = token.text_range();
    Span::new(range.start, range.end)
}

/// A name for a function in messages: its own name, the name of the variable or property
/// that holds it, or "this function".
pub(super) fn function_label(function: SyntaxNode<'_>) -> String {
    let name = function
        .child(NAME)
        .map(|n| n.text().to_vec())
        .or_else(|| {
            [METHOD, CONSTRUCTOR, GET_ACCESSOR, SET_ACCESSOR]
                .contains(&function.kind())
                .then(|| member_name_token(function).map(|t| t.text().to_vec()))
                .flatten()
        })
        .or_else(|| {
            let parent = function.parent()?;
            let holder = if parent.kind() == PROPERTY { member_name_token(parent) } else { None };
            holder
                .or_else(|| parent.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token))
                .map(|t| t.text().to_vec())
        });
    match name {
        Some(name) => format!("`{}`", String::from_utf8_lossy(&name)),
        None => "this function".to_owned(),
    }
}

/// Where the lines of a file start, to tell which line an offset is on, and which lines
/// hold code.
pub(super) struct Lines {
    starts: Vec<u32>,
    /// For each line, the number of lines before it that have a token on them.
    code_before: Vec<u32>,
}

impl Lines {
    pub(super) fn new(tree: &SyntaxTree) -> Self {
        let mut starts = vec![0];
        for (i, b) in tree.text().iter().enumerate() {
            if *b == b'\n' {
                starts.push(u32::try_from(i + 1).unwrap_or(u32::MAX));
            }
        }
        let mut code = vec![false; starts.len()];
        // Tokens come in text order, so the line of each start is found by moving forward.
        let mut line = 0;
        for token in tree.root().tokens().filter(|t| !t.text().is_empty()) {
            let range = token.text_range();
            while line + 1 < starts.len() && starts[line + 1] <= range.start {
                line += 1;
            }
            let mut last = line;
            while last + 1 < starts.len() && starts[last + 1] < range.end {
                last += 1;
            }
            code[line..=last].iter_mut().for_each(|c| *c = true);
        }
        let mut code_before = Vec::with_capacity(starts.len() + 1);
        let mut count = 0;
        for has_code in code {
            code_before.push(count);
            count += u32::from(has_code);
        }
        code_before.push(count);
        Self { starts, code_before }
    }

    /// The zero-based line of an offset.
    pub(super) fn line(&self, offset: u32) -> usize {
        self.starts.partition_point(|s| *s <= offset).saturating_sub(1)
    }

    pub(super) fn count(&self) -> usize {
        self.starts.len()
    }

    /// The start and end offsets of a line, without its line break.
    pub(super) fn range(&self, line: usize, len: usize) -> (usize, usize) {
        let start = self.starts[line] as usize;
        let end = self.starts.get(line + 1).map_or(len, |s| (*s as usize).saturating_sub(1));
        (start, end)
    }
}

/// The lines of a file as shared by every rule that asks.
pub(super) fn lines(cx: &Context<'_>) -> std::rc::Rc<Lines> {
    cx.shared(Lines::new)
}

/// The number of lines on which the node has code: lines with a token on them, so that
/// blank lines and lines with only comments do not count. Every line between the first and
/// the last token of the node that holds a token of the file holds one of the node, since
/// tokens are in text order.
pub(super) fn code_lines(lines: &Lines, node: SyntaxNode<'_>) -> usize {
    let mut tokens = node.tokens().filter(|t| !t.text().is_empty());
    let Some(first) = tokens.next() else { return 0 };
    let tree = node.tree();
    let last = node
        .token_ids()
        .rev()
        .map(|id| tree.token(TokenId(id)))
        .find(|t| !t.text().is_empty())
        .unwrap_or(first);
    let from = lines.line(first.text_range().start);
    let range = last.text_range();
    let to = lines.line(range.end.saturating_sub(1).max(range.start));
    (lines.code_before[to + 1] - lines.code_before[from]) as usize
}

/// Visits the nodes below `node` in preorder, without entering the nodes for which `skip`
/// holds; those are visited themselves but not their children. Nothing is visited if
/// `skip` holds for `node` itself.
pub(super) fn walk<'a>(
    node: SyntaxNode<'a>,
    skip: &dyn Fn(SyntaxNode<'a>) -> bool,
    visit: &mut dyn FnMut(SyntaxNode<'a>),
) {
    if skip(node) {
        return;
    }
    // Ids are in preorder and a subtree is the range up to its end: one pass over the range,
    // jumping over the inside of skipped nodes.
    let tree = node.tree();
    let end = tree.nodes()[node.id().index()].subtree_end;
    let mut id = node.id().0 + 1;
    while id < end {
        let next = tree.node(tx0_syntax::NodeId(id));
        visit(next);
        id = if skip(next) { tree.nodes()[next.id().index()].subtree_end } else { id + 1 };
    }
}

/// Whether a node is a function whose body runs on its own, which the metrics of the
/// enclosing function leave out.
pub(super) fn is_function(node: SyntaxNode<'_>) -> bool {
    MEASURED.contains(&node.kind())
}

/// An integer parameter with its default.
pub(super) fn integer_param(name: &str, default: i64, description: &str) -> Param {
    Param {
        name: name.to_owned(),
        default: ParamValue::Integer(default),
        description: description.to_owned(),
    }
}

/// A string parameter with its default.
pub(super) fn string_param(name: &str, default: &str, description: &str) -> Param {
    Param {
        name: name.to_owned(),
        default: ParamValue::String(default.to_owned()),
        description: description.to_owned(),
    }
}

/// An integer parameter as a count, with negative values read as zero.
pub(super) fn limit(cx: &Context<'_>, name: &str) -> usize {
    usize::try_from(cx.integer(name)).unwrap_or(0)
}
