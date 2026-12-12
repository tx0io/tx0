//! Questions about C# syntax that several rules ask.

use tx0_csharp::kind::{
    ACCESSOR, ACCESSOR_LIST, AMP, ANONYMOUS_METHOD, ARG, ARG_LIST, ARROW_BODY, ASSIGN_EXPR, ATTRIBUTE,
    ATTRIBUTE_LIST, AWAIT_EXPR, BINARY_EXPR, BLOCK, CASE_LABEL, CATCH_CLAUSE, CATCH_DECL, CLASS_DECL,
    CONDITIONAL_ACCESS, CONSTRUCTOR_DECL, CONVERSION_DECL, DEFAULT_LABEL, DESTRUCTOR_DECL, DO_STMT,
    ELEMENT_ACCESS, FALSE_KW, FOR_STMT, FOREACH_STMT, IDENT, IF_STMT, IMPLICIT_OBJECT_CREATION, IN_KW,
    INDEXER_DECL, INT_LITERAL, INTERFACE_DECL, INVOCATION_EXPR, LAMBDA_EXPR, LITERAL, LOCAL_DECL,
    LOCAL_FUNCTION, MEMBER_ACCESS, METHOD_DECL, MINUS, MINUS2, MODIFIERS, NAME, NAME_REF, NAMED_TYPE,
    NULL_KW, OBJECT_CREATION, OPERATOR_DECL, OUT_KW, PARAM, PAREN_EXPR, PLUS2, POSTFIX_EXPR, PREFIX_EXPR,
    PROPERTY_DECL, RECORD_DECL, REF_KW, SEMICOLON, STRING_LITERAL, STRUCT_DECL, THIS_EXPR, TRUE_KW, TRY_STMT,
    TUPLE_EXPR, TYPE_ARGS, TYPE_BODY, USING_DIRECTIVE, VAR_DECLARATOR, WHILE_STMT,
};
use tx0_rule::{Context, Report};
use tx0_syntax::{Element, SyntaxKind, SyntaxNode, SyntaxToken, shape};

pub(crate) use tx0_syntax::shape::snippet;

pub(crate) use tx0_syntax::shape::same_tokens;

/// An expression without the parentheses around it.
pub(crate) fn unparen(node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    shape::innermost(node, PAREN_EXPR)
}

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

/// The invocations of a file by the name of their method, sorted by name and then by
/// position, built once per file for [`calls_named`].
struct CallIndex(Vec<(Vec<u8>, u32)>);

/// The name of the method an invocation calls, as [`Call::of`] finds it.
fn called_name(call: SyntaxNode<'_>) -> Option<&[u8]> {
    let callee = call.first_child()?;
    let kind = callee.kind();
    let token = if kind == NAME_REF {
        callee.child_token(IDENT)?
    } else if kind == MEMBER_ACCESS || kind == CONDITIONAL_ACCESS {
        callee.child_tokens().filter(|t| t.kind() == IDENT).last()?
    } else {
        return None;
    };
    Some(token.text())
}

/// The invocations in a file whose method has one of the given names, in text order.
pub(crate) fn calls_named<'a>(cx: &Context<'a>, names: &[&str]) -> impl Iterator<Item = Call<'a>> + 'a {
    let index = cx.shared(|tree| {
        let mut calls: Vec<(Vec<u8>, u32)> = tree
            .root()
            .descendants()
            .filter(|n| n.kind() == INVOCATION_EXPR)
            .filter_map(|n| called_name(n).map(|name| (name.to_vec(), n.id().0)))
            .collect();
        calls.sort_unstable();
        CallIndex(calls)
    });
    let mut ids: Vec<u32> = Vec::new();
    for name in names {
        let name = name.as_bytes();
        let start = index.0.partition_point(|(n, _)| n.as_slice() < name);
        ids.extend(index.0[start..].iter().take_while(|(n, _)| n.as_slice() == name).map(|(_, id)| *id));
    }
    ids.sort_unstable();
    let tree = cx.tree();
    ids.into_iter().filter_map(move |id| Call::of(tree.node(tx0_syntax::NodeId(id))))
}

/// Whether a node is part of a statement the parser had to recover around.
pub(crate) fn recovered(node: SyntaxNode<'_>) -> bool {
    node.has_error() || node.next_sibling().is_some_and(|n| n.kind() == SyntaxKind::ERROR)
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

/// For every node of a tree, by node id, whether it is a block in the protected part of a
/// `try` within the same body, or in such a block.
pub(crate) fn tried_blocks(tree: &tx0_syntax::SyntaxTree) -> Vec<bool> {
    tx0_syntax::shape::inherited(tree, false, |node, &above| {
        let Some(parent) = node.parent() else { return false };
        (node.kind() == BLOCK && parent.kind() == TRY_STMT) || (!BODIES.contains(&parent.kind()) && above)
    })
}

/// The innermost member, local function, lambda or accessor around a node.
pub(crate) fn enclosing_body(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    tx0_syntax::shape::nearest(node, &BODIES)
}

/// The type declaration around a node.
pub(crate) fn enclosing_type(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    tx0_syntax::shape::nearest(node, &TYPE_DECLS)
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

/// The value of an integer literal, possibly negated: `42`, `0x7F`, `0b1010`, `1_000`, `-1`,
/// with any `u` and `l` suffix.
pub(crate) fn int_value(expr: SyntaxNode<'_>) -> Option<i128> {
    let expr = unparen(expr);
    if expr.kind() == PREFIX_EXPR {
        if expr.first_token()?.kind() != MINUS {
            return None;
        }
        return int_value(expr.first_child()?).map(|v| -v);
    }
    let token = if expr.kind() == LITERAL { expr.first_token()? } else { return None };
    if token.kind() != INT_LITERAL {
        return None;
    }
    let digits: String = String::from_utf8_lossy(token.text()).chars().filter(|&c| c != '_').collect();
    let lower = digits.trim_end_matches(['u', 'U', 'l', 'L']).to_ascii_lowercase();
    if let Some(hex) = lower.strip_prefix("0x") {
        i128::from_str_radix(hex, 16).ok()
    } else if let Some(bin) = lower.strip_prefix("0b") {
        i128::from_str_radix(bin, 2).ok()
    } else {
        lower.parse().ok()
    }
}

/// Whether an expression is the literal `true` or `false`, and which.
pub(crate) fn bool_value(expr: SyntaxNode<'_>) -> Option<bool> {
    let expr = unparen(expr);
    if expr.kind() != LITERAL {
        return None;
    }
    match expr.first_token()?.kind() {
        k if k == TRUE_KW => Some(true),
        k if k == FALSE_KW => Some(false),
        _ => None,
    }
}

/// Whether an expression is the literal `null`.
pub(crate) fn is_null(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == NULL_KW)
}

/// The condition of an `if`, `while`, `do` or `for` statement.
pub(crate) fn condition(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let kind = stmt.kind();
    if kind == IF_STMT || kind == WHILE_STMT {
        return stmt.first_child();
    }
    if kind == DO_STMT {
        return stmt.children().last();
    }
    if kind == FOR_STMT {
        let mut semicolons = 0;
        for element in stmt.elements() {
            match element {
                Element::Token(t) if t.kind() == SEMICOLON => semicolons += 1,
                Element::Node(n) if semicolons == 1 => return Some(n),
                _ => {}
            }
        }
    }
    None
}

/// Whether a simple name refers to a local variable or a by-value parameter of the code
/// around it, as far as the file shows: names of fields, `ref` and `out` parameters and
/// names bound by patterns give `false`.
pub(crate) fn is_local(name_ref: SyntaxNode<'_>) -> bool {
    if name_ref.kind() != NAME_REF || name_ref.children().next().is_some() {
        return false;
    }
    let Some(name) = name_ref.child_token(IDENT) else { return false };
    let Some(decl) = crate::types::declaration(name_ref, name.text()) else { return false };
    let Some(parent) = decl.parent() else { return false };
    let kind = parent.kind();
    if kind == VAR_DECLARATOR {
        return parent.parent().is_some_and(|p| p.kind() == LOCAL_DECL);
    }
    if kind == PARAM {
        let by_reference = |t: SyntaxToken<'_>| t.kind() == REF_KW || t.kind() == OUT_KW || t.kind() == IN_KW;
        return !modifiers(parent).any(by_reference) && !parent.child_tokens().any(by_reference);
    }
    kind == FOREACH_STMT || kind == CATCH_DECL
}

/// Whether code in `scope` may change the variable `name`: assigns it, increments it, takes
/// its address or passes it by `ref` or `out`.
pub(crate) fn writes(scope: SyntaxNode<'_>, name: &[u8]) -> bool {
    scope.descendants().filter(|n| n.kind() == NAME_REF && n.text() == name).any(|n| {
        let mut node = n;
        let mut parent = n.parent();
        while let Some(p) = parent.filter(|p| p.kind() == PAREN_EXPR) {
            node = p;
            parent = p.parent();
        }
        let Some(parent) = parent else { return false };
        let kind = parent.kind();
        if kind == ASSIGN_EXPR {
            return parent.first_child().is_some_and(|l| l.id() == node.id());
        }
        if kind == PREFIX_EXPR || kind == POSTFIX_EXPR {
            return parent.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2 || t.kind() == AMP);
        }
        if kind == ARG {
            if parent.child_tokens().any(|t| t.kind() == REF_KW || t.kind() == OUT_KW) {
                return true;
            }
            let tuple = parent.parent().filter(|p| p.kind() == TUPLE_EXPR);
            return tuple.is_some_and(|t| {
                t.parent().is_some_and(|a| {
                    a.kind() == ASSIGN_EXPR && a.first_child().is_some_and(|l| l.id() == t.id())
                })
            });
        }
        false
    })
}

/// Whether the file has a `using` directive for a namespace that starts with `prefix`, such
/// as `Xunit` or `Microsoft.AspNetCore`.
pub(crate) fn uses_namespace(cx: &Context<'_>, prefix: &str) -> bool {
    let prefix = prefix.as_bytes();
    cx.nodes_of(USING_DIRECTIVE).any(|u| {
        u.children().any(|t| {
            let text = t.text();
            text.starts_with(prefix) && text.get(prefix.len()).is_none_or(|&b| b == b'.')
        })
    })
}

/// The attributes that mark a test method in xUnit, `NUnit` and `MSTest`.
pub(crate) const TEST_ATTRIBUTES: [&str; 9] = [
    "Fact",
    "Theory",
    "Test",
    "TestCase",
    "TestCaseSource",
    "TestMethod",
    "DataTestMethod",
    "SkippableFact",
    "SkippableTheory",
];

/// Whether a method is marked as a test.
pub(crate) fn is_test_method(decl: SyntaxNode<'_>) -> bool {
    decl.kind() == METHOD_DECL && attributes(decl).iter().any(|a| TEST_ATTRIBUTES.contains(&a.as_str()))
}

/// Whether the member, local function or lambda around a node is `async`.
pub(crate) fn in_async(node: SyntaxNode<'_>) -> bool {
    enclosing_body(node).is_some_and(|b| has_word_modifier(b, "async"))
}

/// Whether a plain name is mentioned anywhere in a node.
pub(crate) fn mentions(node: SyntaxNode<'_>, name: &[u8]) -> bool {
    node.descendants().any(|n| n.kind() == NAME_REF && n.text() == name)
}

/// The statements of a block or switch section, in order.
pub(crate) fn statements(block: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    block.children().filter(|c| c.kind() != CASE_LABEL && c.kind() != DEFAULT_LABEL)
}

/// The hashes of the identifiers of the file, one per occurrence and sorted, built once per
/// file and shared by the rules that ask whether a name is used anywhere. Two names with the
/// same hash count as one, which can only make a name look more used than it is.
struct IdentHashes(Vec<u64>);

/// A 64-bit FNV-1a hash of a name.
fn name_hash(name: &[u8]) -> u64 {
    name.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &b| (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// How often an identifier occurs as a token in the file.
pub(crate) fn ident_count(cx: &Context<'_>, name: &[u8]) -> usize {
    let hashes = cx.shared(|tree| {
        let mut hashes: Vec<u64> =
            tree.root().tokens().filter(|t| t.kind() == IDENT).map(|t| name_hash(t.text())).collect();
        hashes.sort_unstable();
        IdentHashes(hashes)
    });
    let hash = name_hash(name);
    let start = hashes.0.partition_point(|&h| h < hash);
    hashes.0[start..].iter().take_while(|&&h| h == hash).count()
}

/// The ranges of the tokens of a file, in text order, shared by the rules that ask whether
/// an offset found in the raw text lies inside a token, such as a string literal.
struct TokenRanges(Vec<(u32, u32)>);

/// Whether an offset lies inside a token, as text found by a line scan may lie inside a
/// verbatim or raw string literal.
pub(crate) fn inside_token(cx: &Context<'_>, offset: u32) -> bool {
    let ranges = cx.shared(|tree| {
        TokenRanges(tree.root().tokens().map(|t| (t.text_range().start, t.text_range().end)).collect())
    });
    let after = ranges.0.partition_point(|&(start, _)| start <= offset);
    after
        .checked_sub(1)
        .and_then(|i| ranges.0.get(i))
        .is_some_and(|&(start, end)| start <= offset && end > offset)
}

/// Whether the text of the file contains one of the needles: a cheap test that lets a rule
/// skip files that cannot contain what it looks for.
pub(crate) fn text_has(cx: &Context<'_>, needles: &[&str]) -> bool {
    needles.iter().any(|n| cx.text_has(n))
}

/// Whether code is test code, where calls are often made on purpose with values that would
/// be mistakes elsewhere: a file the pack takes for tests, a file under a directory named
/// like a test project in any case (`Test`, `UnitTests`, `Foo.Tests`), or a test method or
/// a test class.
pub(crate) fn in_test_code(cx: &Context<'_>, node: SyntaxNode<'_>) -> bool {
    let test_dir = |dir: &str| {
        let lower = dir.to_ascii_lowercase();
        lower == "test"
            || lower == "tests"
            || lower.ends_with("tests")
            || lower.rsplit('.').next() == Some("test")
    };
    if cx.in_test_file() || cx.path().split('/').rev().skip(1).any(test_dir) {
        return true;
    }
    node.ancestors().any(|a| {
        is_test_method(a)
            || (TYPE_DECLS.contains(&a.kind())
                && attributes(a)
                    .iter()
                    .any(|n| matches!(n.as_str(), "TestFixture" | "TestClass" | "Collection")))
    })
}

/// Whether a class may have a base class: its base list has an entry that does not look like
/// an interface.
pub(crate) fn has_base_class(ty: SyntaxNode<'_>) -> bool {
    ty.child(tx0_csharp::kind::BASE_LIST)
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|b| b.kind() == tx0_csharp::kind::BASE_TYPE)
        .any(|b| {
            let last = b
                .descendants()
                .find(|n| n.kind() == tx0_csharp::kind::NAMED_TYPE)
                .and_then(|t| t.child_tokens().filter(|t| t.kind() == IDENT).last());
            let Some(last) = last else { return true };
            let text = last.text();
            !(text.len() > 1 && text[0] == b'I' && text[1].is_ascii_uppercase())
        })
}
