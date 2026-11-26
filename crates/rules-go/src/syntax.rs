//! Questions about Go syntax that several rules ask.

use tx0_go::kind::{
    AMP, ARROW, ASSIGN_STMT, BLOCK, CALL_EXPR, EXPR_LIST, INC_DEC_STMT, INT, MINUS_EQ, MINUS_MINUS, NAME,
    PAREN_EXPR, PLUS_EQ, PLUS_PLUS, RANGE_CLAUSE, SEMICOLON, SHORT_VAR_DECL, UNARY_EXPR,
};
use tx0_rule::Context;
use tx0_syntax::{Element, SyntaxKind, SyntaxNode, SyntaxToken, TriviaClass};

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

/// Like [`may_vary`], but with calls of `len` and `cap` counted as plain reads, which they
/// are unless the built-ins are shadowed.
pub(crate) fn may_vary_besides_len(expr: SyntaxNode<'_>) -> bool {
    let builtin = |f: SyntaxNode<'_>| f.kind() == NAME && (f.text() == b"len" || f.text() == b"cap");
    std::iter::once(expr).chain(expr.descendants()).any(|n| {
        n.child_token(ARROW).is_some() || (n.kind() == CALL_EXPR && !n.first_child().is_some_and(builtin))
    })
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

/// The parts of an `if` statement.
pub(crate) struct If<'a> {
    /// The statement before the condition, as in `if err := f(); err != nil`.
    pub(crate) init: Option<SyntaxNode<'a>>,
    pub(crate) condition: SyntaxNode<'a>,
    pub(crate) then: SyntaxNode<'a>,
    /// The `IF_STMT` or `BLOCK` after `else`.
    pub(crate) otherwise: Option<SyntaxNode<'a>>,
}

impl<'a> If<'a> {
    /// The parts of an `IF_STMT`, or `None` if it is incomplete.
    pub(crate) fn of(stmt: SyntaxNode<'a>) -> Option<Self> {
        let children: Vec<SyntaxNode<'a>> = stmt.children().collect();
        let at = children.iter().position(|n| n.kind() == BLOCK)?;
        let (init, condition) = match children[..at] {
            [condition] => (None, condition),
            [init, condition] => (Some(init), condition),
            _ => return None,
        };
        Some(Self { init, condition, then: children[at], otherwise: children.get(at + 1).copied() })
    }
}

/// The init statement, condition and post statement of a `FOR_CLAUSE`, each if present.
pub(crate) fn for_clause(clause: SyntaxNode<'_>) -> [Option<SyntaxNode<'_>>; 3] {
    let mut parts = [None; 3];
    let mut at = 0;
    for element in clause.elements() {
        match element {
            Element::Node(node) => {
                if let Some(part) = parts.get_mut(at) {
                    *part = Some(node);
                }
            }
            Element::Token(token) if token.kind() == SEMICOLON => at += 1,
            Element::Token(_) => {}
        }
    }
    parts
}

/// The variable that a loop's post statement steps, and whether upwards: `i++` and `i += 2`
/// step up, `i--` and `i -= 2` down. Steps other than positive decimal literals are left
/// out, since their sign is not known.
pub(crate) fn step(post: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, bool)> {
    let kind = post.kind();
    let (target, op) = if kind == INC_DEC_STMT {
        (post.first_child()?, operator(post)?)
    } else if kind == ASSIGN_STMT {
        let lists: Vec<SyntaxNode<'_>> = post.children().collect();
        let [target, amount] = lists.as_slice() else { return None };
        let (target, amount) = (single(*target)?, single(*amount)?);
        let digits = amount.first_token().filter(|t| t.kind() == INT)?.text();
        if !digits.iter().all(|b| b.is_ascii_digit() || *b == b'_')
            || digits.iter().all(|b| *b == b'0' || *b == b'_')
        {
            return None;
        }
        (target, operator(post)?)
    } else {
        return None;
    };
    let up = match op {
        k if k == PLUS_PLUS || k == PLUS_EQ => true,
        k if k == MINUS_MINUS || k == MINUS_EQ => false,
        _ => return None,
    };
    (target.kind() == NAME).then_some((target, up))
}

/// The only expression of an expression list.
fn single(list: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut children = list.children();
    let only = children.next()?;
    children.next().is_none().then_some(only)
}

/// Whether code may change the variable `name`: by assigning to it, stepping it, declaring
/// it again or taking its address.
pub(crate) fn may_change(code: SyntaxNode<'_>, name: &[u8]) -> bool {
    code.descendants().filter(|n| n.kind() == NAME && n.text() == name).any(|n| {
        let Some(parent) = n.parent() else { return false };
        let kind = parent.kind();
        kind == INC_DEC_STMT
            || (kind == UNARY_EXPR && parent.child_token(AMP).is_some())
            || (kind == EXPR_LIST
                && parent.parent().is_some_and(|p| {
                    [ASSIGN_STMT, SHORT_VAR_DECL, RANGE_CLAUSE].contains(&p.kind())
                        && p.first_child() == Some(parent)
                }))
    })
}

/// The source text of a node on one line, for messages.
pub(crate) fn one_line(cx: &Context<'_>, node: SyntaxNode<'_>) -> String {
    cx.text_of(node).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a comment comes right before a token.
pub(crate) fn after_comment(token: SyntaxToken<'_>) -> bool {
    token.leading_trivia().any(|p| p.class() == TriviaClass::Comment)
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
