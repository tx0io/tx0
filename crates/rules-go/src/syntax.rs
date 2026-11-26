//! Questions about Go syntax that several rules ask.

use tx0_go::kind::{ARROW, CALL_EXPR, PAREN_EXPR};
use tx0_syntax::{SyntaxKind, SyntaxNode};

/// Whether two nodes consist of the same tokens, ignoring whitespace and comments.
pub(crate) fn same_tokens(a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
    fn significant(n: SyntaxNode<'_>) -> impl Iterator<Item = (SyntaxKind, &[u8])> {
        n.tokens().filter(|t| !t.text().is_empty()).map(|t| (t.kind(), t.text()))
    }
    significant(a).eq(significant(b))
}

/// Whether evaluating the expression may have effects or give a different value each time,
/// which is the case as soon as it calls anything or receives from a channel.
pub(crate) fn may_vary(expr: SyntaxNode<'_>) -> bool {
    std::iter::once(expr)
        .chain(expr.descendants())
        .any(|n| n.kind() == CALL_EXPR || n.tokens().any(|t| t.kind() == ARROW))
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

/// The operator token of a binary expression.
pub(crate) fn operator(expr: SyntaxNode<'_>) -> Option<SyntaxKind> {
    expr.child_tokens().map(tx0_syntax::SyntaxToken::kind).next()
}

/// The value of a string literal: the text between backquotes without carriage returns,
/// or the text between double quotes with its escapes interpreted. `None` if the literal
/// is malformed.
pub(crate) fn string_value(literal: &[u8]) -> Option<Vec<u8>> {
    if let Some(raw) = literal.strip_prefix(b"`").and_then(|l| l.strip_suffix(b"`")) {
        return Some(raw.iter().copied().filter(|&b| b != b'\r').collect());
    }
    let mut rest = literal.strip_prefix(b"\"")?.strip_suffix(b"\"")?;
    let mut value = Vec::with_capacity(rest.len());
    while let Some((&byte, tail)) = rest.split_first() {
        if byte != b'\\' {
            value.push(byte);
            rest = tail;
            continue;
        }
        let escape = *tail.first()?;
        // The digits of an octal escape start right after the backslash.
        let (skip, len, radix) = match escape {
            b'0'..=b'7' => (0, 3, 8),
            b'x' => (1, 2, 16),
            b'u' => (1, 4, 16),
            b'U' => (1, 8, 16),
            _ => {
                value.push(match escape {
                    b'a' => 0x07,
                    b'b' => 0x08,
                    b'f' => 0x0c,
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'v' => 0x0b,
                    b'\\' | b'"' => escape,
                    _ => return None,
                });
                rest = &tail[1..];
                continue;
            }
        };
        let digits = tail.get(skip..skip + len)?;
        rest = &tail[skip + len..];
        if !digits.iter().all(|&d| char::from(d).is_digit(radix)) {
            return None;
        }
        let number = u32::from_str_radix(std::str::from_utf8(digits).ok()?, radix).ok()?;
        if radix == 8 || escape == b'x' {
            value.push(u8::try_from(number).ok()?);
        } else {
            value.extend_from_slice(char::from_u32(number)?.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::string_value;

    #[test]
    fn string_values() {
        let cases: [(&[u8], Option<&[u8]>); 9] = [
            (br#""plain""#, Some(b"plain")),
            (br#""a\tb\n\\\"""#, Some(b"a\tb\n\\\"")),
            (br#""\x25d \045d \u00e9 \U0001F600""#, Some("%d %d \u{e9} \u{1F600}".as_bytes())),
            (b"`raw \\n\r\nline`", Some(b"raw \\n\nline")),
            (br#""\q""#, None),
            (br#""\x4""#, None),
            (br#""\400""#, None),
            (br#""\uD800""#, None),
            (br#""unterminated"#, None),
        ];
        for (literal, value) in cases {
            assert_eq!(string_value(literal).as_deref(), value, "{}", String::from_utf8_lossy(literal));
        }
    }
}
