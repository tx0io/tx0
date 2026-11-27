//! Measures of functions and files that the maintainability rules compare with limits.

use tx0_diagnostics::Span;
use tx0_python::kind::{
    AND_KW, BINARY_EXPR, CASE_CLAUSE, COMP_FOR, COMP_IF, CONDITIONAL_EXPR, ELIF_CLAUSE, EXCEPT_CLAUSE,
    FOR_STMT, IDENT, IF_STMT, MATCH_STMT, OR_KW, TRY_STMT, WHILE_STMT, WITH_STMT,
};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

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
/// over the function's own body.
#[derive(Debug, Default)]
pub(crate) struct Functions(Vec<FunctionFacts>);

#[derive(Debug)]
pub(crate) struct FunctionFacts {
    pub(crate) def: tx0_syntax::NodeId,
    /// The cyclomatic complexity: one, plus one for each place the function's own body
    /// branches: `if`, `elif`, `for`, `while`, `except`, `case`, each `and` and `or`, each
    /// conditional expression, and each `for` and `if` of a comprehension. Nested
    /// functions and classes are measured on their own.
    pub(crate) complexity: usize,
    pub(crate) returns: usize,
    /// `return` statements with a value.
    pub(crate) value_returns: usize,
    pub(crate) generator: bool,
    /// Nesting statements three or more levels deep, in text order, with their depth.
    pub(crate) deep: Vec<(tx0_syntax::NodeId, usize)>,
}

impl Functions {
    /// The facts of every function of the file a rule is checking, measured once.
    pub(crate) fn of(cx: &Context<'_>) -> std::rc::Rc<Self> {
        cx.shared(|_| Self(cx.nodes_of(tx0_python::kind::FUNCTION_DEF).map(measure).collect()))
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &FunctionFacts> {
        self.0.iter()
    }
}

fn measure(def: SyntaxNode<'_>) -> FunctionFacts {
    use tx0_python::kind::{BLOCK, CLASS_DEF, FUNCTION_DEF, LAMBDA_EXPR, RETURN_STMT, YIELD_EXPR};
    let mut facts = FunctionFacts {
        def: def.id(),
        complexity: 1,
        returns: 0,
        value_returns: 0,
        generator: false,
        deep: Vec::new(),
    };
    let mut stack: Vec<(SyntaxNode<'_>, usize)> = def.child(BLOCK).into_iter().map(|b| (b, 0)).collect();
    while let Some((node, depth)) = stack.pop() {
        let kind = node.kind();
        facts.complexity += branches(node);
        if kind == RETURN_STMT {
            facts.returns += 1;
            facts.value_returns += usize::from(node.first_child().is_some());
        } else if kind == YIELD_EXPR {
            facts.generator = true;
        }
        let depth = if nests(kind) { depth + 1 } else { depth };
        if nests(kind) && depth >= 3 {
            facts.deep.push((node.id(), depth));
        }
        if ![FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&kind) {
            stack.extend(node.children().map(|c| (c, depth)));
        }
    }
    facts.deep.sort_unstable();
    facts
}

/// How many paths a node adds to the cyclomatic complexity.
fn branches(node: SyntaxNode<'_>) -> usize {
    match node.kind() {
        k if [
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
        .contains(&k) =>
        {
            1
        }
        k if k == BINARY_EXPR => {
            usize::from(node.child_token(AND_KW).is_some() || node.child_token(OR_KW).is_some())
        }
        _ => 0,
    }
}

/// Whether a node is a statement that nests the code in it one level deeper.
pub(crate) fn nests(kind: tx0_syntax::SyntaxKind) -> bool {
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
