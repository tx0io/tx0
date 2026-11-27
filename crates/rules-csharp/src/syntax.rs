//! Questions about C# syntax that several rules ask.

use tx0_csharp::kind::{
    ACCESSOR, ACCESSOR_LIST, ANONYMOUS_METHOD, ARG, ARG_LIST, ARROW_BODY, ASSIGN_EXPR, ATTRIBUTE,
    ATTRIBUTE_LIST, AWAIT_EXPR, BINARY_EXPR, BLOCK, CATCH_CLAUSE, CLASS_DECL, CONDITIONAL_ACCESS,
    CONSTRUCTOR_DECL, CONVERSION_DECL, DESTRUCTOR_DECL, DO_STMT, ELEMENT_ACCESS, FOR_STMT, FOREACH_STMT,
    IDENT, IMPLICIT_OBJECT_CREATION, INDEXER_DECL, INTERFACE_DECL, INVOCATION_EXPR, LAMBDA_EXPR, LITERAL,
    LOCAL_FUNCTION, MEMBER_ACCESS, METHOD_DECL, MINUS2, MODIFIERS, NAME, NAME_REF, NAMED_TYPE,
    OBJECT_CREATION, OPERATOR_DECL, PAREN_EXPR, PLUS2, POSTFIX_EXPR, PREFIX_EXPR, PROPERTY_DECL, RECORD_DECL,
    STRING_LITERAL, STRUCT_DECL, THIS_EXPR, TYPE_ARGS, TYPE_BODY, WHILE_STMT,
};
use tx0_rule::{Context, Report};
use tx0_syntax::{Element, SyntaxKind, SyntaxNode, SyntaxToken};

/// Statements that repeat their body.
pub(crate) const LOOPS: [SyntaxKind; 4] = [FOR_STMT, FOREACH_STMT, WHILE_STMT, DO_STMT];

/// Declarations of types.
pub(crate) const TYPE_DECLS: [SyntaxKind; 4] = [CLASS_DECL, STRUCT_DECL, RECORD_DECL, INTERFACE_DECL];

/// Nodes whose body runs apart from the code around them.
pub(crate) const BODIES: [SyntaxKind; 11] = [
    METHOD_DECL,
    CONSTRUCTOR_DECL,
    DESTRUCTOR_DECL,
    OPERATOR_DECL,
    CONVERSION_DECL,
    ACCESSOR,
    PROPERTY_DECL,
    INDEXER_DECL,
    LOCAL_FUNCTION,
    LAMBDA_EXPR,
    ANONYMOUS_METHOD,
];

/// Starts a finding at one token, named after the declarations around `node`. A finding on a
/// keyword keeps its identity when comments or code inside the statement change.
pub(crate) fn report_token<'c, 'a>(
    cx: &'c mut Context<'a>,
    token: SyntaxToken<'_>,
    node: SyntaxNode<'_>,
    message: impl Into<String>,
) -> Report<'c, 'a> {
    let range = token.text_range();
    cx.report_span(tx0_diagnostics::Span::new(range.start, range.end), crate::symbol(node), message)
}

/// Whether a node is inside the arguments of an assertion, such as `Debug.Assert`, where
/// code states what is known rather than what it tests.
pub(crate) fn asserted(node: SyntaxNode<'_>) -> bool {
    node.ancestors().take_while(|a| !BODIES.contains(&a.kind())).filter_map(Call::of).any(|call| {
        let name = call.name.text();
        name.starts_with(b"Assert")
            || name.starts_with(b"Debug")
            || name == b"Fail"
            || name == b"Requires"
            || call.receiver.is_some_and(|r| r.text().ends_with(b"Assert") || r.text().ends_with(b"Debug"))
    })
}

/// Whether two nodes consist of the same tokens, ignoring whitespace and comments.
pub(crate) fn same_tokens(a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
    fn significant(n: SyntaxNode<'_>) -> impl Iterator<Item = (SyntaxKind, &[u8])> {
        n.tokens().filter(|t| !t.text().is_empty()).map(|t| (t.kind(), t.text()))
    }
    significant(a).eq(significant(b))
}

/// Whether evaluating the expression twice may give two different values or have effects.
pub(crate) fn may_vary(expr: SyntaxNode<'_>) -> bool {
    expr.descendants().any(|n| {
        let kind = n.kind();
        [INVOCATION_EXPR, OBJECT_CREATION, IMPLICIT_OBJECT_CREATION, ASSIGN_EXPR, LAMBDA_EXPR, AWAIT_EXPR]
            .contains(&kind)
            || ((kind == PREFIX_EXPR || kind == POSTFIX_EXPR)
                && n.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2))
    })
}

/// Whether the expression reads a name or `this`, as opposed to being made of constants.
pub(crate) fn has_name(expr: SyntaxNode<'_>) -> bool {
    expr.descendants().any(|n| n.kind() == NAME_REF || n.kind() == THIS_EXPR)
}

/// The node without enclosing parentheses.
pub(crate) fn unparen(mut node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    while node.kind() == PAREN_EXPR {
        match node.first_child() {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// The source text of a node on one line, for messages.
pub(crate) fn one_line(cx: &Context<'_>, node: SyntaxNode<'_>) -> String {
    let text = cx.text_of(node).split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > 60 { format!("{}...", text.chars().take(57).collect::<String>()) } else { text }
}

/// The text of a node as a string.
pub(crate) fn text(node: SyntaxNode<'_>) -> String {
    String::from_utf8_lossy(node.text()).into_owned()
}

/// A binary expression or an assignment, taken apart. The operator can be several adjacent
/// tokens, as `>` `>` `=` for `>>=`, and is given as its text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Operation<'a> {
    pub(crate) left: SyntaxNode<'a>,
    pub(crate) operator: &'a str,
    pub(crate) right: SyntaxNode<'a>,
}

/// The parts of a `BINARY_EXPR` or `ASSIGN_EXPR`.
pub(crate) fn operation(expr: SyntaxNode<'_>) -> Option<Operation<'_>> {
    if expr.kind() != BINARY_EXPR && expr.kind() != ASSIGN_EXPR {
        return None;
    }
    let mut elements = expr.elements();
    let left = elements.next()?.into_node()?;
    let first = elements.next()?.into_token()?;
    let mut last = first;
    let right = loop {
        match elements.next()? {
            Element::Token(token) => last = token,
            Element::Node(node) => break node,
        }
    };
    if elements.next().is_some() {
        return None;
    }
    let range = first.text_range().start as usize..last.text_range().end as usize;
    let operator = std::str::from_utf8(expr.tree().text().get(range)?).ok()?;
    Some(Operation { left, operator, right })
}

/// An invocation, taken apart.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Call<'a> {
    /// The whole invocation.
    pub(crate) node: SyntaxNode<'a>,
    /// The expression before the dot, if any.
    pub(crate) receiver: Option<SyntaxNode<'a>>,
    /// The method's name.
    pub(crate) name: SyntaxToken<'a>,
    pub(crate) args: SyntaxNode<'a>,
}

impl<'a> Call<'a> {
    /// The parts of an `INVOCATION_EXPR` whose callee is a name or a member access.
    pub(crate) fn of(call: SyntaxNode<'a>) -> Option<Self> {
        if call.kind() != INVOCATION_EXPR {
            return None;
        }
        let callee = call.first_child()?;
        let args = call.child(ARG_LIST)?;
        let (receiver, name) = match callee.kind() {
            k if k == NAME_REF => (None, callee.child_token(IDENT)?),
            k if k == MEMBER_ACCESS || k == CONDITIONAL_ACCESS => (
                callee.first_child().filter(|c| c.kind() != TYPE_ARGS),
                callee.child_tokens().filter(|t| t.kind() == IDENT).last()?,
            ),
            _ => return None,
        };
        Some(Self { node: call, receiver, name, args })
    }

    pub(crate) fn named(&self, name: &str) -> bool {
        self.name.text() == name.as_bytes()
    }

    /// The expressions of the arguments, in order, without names and `ref` or `out`.
    pub(crate) fn arguments(&self) -> impl Iterator<Item = SyntaxNode<'a>> + 'a {
        self.args.children().filter(|a| a.kind() == ARG).filter_map(tx0_syntax::SyntaxNode::first_child)
    }

    pub(crate) fn arg_count(&self) -> usize {
        self.args.children().filter(|a| a.kind() == ARG).count()
    }

    /// The receiver's text, when it is a plain name, such as `Math` or `string`.
    pub(crate) fn receiver_is(&self, names: &[&str]) -> bool {
        self.receiver.is_some_and(|r| names.iter().any(|n| r.text() == n.as_bytes()))
    }
}

/// The invocations in a file whose method has one of the given names.
pub(crate) fn calls_named<'a>(cx: &Context<'a>, names: &'a [&'a str]) -> impl Iterator<Item = Call<'a>> + 'a {
    cx.nodes_of(INVOCATION_EXPR).filter_map(Call::of).filter(move |c| names.iter().any(|n| c.named(n)))
}

/// Whether a node is part of a statement the parser had to recover around.
pub(crate) fn recovered(node: SyntaxNode<'_>) -> bool {
    node.descendants().any(|n| n.kind() == SyntaxKind::ERROR)
        || node.next_sibling().is_some_and(|n| n.kind() == SyntaxKind::ERROR)
}

/// The modifier tokens of a declaration, attributes left out.
pub(crate) fn modifiers(decl: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxToken<'_>> {
    decl.child(MODIFIERS).into_iter().flat_map(SyntaxNode::child_tokens)
}

/// Whether a declaration has the given modifier, a keyword kind or the text of a
/// contextual one such as `async`.
pub(crate) fn has_modifier(decl: SyntaxNode<'_>, keyword: SyntaxKind) -> bool {
    modifiers(decl).any(|t| t.kind() == keyword)
}

pub(crate) fn has_word_modifier(decl: SyntaxNode<'_>, word: &str) -> bool {
    modifiers(decl).any(|t| t.kind() == IDENT && t.text() == word.as_bytes())
}

/// The simple names of the attributes of a declaration, without the `Attribute` suffix:
/// `Obsolete` for `[System.ObsoleteAttribute]`.
pub(crate) fn attributes(decl: SyntaxNode<'_>) -> Vec<String> {
    decl.child(MODIFIERS)
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|l| l.kind() == ATTRIBUTE_LIST)
        .flat_map(SyntaxNode::children)
        .filter(|a| a.kind() == ATTRIBUTE)
        .filter_map(|a| a.child(NAMED_TYPE))
        .filter_map(|t| t.child_tokens().filter(|t| t.kind() == IDENT).last())
        .map(|t| {
            let name = String::from_utf8_lossy(t.text()).into_owned();
            name.strip_suffix("Attribute").map_or(name.clone(), str::to_owned)
        })
        .collect()
}

/// Whether a member, or a type around it, is marked `[Intrinsic]`: the runtime replaces its
/// body, which is often written as a call of itself.
pub(crate) fn intrinsic(decl: SyntaxNode<'_>) -> bool {
    let accessors = decl.child(ACCESSOR_LIST).into_iter().flat_map(SyntaxNode::children);
    std::iter::once(decl).chain(decl.ancestors()).chain(accessors).any(|d| has_attribute(d, "Intrinsic"))
}

pub(crate) fn has_attribute(decl: SyntaxNode<'_>, name: &str) -> bool {
    attributes(decl).iter().any(|a| a == name)
}

/// The declared name of a declaration with a `NAME` child.
pub(crate) fn name(decl: SyntaxNode<'_>) -> Option<&[u8]> {
    decl.child(NAME).map(SyntaxNode::text)
}

/// The declared name as a string, for messages.
pub(crate) fn name_text(decl: SyntaxNode<'_>) -> String {
    name(decl).map_or(String::new(), |n| String::from_utf8_lossy(n).into_owned())
}

/// The innermost member, local function, lambda or accessor around a node.
pub(crate) fn enclosing_body(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|a| BODIES.contains(&a.kind()))
}

/// The type declaration around a node.
pub(crate) fn enclosing_type(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|a| TYPE_DECLS.contains(&a.kind()))
}

/// The members of a type declaration.
pub(crate) fn members(ty: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    ty.child(TYPE_BODY).into_iter().flat_map(SyntaxNode::children)
}

/// The body of a member: its block, or the expression of its expression body.
pub(crate) fn body(decl: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    decl.child(BLOCK).or_else(|| decl.child(ARROW_BODY).and_then(tx0_syntax::SyntaxNode::first_child))
}

/// Whether a node is inside a loop within the same body.
pub(crate) fn in_loop(node: SyntaxNode<'_>) -> bool {
    node.ancestors().take_while(|a| !BODIES.contains(&a.kind())).any(|a| LOOPS.contains(&a.kind()))
}

/// Whether a node is inside a `catch` clause within the same body.
pub(crate) fn in_catch(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().take_while(|a| !BODIES.contains(&a.kind())).find(|a| a.kind() == CATCH_CLAUSE)
}

/// The value of a regular or verbatim string literal, if it has no escapes other than
/// simple ones; `None` for raw strings with indentation and anything unusual.
pub(crate) fn string_value(literal: SyntaxNode<'_>) -> Option<String> {
    let token = if literal.kind() == LITERAL { literal.first_token()? } else { return None };
    if token.kind() != STRING_LITERAL {
        return None;
    }
    let text = std::str::from_utf8(token.text()).ok()?;
    let text = text.strip_suffix("u8").or_else(|| text.strip_suffix("U8")).unwrap_or(text);
    if let Some(body) = text.strip_prefix("@\"").and_then(|t| t.strip_suffix('"')) {
        return Some(body.replace("\"\"", "\""));
    }
    if text.starts_with("\"\"\"") {
        let quotes = text.bytes().take_while(|&b| b == b'"').count();
        let body = text.get(quotes..text.len().checked_sub(quotes)?)?;
        return (!body.contains('\n')).then(|| body.to_owned());
    }
    let body = text.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            '0' => out.push('\0'),
            '\\' => out.push('\\'),
            '"' => out.push('"'),
            '\'' => out.push('\''),
            _ => return None,
        }
    }
    Some(out)
}

/// Whether a literal is a string literal.
pub(crate) fn is_string_literal(node: SyntaxNode<'_>) -> bool {
    node.kind() == LITERAL && node.first_token().is_some_and(|t| t.kind() == STRING_LITERAL)
}

/// Lines of code of a node: lines with at least one of its tokens.
pub(crate) fn code_lines(text: &str, node: SyntaxNode<'_>) -> usize {
    let text = text.as_bytes();
    let mut lines = 0;
    let mut previous_end: Option<usize> = None;
    for token in node.tokens().filter(|t| !t.text().is_empty()) {
        let range = token.text_range();
        let (start, end) = (range.start as usize, range.end as usize);
        match previous_end {
            None => lines = 1,
            Some(at) if text.get(at..start).is_some_and(|gap| gap.contains(&b'\n')) => lines += 1,
            Some(_) => {}
        }
        previous_end = Some(end);
    }
    lines
}

/// Whether a node is an element access, invocation or member access chain rooted in plain
/// names, `this` and member accesses only, like `a.b.c` or `this.items`.
pub(crate) fn plain_path(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        k if k == NAME_REF => expr.child(TYPE_ARGS).is_none(),
        k if k == THIS_EXPR => true,
        k if k == MEMBER_ACCESS => expr.first_child().is_some_and(plain_path),
        k if k == ELEMENT_ACCESS => false,
        _ => false,
    }
}
