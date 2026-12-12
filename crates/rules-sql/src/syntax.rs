//! Reading the syntax tree: names, operators, literals and the shapes rules share.

use tx0_sql::Dialect;
use tx0_sql::kind::*;
use tx0_syntax::{Element, SyntaxKind, SyntaxNode, SyntaxToken};

/// The dialect a node was parsed in.
pub(crate) fn dialect(node: SyntaxNode<'_>) -> Dialect {
    Dialect::of(node.tree())
}

/// A name as the database compares it: without quotes, and in lower case unless it was
/// quoted with double quotes in a dialect where that makes it case-sensitive.
pub(crate) fn normalize(text: &[u8]) -> String {
    let unquoted = match (text.first(), text.last()) {
        (Some(b'"'), Some(b'"')) | (Some(b'`'), Some(b'`')) | (Some(b'['), Some(b']')) if text.len() >= 2 => {
            &text[1..text.len() - 1]
        }
        _ => text,
    };
    String::from_utf8_lossy(unquoted).to_lowercase()
}

/// [`normalize`] into a buffer, without allocating for the usual ASCII name.
pub(crate) fn normalize_into(text: &[u8], out: &mut String) {
    out.clear();
    let unquoted = match (text.first(), text.last()) {
        (Some(b'"'), Some(b'"')) | (Some(b'`'), Some(b'`')) | (Some(b'['), Some(b']')) if text.len() >= 2 => {
            &text[1..text.len() - 1]
        }
        _ => text,
    };
    if unquoted.is_ascii() {
        out.extend(unquoted.iter().map(|b| char::from(b.to_ascii_lowercase())));
    } else {
        out.push_str(&normalize(text));
    }
}

/// Whether a token can be part of a name: an identifier, a quoted identifier or a keyword.
pub(crate) fn is_name_token(token: SyntaxToken<'_>) -> bool {
    let kind = token.kind();
    kind == IDENT || kind == QUOTED_IDENT || is_keyword(kind)
}

/// The parts of a `NAME_REF` or `OBJECT_NAME`, normalized: `dbo.Users` gives `dbo`, `users`.
pub(crate) fn parts(node: SyntaxNode<'_>) -> Vec<String> {
    node.child_tokens()
        .filter(|t| is_name_token(*t) || t.kind() == VARIABLE)
        .map(|t| normalize(t.text()))
        .collect()
}

/// The last part of a name.
pub(crate) fn last_part(node: SyntaxNode<'_>) -> Option<String> {
    parts(node).pop()
}

/// The name of a PL/SQL subprogram.
pub(crate) fn subprogram_name(node: SyntaxNode<'_>) -> Option<String> {
    let mut tokens = node.child_tokens();
    tokens.find(|t| t.kind() == PROCEDURE_KW || t.kind() == FUNCTION_KW)?;
    tokens.next().map(|t| String::from_utf8_lossy(t.text()).into_owned())
}

/// The expression inside any number of parentheses.
pub(crate) fn unparen(node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    let mut node = node;
    while node.kind() == PAREN_EXPR {
        match node.first_child() {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// The operands and operator of a binary expression.
pub(crate) struct Binary<'a> {
    pub(crate) left: SyntaxNode<'a>,
    pub(crate) op: SyntaxToken<'a>,
    pub(crate) right: SyntaxNode<'a>,
}

pub(crate) fn binary(node: SyntaxNode<'_>) -> Option<Binary<'_>> {
    if node.kind() != BINARY_EXPR {
        return None;
    }
    let mut left = None;
    let mut op = None;
    let mut right = None;
    for element in node.elements() {
        match element {
            Element::Node(n) if op.is_none() => left = Some(n),
            Element::Node(n) => {
                right = Some(n);
                break;
            }
            Element::Token(t) if left.is_some() && op.is_none() => op = Some(t),
            Element::Token(_) => {}
        }
    }
    Some(Binary { left: left?, op: op?, right: right? })
}

/// Whether an expression is the literal `NULL`.
pub(crate) fn is_null(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    node.kind() == LITERAL && node.first_token().is_some_and(|t| t.kind() == NULL_KW)
}

/// The single token of a literal, if the node is one.
pub(crate) fn literal_token(node: SyntaxNode<'_>) -> Option<SyntaxToken<'_>> {
    let node = unparen(node);
    if node.kind() != LITERAL {
        return None;
    }
    let mut tokens = node.tokens();
    let first = tokens.next()?;
    tokens.next().is_none().then_some(first)
}

/// Whether an expression is a literal number, string, `NULL` or boolean, or a sign and a
/// number.
pub(crate) fn is_constant(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    match node.kind() {
        k if k == LITERAL => true,
        k if k == PREFIX_EXPR => {
            node.first_token().is_some_and(|t| t.kind() == MINUS || t.kind() == PLUS)
                && node.first_child().is_some_and(is_constant)
        }
        k if k == POSTFIX_CAST || k == CAST_EXPR => node.first_child().is_some_and(is_constant),
        _ => false,
    }
}

/// The value of an integer literal, with its sign.
pub(crate) fn integer(node: SyntaxNode<'_>) -> Option<i128> {
    let node = unparen(node);
    if node.kind() == PREFIX_EXPR && node.first_token().is_some_and(|t| t.kind() == MINUS) {
        return integer(node.first_child()?).map(|v| -v);
    }
    let token = literal_token(node)?;
    if token.kind() != INT {
        return None;
    }
    std::str::from_utf8(token.text()).ok()?.parse().ok()
}

/// The text of a string literal without its quotes and prefix, with doubled quotes
/// undone. `None` for anything else.
pub(crate) fn string_value(node: SyntaxNode<'_>) -> Option<String> {
    let token = literal_token(node)?;
    if token.kind() != STRING {
        return None;
    }
    let text = String::from_utf8_lossy(token.text()).into_owned();
    let start = text.find('\'')?;
    let body = text.get(start + 1..text.len().checked_sub(1)?)?;
    Some(body.replace("''", "'"))
}

/// Whether two nodes are the same code: the same tokens, with keywords and unquoted names
/// compared without regard to case, and trivia ignored.
pub(crate) fn same_code(a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
    let mut left = a.tokens();
    let mut right = b.tokens();
    loop {
        match (left.next(), right.next()) {
            (None, None) => return true,
            (Some(x), Some(y)) => {
                if x.kind() != y.kind() {
                    return false;
                }
                let same = if x.kind() == IDENT || is_keyword(x.kind()) {
                    x.text().eq_ignore_ascii_case(y.text())
                } else {
                    x.text() == y.text()
                };
                if !same {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

/// A hash of the tokens of a node that is the same for nodes that [`same_code`] finds the
/// same: keywords and unquoted names count without regard to case.
pub(crate) fn code_hash(node: SyntaxNode<'_>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    for token in node.tokens() {
        token.kind().hash(&mut hasher);
        if token.kind() == IDENT || is_keyword(token.kind()) {
            token.text().to_ascii_lowercase().hash(&mut hasher);
        } else {
            token.text().hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// Whether a node or anything in it is an ERROR node, which means the parser recovered
/// there and the code may not read as written.
pub(crate) fn has_error(node: SyntaxNode<'_>) -> bool {
    node.kind() == SyntaxKind::ERROR || node.descendants().any(|n| n.kind() == SyntaxKind::ERROR)
}

/// The normalized last part of the name of the function a call calls.
pub(crate) fn call_name(call: SyntaxNode<'_>) -> Option<String> {
    let callee = call.first_child()?;
    if callee.kind() == NAME_REF {
        last_part(callee)
    } else if callee.kind() == CALL_EXPR {
        call_name(callee)
    } else {
        None
    }
}

/// The argument list of a call, looking through the suffixes that wrap it, such as `OVER`.
pub(crate) fn call_arg_list(call: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut node = call;
    loop {
        if let Some(list) = node.child(ARG_LIST) {
            return Some(list);
        }
        node = node.first_child().filter(|c| c.kind() == CALL_EXPR)?;
    }
}

/// The arguments of a call, as expression nodes. Named arguments count as their node.
pub(crate) fn call_args(call: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    call_arg_list(call).map(|list| list.children().collect()).unwrap_or_default()
}

/// Whether a call has an `OVER` clause, which makes an aggregate a window function.
pub(crate) fn is_windowed(call: SyntaxNode<'_>) -> bool {
    std::iter::once(call)
        .chain(call.ancestors().take_while(|a| a.kind() == CALL_EXPR))
        .any(|c| c.child(OVER_CLAUSE).is_some())
}

/// The aggregate functions of the dialects that rules recognize by name.
pub(crate) const AGGREGATES: &[&str] = &[
    "count",
    "sum",
    "avg",
    "min",
    "max",
    "array_agg",
    "string_agg",
    "group_concat",
    "listagg",
    "stddev",
    "stddev_pop",
    "stddev_samp",
    "variance",
    "var_pop",
    "var_samp",
    "bool_and",
    "bool_or",
    "every",
    "json_agg",
    "jsonb_agg",
    "json_object_agg",
    "jsonb_object_agg",
    "xmlagg",
    "count_big",
    "checksum_agg",
    "median",
    "collect",
];

/// Whether a call is to an aggregate function and not a window function.
pub(crate) fn is_aggregate_call(call: SyntaxNode<'_>) -> bool {
    call.kind() == CALL_EXPR
        && call.first_child().is_some_and(|c| c.kind() == NAME_REF)
        && call_name(call).is_some_and(|n| AGGREGATES.contains(&n.as_str()))
        && !is_windowed(call)
}

/// Whether an expression contains a call to an aggregate function, not counting
/// subqueries, which aggregate on their own.
pub(crate) fn contains_aggregate(node: SyntaxNode<'_>) -> bool {
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if n.kind() == SUBQUERY || n.kind() == SELECT_STMT {
            continue;
        }
        if is_aggregate_call(n) {
            return true;
        }
        stack.extend(n.children());
    }
    false
}

/// The statements of a list, without separators and labels.
pub(crate) fn statements(list: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    list.children().filter(|n| n.kind() != LABEL && n.kind() != SyntaxKind::ERROR)
}

/// The kinds of statements that define a routine.
pub(crate) const ROUTINES: [SyntaxKind; 4] =
    [CREATE_FUNCTION_STMT, CREATE_PROCEDURE_STMT, CREATE_TRIGGER_STMT, SUBPROGRAM];

/// Whether a node is inside a routine, a trigger or a procedural block.
pub(crate) fn in_procedural_code(node: SyntaxNode<'_>) -> bool {
    node.ancestors().any(|a| ROUTINES.contains(&a.kind()) || a.kind() == BLOCK)
}

/// The number of lines that hold code in a node: lines on which a token starts.
pub(crate) fn code_lines(text: &str, node: SyntaxNode<'_>) -> usize {
    let bytes = text.as_bytes();
    let tokens = node.tree().tokens();
    let mut lines = 0;
    let mut previous: Option<usize> = None;
    for i in node.token_ids() {
        let start = tokens[i as usize].start as usize;
        if start >= bytes.len() || tokens.get(i as usize + 1).is_some_and(|next| next.start as usize == start)
        {
            continue;
        }
        if previous.is_none_or(|p| bytes[p..start].contains(&b'\n')) {
            lines += 1;
        }
        previous = Some(start);
    }
    lines
}

/// The name of a routine for messages: the last part of its name as written.
pub(crate) fn routine_name(routine: SyntaxNode<'_>) -> Option<(String, SyntaxNode<'_>)> {
    if routine.kind() == SUBPROGRAM {
        return Some((subprogram_name(routine)?, routine));
    }
    let name = routine.child(OBJECT_NAME)?;
    let last = name.child_tokens().filter(|t| is_name_token(*t)).last()?;
    let text = String::from_utf8_lossy(last.text()).into_owned();
    Some((text, name))
}

/// The query specifications of a query, through set operations and parentheses: the
/// `SELECT ... FROM ...` parts whose select lists make up the result.
pub(crate) fn query_specs(query: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let mut out = Vec::new();
    let mut stack = vec![query];
    while let Some(n) = stack.pop() {
        match n.kind() {
            k if k == QUERY_SPEC => out.push(n),
            k if k == SELECT_STMT || k == COMPOUND_QUERY || k == SUBQUERY => {
                let mut children: Vec<_> = n.children().collect();
                children.reverse();
                stack.extend(children.into_iter().filter(|c| matches!(c.kind(), k if k == QUERY_SPEC || k == COMPOUND_QUERY || k == SUBQUERY || k == SELECT_STMT || k == VALUES_CLAUSE)));
            }
            _ => {}
        }
    }
    out
}
