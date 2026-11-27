//! Measures of code size and shape that the maintainability rules compare with limits.
//!
//! A function's own code is its body without the functions and classes defined in it,
//! which are measured on their own. Lambdas and comprehensions are part of the function
//! that holds them.

use tx0_diagnostics::Span;
use tx0_python::kind::{
    AND_KW, BINARY_EXPR, BLOCK, CASE_CLAUSE, CLASS_DEF, COMP_FOR, COMP_IF, CONDITIONAL_EXPR, DICT_COMP,
    ELIF_CLAUSE, ELSE_CLAUSE, EXCEPT_CLAUSE, EXPR_STMT, FOR_STMT, FUNCTION_DEF, GENERATOR_EXPR, IDENT,
    IF_STMT, LAMBDA_EXPR, LIST_COMP, MATCH_STMT, MODULE, OR_KW, RETURN_STMT, SET_COMP, STRING_LIT, TRY_STMT,
    WHILE_STMT, WITH_STMT, YIELD_EXPR,
};
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxKind, SyntaxNode};

/// The span of a definition's name, where findings about the whole definition go, so that
/// edits inside the body do not change their identity.
pub(crate) fn name_span(def: SyntaxNode<'_>) -> Span {
    let range = def.child_token(IDENT).map_or_else(|| def.text_range(), tx0_syntax::SyntaxToken::text_range);
    Span::new(range.start, range.end)
}

/// The name of a definition, for messages.
pub(crate) fn name_of(def: SyntaxNode<'_>) -> String {
    String::from_utf8_lossy(crate::defs::name(def).unwrap_or(b"")).into_owned()
}

/// What the maintainability rules measure in each function of a file, found in one walk
/// over the function's own code.
#[derive(Debug, Default)]
pub(crate) struct Functions(Vec<FunctionFacts>);

#[derive(Debug)]
pub(crate) struct FunctionFacts {
    pub(crate) def: NodeId,
    /// The cyclomatic complexity, as [`cyclomatic`] counts it.
    pub(crate) complexity: u32,
    pub(crate) returns: usize,
    /// `return` statements with a value.
    pub(crate) value_returns: usize,
    pub(crate) generator: bool,
    /// Nesting statements three or more levels deep, in text order, with their depth.
    pub(crate) deep: Vec<(NodeId, usize)>,
}

impl Functions {
    /// The facts of every function of the file a rule is checking, measured once.
    pub(crate) fn of(cx: &Context<'_>) -> std::rc::Rc<Self> {
        cx.shared(|_| Self(cx.nodes_of(FUNCTION_DEF).map(measure).collect()))
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &FunctionFacts> {
        self.0.iter()
    }
}

fn measure(def: SyntaxNode<'_>) -> FunctionFacts {
    let mut facts = FunctionFacts {
        def: def.id(),
        complexity: 1,
        returns: 0,
        value_returns: 0,
        generator: false,
        deep: Vec::new(),
    };
    let mut stack: Vec<(SyntaxNode<'_>, usize, bool)> =
        def.child(BLOCK).into_iter().map(|b| (b, 0, false)).collect();
    while let Some((node, depth, in_lambda)) = stack.pop() {
        let kind = node.kind();
        facts.complexity += decisions(node);
        if kind == RETURN_STMT {
            facts.returns += 1;
            facts.value_returns += usize::from(node.first_child().is_some());
        } else if kind == YIELD_EXPR && !in_lambda {
            facts.generator = true;
        }
        let depth = if nests(kind) { depth + 1 } else { depth };
        if nests(kind) && depth >= 3 {
            facts.deep.push((node.id(), depth));
        }
        if kind != FUNCTION_DEF && kind != CLASS_DEF {
            let in_lambda = in_lambda || kind == LAMBDA_EXPR;
            stack.extend(node.children().map(|c| (c, depth, in_lambda)));
        }
    }
    facts.deep.sort_unstable();
    facts
}

/// Whether a node is a statement that nests the code in it one level deeper.
pub(crate) fn nests(kind: SyntaxKind) -> bool {
    [IF_STMT, FOR_STMT, WHILE_STMT, TRY_STMT, WITH_STMT, MATCH_STMT].contains(&kind)
}

/// The number of lines of a node that hold code, not counting blank lines and lines
/// with only comments.
pub(crate) fn code_lines(cx: &Context<'_>, node: SyntaxNode<'_>) -> usize {
    let text = cx.text().as_bytes();
    let mut lines = 0;
    let mut previous: Option<usize> = None;
    for token in node.tokens() {
        if token.text().is_empty() {
            continue;
        }
        let start = token.text_range().start as usize;
        let new_line =
            previous.is_none_or(|p| text.get(p..start).is_some_and(|between| between.contains(&b'\n')));
        lines += usize::from(new_line);
        previous = Some(start);
    }
    lines
}

/// The nodes below `node` in preorder, without the subtrees of functions and classes
/// defined inside it.
pub(crate) fn own_nodes(node: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> + '_ {
    let tree = node.tree();
    let end = tree.nodes()[node.id().index()].subtree_end;
    let mut next = node.id().0 + 1;
    std::iter::from_fn(move || {
        if next >= end {
            return None;
        }
        let current = tree.node(NodeId(next));
        next = if current.kind() == FUNCTION_DEF || current.kind() == CLASS_DEF {
            tree.nodes()[current.id().index()].subtree_end
        } else {
            next + 1
        };
        Some(current)
    })
}

/// The cyclomatic complexity of a function: the decision points of its own code, plus one.
pub(crate) fn cyclomatic(function: SyntaxNode<'_>) -> u32 {
    1 + own_nodes(function).map(decisions).sum::<u32>()
}

/// The decision points a single node adds to the cyclomatic complexity: one for each `if`,
/// `elif`, `for`, `while`, `except`, `case`, conditional expression, comprehension `for`
/// and `if`, and one for each `and` and `or`.
pub(crate) fn decisions(node: SyntaxNode<'_>) -> u32 {
    let kind = node.kind();
    if [
        IF_STMT,
        ELIF_CLAUSE,
        FOR_STMT,
        WHILE_STMT,
        EXCEPT_CLAUSE,
        CASE_CLAUSE,
        CONDITIONAL_EXPR,
        COMP_FOR,
        COMP_IF,
    ]
    .contains(&kind)
    {
        1
    } else if kind == BINARY_EXPR {
        boolean_operators(node)
    } else {
        0
    }
}

/// The nesting-weighted complexity of a function's own code. Each `if`, `for`, `while`,
/// `except`, `match`, conditional expression and comprehension adds one plus the number of
/// such structures, lambdas included, that enclose it inside the function; `elif` and
/// `else` add one; a chain of the same boolean operator adds one.
pub(crate) fn weighted(function: SyntaxNode<'_>) -> u32 {
    let mut total = 0;
    for node in own_nodes(function) {
        let kind = node.kind();
        if [IF_STMT, FOR_STMT, WHILE_STMT, EXCEPT_CLAUSE, MATCH_STMT, CONDITIONAL_EXPR].contains(&kind)
            || is_comprehension_head(node)
        {
            total += 1 + weight_depth(node, function);
        } else if kind == ELIF_CLAUSE
            || (kind == ELSE_CLAUSE && node.parent().is_some_and(|p| p.kind() == IF_STMT))
        {
            total += 1;
        } else if kind == BINARY_EXPR {
            total += boolean_chain(node);
        }
    }
    total
}

fn is_comprehension_head(node: SyntaxNode<'_>) -> bool {
    node.kind() == COMP_FOR
        && node.parent().and_then(|p| p.children().find(|c| c.kind() == COMP_FOR)) == Some(node)
}

/// How many structures that [`weighted`] counts, and lambdas, enclose `node` inside
/// `function`.
fn weight_depth(node: SyntaxNode<'_>, function: SyntaxNode<'_>) -> u32 {
    let nesting = [
        IF_STMT,
        FOR_STMT,
        WHILE_STMT,
        MATCH_STMT,
        EXCEPT_CLAUSE,
        CONDITIONAL_EXPR,
        LAMBDA_EXPR,
        LIST_COMP,
        SET_COMP,
        DICT_COMP,
        GENERATOR_EXPR,
    ];
    let count =
        node.ancestors().take_while(|a| *a != function).filter(|a| nesting.contains(&a.kind())).count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// One for a boolean expression that starts a chain of `and` or of `or`, and is not the
/// continuation of a chain of the same operator.
fn boolean_chain(node: SyntaxNode<'_>) -> u32 {
    let Some(op) = boolean_op(node) else { return 0 };
    u32::from(node.parent().and_then(boolean_op) != Some(op))
}

/// The number of `and` and `or` operators directly in an expression, which holds several
/// when it chains the same operator.
pub(crate) fn boolean_operators(node: SyntaxNode<'_>) -> u32 {
    let count = node.child_tokens().filter(|t| t.kind() == AND_KW || t.kind() == OR_KW).count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// `AND_KW` or `OR_KW` for a boolean expression.
pub(crate) fn boolean_op(node: SyntaxNode<'_>) -> Option<SyntaxKind> {
    if node.kind() != BINARY_EXPR {
        return None;
    }
    node.child_tokens().map(tx0_syntax::SyntaxToken::kind).find(|k| *k == AND_KW || *k == OR_KW)
}

/// The docstring of a module, class or function: a string literal as its first statement.
pub(crate) fn docstring(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let body = if node.kind() == MODULE { node } else { node.child(BLOCK)? };
    let first = body.first_child()?;
    let expr = first.first_child().filter(|_| first.kind() == EXPR_STMT)?;
    (expr.kind() == STRING_LIT && expr.first_child().is_none()).then_some(expr)
}
