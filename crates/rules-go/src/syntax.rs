//! Questions about Go syntax that several rules ask.

use tx0_go::kind::{
    AMP, ARG_LIST, ARROW, ASSIGN_STMT, BLOCK, CALL_EXPR, CASE_CLAUSE, COLON, COMM_CLAUSE, DEFER_STMT, DOT,
    ELLIPSIS, EXPR_LIST, EXPR_STMT, FUNC_DECL, FUNC_LIT, GO_STMT, IDENT, IMPORT_DECL, IMPORT_SPEC,
    INC_DEC_STMT, INT, LITERAL, MINUS_EQ, MINUS_MINUS, NAME, PAREN_EXPR, PLUS_EQ, PLUS_PLUS, RANGE_CLAUSE,
    SELECTOR_EXPR, SEMICOLON, SHORT_VAR_DECL, STRING, UNARY_EXPR,
};
use tx0_rule::Context;
use tx0_syntax::{Element, SyntaxKind, SyntaxNode, SyntaxToken, TriviaClass};

use crate::scope::{Scopes, Target};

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
        let mut children = stmt.children();
        let mut before = [None; 2];
        let mut count = 0;
        let then = loop {
            let child = children.next()?;
            if child.kind() == BLOCK {
                break child;
            }
            *before.get_mut(count)? = Some(child);
            count += 1;
        };
        let (init, condition) = match before {
            [Some(condition), None] => (None, condition),
            [Some(init), Some(condition)] => (Some(init), condition),
            _ => return None,
        };
        Some(Self { init, condition, then, otherwise: children.next() })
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

/// The arguments of a call, in order.
pub(crate) fn arguments(call: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    call.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default()
}

/// Whether a call passes a slice as its variadic arguments, as in `f(args...)`.
pub(crate) fn spreads(call: SyntaxNode<'_>) -> bool {
    call.child(ARG_LIST).is_some_and(|a| a.child_token(ELLIPSIS).is_some())
}

/// The function of an imported package that a call calls, as `(b"strings", b"Trim")`.
pub(crate) fn called<'a>(scopes: &Scopes<'a>, call: SyntaxNode<'_>) -> Option<(&'a [u8], &'a [u8])> {
    if call.kind() != CALL_EXPR {
        return None;
    }
    scopes.imported(unparen(call.first_child()?))
}

/// The receiver and method name of a call through a selector, as `w` and `Write` in
/// `w.Write(p)`. The receiver may be a package, a value or a field.
pub(crate) fn method_call(call: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, &[u8])> {
    if call.kind() != CALL_EXPR {
        return None;
    }
    let selector = unparen(call.first_child()?);
    if selector.kind() != SELECTOR_EXPR {
        return None;
    }
    Some((selector.first_child()?, selector.child_token(IDENT)?.text()))
}

/// The function declaration or literal that a node is inside of.
pub(crate) fn enclosing_function(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|n| n.kind() == FUNC_DECL || n.kind() == FUNC_LIT)
}

/// The value of an integer literal, in any base and with underscores, unless it does not
/// fit 64 bits.
pub(crate) fn int_value(node: SyntaxNode<'_>) -> Option<u64> {
    let node = unparen(node);
    if node.kind() != LITERAL {
        return None;
    }
    let token = node.first_token().filter(|t| t.kind() == INT)?;
    let text: String = String::from_utf8_lossy(token.text()).chars().filter(|&c| c != '_').collect();
    let lower = text.to_ascii_lowercase();
    let (digits, radix) = if let Some(hex) = lower.strip_prefix("0x") {
        (hex, 16)
    } else if let Some(binary) = lower.strip_prefix("0b") {
        (binary, 2)
    } else if let Some(octal) = lower.strip_prefix("0o") {
        (octal, 8)
    } else if lower.len() > 1 && lower.starts_with('0') {
        (&lower[1..], 8)
    } else {
        (lower.as_str(), 10)
    };
    u64::from_str_radix(digits, radix).ok()
}

/// Whether an expression is the predeclared `nil`.
pub(crate) fn is_nil(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == NAME && expr.text() == b"nil" && scopes.resolve(expr) == Target::Builtin("nil")
}

/// Whether an expression is a call of the builtin `name`, such as `len`.
pub(crate) fn is_builtin_call(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, name: &str) -> bool {
    let expr = unparen(expr);
    expr.kind() == CALL_EXPR
        && expr
            .first_child()
            .is_some_and(|f| f.kind() == NAME && scopes.resolve(f) == Target::Builtin(builtin_name(name)))
}

fn builtin_name(name: &str) -> &'static str {
    crate::scope::BUILTINS.iter().copied().find(|b| *b == name).unwrap_or("")
}

/// The statements of a block or a case clause, in order.
pub(crate) fn statements(list: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let kind = list.kind();
    if kind == BLOCK {
        list.children().collect()
    } else if kind == CASE_CLAUSE || kind == COMM_CLAUSE {
        // The case expressions or the communication come before the colon.
        let mut after_colon = false;
        list.elements()
            .filter_map(|e| match e {
                Element::Token(t) if t.kind() == COLON => {
                    after_colon = true;
                    None
                }
                Element::Node(n) if after_colon => Some(n),
                _ => None,
            })
            .collect()
    } else {
        Vec::new()
    }
}

/// The call of an expression statement, `defer` or `go`, if it is one.
pub(crate) fn statement_call(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let kind = stmt.kind();
    if kind != EXPR_STMT && kind != DEFER_STMT && kind != GO_STMT {
        return None;
    }
    stmt.children().map(unparen).find(|n| n.kind() == CALL_EXPR)
}

/// Whether a name is used as a variable holding an error by convention: `err`, or a name
/// ending in `Err` or `err`.
pub(crate) fn error_like(name: &[u8]) -> bool {
    name == b"err" || name.ends_with(b"Err") || name.ends_with(b"err")
}

/// The number of lines on which a node has code: the line of its first token, and one
/// more for every following token that starts on a later line. Blank lines and lines with
/// only comments do not count, and a token that spans lines counts once.
pub(crate) fn code_lines(text: &str, node: SyntaxNode<'_>) -> usize {
    let text = text.as_bytes();
    let mut lines = 0;
    let mut previous_end: Option<usize> = None;
    for range in node.tokens().map(tx0_syntax::SyntaxToken::text_range).filter(|r| r.start != r.end) {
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

/// The name under which a file imports the package with the given path, when it imports it
/// once, without a dot or blank name. Without an explicit name, that is the last element
/// of the path.
pub(crate) fn import_name(tree: &tx0_syntax::SyntaxTree, path: &[u8]) -> Option<String> {
    let quoted = [b"\"", path, b"\""].concat();
    let mut specs =
        tree.root().children().filter(|n| n.kind() == IMPORT_DECL).flat_map(SyntaxNode::children).filter(
            |spec| spec.kind() == IMPORT_SPEC && spec.child_token(STRING).is_some_and(|s| s.text() == quoted),
        );
    let spec = specs.next()?;
    if specs.next().is_some() || spec.child_token(DOT).is_some() {
        return None;
    }
    let name = match spec.child_token(IDENT) {
        Some(ident) => ident.text(),
        None => path.rsplit(|&b| b == b'/').next()?,
    };
    (name != b"_").then(|| String::from_utf8_lossy(name).into_owned())
}

/// Whether an expression is a byte slice or array whose content is fixed by the program:
/// a conversion `[]byte(s)` of a constant string, a composite literal of bytes whose
/// elements are all literals, `make([]byte, n)`, which is all zeros, or a variable of this
/// file declared with one of those that is never assigned, never has its address taken
/// and is never passed to a function, which could fill it.
pub(crate) fn constant_bytes(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    fn fixed(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
        let expr = unparen(expr);
        let bytes_type = |t: SyntaxNode<'_>| {
            (t.kind() == tx0_go::kind::SLICE_TYPE || t.kind() == tx0_go::kind::ARRAY_TYPE)
                && t.children().last().is_some_and(|e| e.text() == b"byte" || e.text() == b"uint8")
        };
        match expr.kind() {
            k if k == CALL_EXPR => {
                let Some(callee) = expr.first_child().map(unparen) else { return false };
                let args = arguments(expr);
                if bytes_type(callee) {
                    return args.len() == 1 && scopes.constant_string(args[0]).is_some();
                }
                is_builtin_call(scopes, expr, "make") && args.first().is_some_and(|t| bytes_type(*t))
            }
            k if k == tx0_go::kind::COMPOSITE_LIT => {
                let Some(ty) = expr.first_child() else { return false };
                let Some(elements) = expr.child(tx0_go::kind::LITERAL_VALUE) else { return false };
                bytes_type(ty) && elements.children().all(|e| e.kind() == LITERAL)
            }
            _ => false,
        }
    }
    let expr = unparen(expr);
    if expr.kind() != NAME {
        return fixed(scopes, expr);
    }
    let Target::Decl(crate::scope::Decl {
        kind: crate::scope::DeclKind::Var,
        value: Some(value),
        node,
        name,
        ..
    }) = scopes.resolve(expr)
    else {
        return false;
    };
    if !fixed(scopes, value) {
        return false;
    }
    let scope = enclosing_function(node).unwrap_or_else(|| {
        let mut root = node;
        while let Some(parent) = root.parent() {
            root = parent;
        }
        root
    });
    // Passed to a function, as in `rand.Read(iv)` or `io.ReadFull(r, iv[:])`, which may fill it.
    !changed_besides(scope, expr.text(), name.text_range().start) && !used_as_argument_elsewhere(scope, expr)
}

/// Whether a variable is passed to a call other than the one it is being checked in, or
/// is written element by element.
fn used_as_argument_elsewhere(scope: SyntaxNode<'_>, at: SyntaxNode<'_>) -> bool {
    let name = at.text();
    let element_written = scope.descendants().filter(|n| n.kind() == ASSIGN_STMT).any(|assign| {
        assign.first_child().is_some_and(|targets| {
            targets.children().any(|t| {
                t.kind() == tx0_go::kind::INDEX_EXPR
                    && t.first_child().is_some_and(|b| b.kind() == NAME && b.text() == name)
            })
        })
    });
    element_written
        || scope.descendants().filter(|n| n.kind() == ARG_LIST).any(|args| {
            !inside(at, args)
                && args.children().any(|a| {
                    let a = unparen(a);
                    let base = if a.kind() == tx0_go::kind::SLICE_EXPR {
                        a.first_child().map(unparen)
                    } else {
                        Some(a)
                    };
                    base.is_some_and(|b| b.kind() == NAME && b.text() == name)
                })
        })
}

/// The comments of a file, in order, as byte ranges with whether each is a directive such
/// as `//go:build`.
pub(crate) struct Comments(pub(crate) Vec<(u32, u32, bool)>);

/// The comments of the file a rule is checking, collected once for all rules that ask.
pub(crate) fn comments(cx: &Context<'_>) -> std::rc::Rc<Comments> {
    cx.shared(|tree| {
        let mut out = Vec::new();
        for token in tree.root().tokens() {
            for piece in token.leading_trivia() {
                let directive = piece.class() == TriviaClass::Directive;
                if directive || piece.class() == TriviaClass::Comment {
                    let range = piece.text_range();
                    out.push((range.start, range.end, directive));
                }
            }
        }
        Comments(out)
    })
}

/// The smallest node that contains the byte range `start..end`.
pub(crate) fn covering_range(root: SyntaxNode<'_>, start: u32, end: u32) -> SyntaxNode<'_> {
    let mut node = root;
    while let Some(child) =
        node.children().find(|c| c.text_range().start <= start && end <= c.text_range().end)
    {
        node = child;
    }
    node
}

/// Whether the text of `inner` lies within that of `outer`.
pub(crate) fn inside(inner: SyntaxNode<'_>, outer: SyntaxNode<'_>) -> bool {
    let (inner, outer) = (inner.text_range(), outer.text_range());
    outer.start <= inner.start && inner.end <= outer.end
}

/// The deepest node whose tokens span a byte offset.
pub(crate) fn covering_offset(root: SyntaxNode<'_>, at: u32) -> SyntaxNode<'_> {
    let mut node = root;
    while let Some(child) = node.children().find(|c| c.text_range().start <= at && at < c.text_range().end) {
        node = child;
    }
    node
}

/// Whether the function assigns, steps or takes the address of a variable of this name,
/// other than in the declaration whose name starts at `declared`.
pub(crate) fn changed_besides(function: SyntaxNode<'_>, name: &[u8], declared: u32) -> bool {
    function.descendants().filter(|n| n.kind() == NAME && n.text() == name).any(|n| {
        let Some(parent) = n.parent() else { return false };
        let kind = parent.kind();
        let target = kind == EXPR_LIST
            && parent.parent().is_some_and(|p| {
                [ASSIGN_STMT, SHORT_VAR_DECL, RANGE_CLAUSE].contains(&p.kind())
                    && p.first_child() == Some(parent)
            });
        let changes =
            kind == INC_DEC_STMT || (kind == UNARY_EXPR && parent.child_token(AMP).is_some()) || target;
        let declaration =
            parent.parent().is_some_and(|p| p.kind() == SHORT_VAR_DECL) && n.text_range().start == declared;
        changes && !declaration
    })
}

/// The nodes of several kinds, in text order with parents before their children, as a walk
/// of the whole tree would meet them, from the kind index.
pub(crate) fn nodes_of_kinds<'a>(cx: &Context<'a>, kinds: &[SyntaxKind]) -> Vec<SyntaxNode<'a>> {
    let mut nodes: Vec<SyntaxNode<'a>> = kinds.iter().flat_map(|&k| cx.nodes_of(k)).collect();
    if kinds.len() > 1 {
        nodes.sort_unstable_by_key(|n| n.id().0);
    }
    nodes
}

/// The value a declaration gives its name: the expression paired with it, or the single
/// call whose results a declaration such as `v, err := f()` spreads over its names.
pub(crate) fn declared_call(decl: crate::scope::Decl<'_>) -> Option<SyntaxNode<'_>> {
    if let Some(value) = decl.value {
        return Some(unparen(value));
    }
    let values = decl.node.children().filter(|c| c.kind() == EXPR_LIST).last()?;
    let mut children = values.children();
    let only = children.next()?;
    (children.next().is_none() && unparen(only).kind() == CALL_EXPR).then(|| unparen(only))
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
