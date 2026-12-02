//! Questions about Python syntax that several rules ask.

use tx0_python::kind::{
    AWAIT_EXPR, BLOCK, CALL_EXPR, CLASS_DEF, ELIF_CLAUSE, ELSE_CLAUSE, FUNCTION_DEF, IF_STMT, LAMBDA_EXPR,
    NAMED_EXPR, PAREN_EXPR, STRING, STRING_LIT, YIELD_EXPR,
};
use tx0_syntax::{SyntaxNode, shape};

pub(crate) use tx0_syntax::shape::same_tokens;

/// An expression without the parentheses around it.
pub(crate) fn unparen(node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    shape::innermost(node, PAREN_EXPR)
}

/// Whether two blocks hold the same statements, ignoring whitespace and comments.
pub(crate) fn same_statements(a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
    a.children().count() == b.children().count()
        && a.children().zip(b.children()).all(|(a, b)| same_tokens(a, b))
}

/// The branches of an `if` statement: the condition and block of the `if` and of each
/// `elif`, in order, and the block of the `else`, if any.
pub(crate) struct If<'a> {
    pub(crate) branches: Vec<(SyntaxNode<'a>, SyntaxNode<'a>)>,
    pub(crate) otherwise: Option<SyntaxNode<'a>>,
}

impl<'a> If<'a> {
    /// The branches of an `IF_STMT`, or `None` if a part is missing.
    pub(crate) fn of(stmt: SyntaxNode<'a>) -> Option<Self> {
        if stmt.kind() != IF_STMT {
            return None;
        }
        let pair = |node: SyntaxNode<'a>| -> Option<(SyntaxNode<'a>, SyntaxNode<'a>)> {
            let mut children = node.children();
            let condition = children.next()?;
            let block = children.next().filter(|b| b.kind() == BLOCK)?;
            Some((condition, block))
        };
        let mut branches = vec![pair(stmt)?];
        let mut otherwise = None;
        for clause in stmt.children().skip(2) {
            match clause.kind() {
                k if k == ELIF_CLAUSE => branches.push(pair(clause)?),
                k if k == ELSE_CLAUSE => otherwise = Some(clause.child(BLOCK)?),
                _ => return None,
            }
        }
        Some(Self { branches, otherwise })
    }
}

/// Whether evaluating the expression may have effects or give a different value each time,
/// which is the case as soon as it calls, awaits, yields or assigns anything.
pub(crate) fn may_vary(expr: SyntaxNode<'_>) -> bool {
    expr.descendants().any(|n| [CALL_EXPR, AWAIT_EXPR, YIELD_EXPR, NAMED_EXPR].contains(&n.kind()))
}

/// Whether `node` is inside a function or class nested in `outer`, which then is not the
/// code that runs it.
pub(crate) fn in_nested_scope(node: SyntaxNode<'_>, outer: SyntaxNode<'_>) -> bool {
    node.ancestors()
        .take_while(|a| *a != outer)
        .any(|a| [FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&a.kind()))
}

/// The value of a string literal without f-string or t-string parts: its parts
/// concatenated, with escapes interpreted, as bytes for a bytes literal and as UTF-8
/// otherwise. `None` if a part is malformed or uses an escape whose value is not known
/// here, such as `\N{...}`.
pub(crate) fn string_value(literal: SyntaxNode<'_>) -> Option<StringValue> {
    if literal.kind() != STRING_LIT || literal.first_child().is_some() {
        return None;
    }
    let mut value: Option<StringValue> = None;
    for part in literal.tokens().filter(|t| t.kind() == STRING) {
        let (bytes, text) = part_value(part.text())?;
        match &mut value {
            None => value = Some(StringValue { bytes, value: text }),
            Some(value) if value.bytes == bytes => value.value.extend(text),
            Some(_) => return None,
        }
    }
    value
}

/// Whether a string literal without f-string or t-string parts is a bytes literal; `None`
/// if it has such parts.
pub(crate) fn plain_string(literal: SyntaxNode<'_>) -> Option<bool> {
    if literal.kind() != STRING_LIT || literal.first_child().is_some() {
        return None;
    }
    let (bytes, _, _) = string_parts(literal.first_token()?.text())?;
    Some(bytes)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StringValue {
    pub(crate) bytes: bool,
    pub(crate) value: Vec<u8>,
}

/// The prefix letters and the quote of a string token: whether it is bytes, whether raw,
/// and the text between the quotes.
pub(crate) fn string_parts(token: &[u8]) -> Option<(bool, bool, &[u8])> {
    let quote_at = token.iter().position(|&b| b == b'\'' || b == b'"')?;
    let (prefix, rest) = token.split_at(quote_at);
    let lower: Vec<u8> = prefix.to_ascii_lowercase();
    if !lower.iter().all(|b| b"rbu".contains(b)) {
        return None;
    }
    let quote: &[u8] = if rest.len() >= 6 && (rest.starts_with(b"'''") || rest.starts_with(b"\"\"\"")) {
        &rest[..3]
    } else {
        &rest[..1]
    };
    let body = rest.strip_prefix(quote)?.strip_suffix(quote)?;
    Some((lower.contains(&b'b'), lower.contains(&b'r'), body))
}

fn part_value(token: &[u8]) -> Option<(bool, Vec<u8>)> {
    let (bytes, raw, body) = string_parts(token)?;
    // Python reads line ends in source as `\n`, whatever they are in the file.
    let body = String::from_utf8_lossy(body).replace("\r\n", "\n").replace('\r', "\n").into_bytes();
    if raw {
        return Some((bytes, body));
    }
    let mut value = Vec::with_capacity(body.len());
    let mut rest = body.as_slice();
    while let Some((&byte, tail)) = rest.split_first() {
        rest = tail;
        if byte != b'\\' {
            value.push(byte);
            continue;
        }
        let (&escape, tail) = rest.split_first()?;
        rest = tail;
        let simple = match escape {
            // A backslash at the end of a line continues the string on the next.
            b'\n' => continue,
            b'\\' | b'\'' | b'"' => escape,
            b'a' => 0x07,
            b'b' => 0x08,
            b'f' => 0x0c,
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'v' => 0x0b,
            _ => 0,
        };
        if simple != 0 {
            value.push(simple);
            continue;
        }
        if (b'0'..=b'7').contains(&escape) {
            let more = rest.iter().take(2).take_while(|b| (b'0'..=b'7').contains(b)).count();
            let number =
                rest[..more].iter().fold(u32::from(escape - b'0'), |n, d| n * 8 + u32::from(d - b'0'));
            rest = &rest[more..];
            push_code(&mut value, number, bytes)?;
            continue;
        }
        let (radix, len) = match escape {
            b'x' => (16, 2),
            b'u' if !bytes => (16, 4),
            b'U' if !bytes => (16, 8),
            b'N' if !bytes => return None,
            _ => {
                value.extend([b'\\', escape]);
                continue;
            }
        };
        let digits = rest.get(..len)?;
        rest = &rest[len..];
        if !digits.iter().all(|&d| char::from(d).is_digit(radix)) {
            return None;
        }
        push_code(&mut value, u32::from_str_radix(std::str::from_utf8(digits).ok()?, radix).ok()?, bytes)?;
    }
    Some((bytes, value))
}

/// Appends the byte or the character with the given code, if there is one.
fn push_code(value: &mut Vec<u8>, code: u32, bytes: bool) -> Option<()> {
    if bytes {
        value.push(u8::try_from(code).ok()?);
    } else {
        value.extend_from_slice(char::from_u32(code)?.encode_utf8(&mut [0; 4]).as_bytes());
    }
    Some(())
}

/// The two children of a node that has exactly two, such as `target = value`.
pub(crate) fn two_children(node: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, SyntaxNode<'_>)> {
    let mut children = node.children();
    let pair = (children.next()?, children.next()?);
    children.next().is_none().then_some(pair)
}

/// Whether a comparison builds a query expression of an ORM such as `SQLAlchemy` rather than
/// a Python truth value: it stands in the arguments of `.where(...)`, `.filter(...)`,
/// `and_(...)` and the like, or an operand is a column, such as `User.locked_at` or
/// `table.c.name`. There `x == None` must stay as written, since `x is None` is a plain
/// `False` and the query would return every row.
pub(crate) fn builds_query(compare: SyntaxNode<'_>) -> bool {
    const BUILDERS: [&[u8]; 16] = [
        b"where",
        b"filter",
        b"filter_by",
        b"having",
        b"join",
        b"outerjoin",
        b"on",
        b"exclude",
        b"and_",
        b"or_",
        b"not_",
        b"case",
        b"select",
        b"query",
        b"update",
        b"delete",
    ];
    let column = |operand: SyntaxNode<'_>| {
        let text = unparen(operand).text();
        let model_attribute = text.first().is_some_and(u8::is_ascii_uppercase)
            && text.contains(&b'.')
            && text.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'.');
        model_attribute || text.windows(3).any(|w| w == b".c.") || text.windows(9).any(|w| w == b".columns.")
    };
    if compare.children().any(column) {
        return true;
    }
    for ancestor in compare.ancestors().skip(1) {
        let kind = ancestor.kind();
        if kind == tx0_python::kind::FUNCTION_DEF || kind == tx0_python::kind::LAMBDA_EXPR {
            return false;
        }
        if kind != tx0_python::kind::CALL_EXPR {
            continue;
        }
        let Some(callee) = ancestor.first_child() else { continue };
        let name = callee.text().rsplit(|&b| b == b'.').next().unwrap_or_default();
        if BUILDERS.contains(&name) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::part_value;

    #[test]
    fn string_values() {
        type Case<'a> = (&'a [u8], Option<(bool, &'a [u8])>);
        let cases: [Case<'_>; 12] = [
            (b"'plain'", Some((false, b"plain"))),
            (br#""a\tb\n\\\"""#, Some((false, b"a\tb\n\\\""))),
            (br"'\x25d \045d \u00e9 \U0001F600 \7'", Some((false, "%d %d \u{e9} \u{1F600} \x07".as_bytes()))),
            (br"r'\d+\n'", Some((false, br"\d+\n"))),
            (br"b'\x00\xff\u0041'", Some((true, b"\x00\xff\\u0041"))),
            (br"Rb'\x'", Some((true, br"\x"))),
            (b"'''a\\\nb'''", Some((false, b"ab"))),
            (br"'\q'", Some((false, br"\q"))),
            (br"'\N{BULLET}'", None),
            (br"'\x4'", None),
            (br"'\ud800'", None),
            (b"'''x'''", Some((false, b"x"))),
        ];
        for (literal, value) in cases {
            let found = part_value(literal);
            assert_eq!(
                found.as_ref().map(|(b, v)| (*b, v.as_slice())),
                value,
                "{}",
                String::from_utf8_lossy(literal)
            );
        }
    }
}
