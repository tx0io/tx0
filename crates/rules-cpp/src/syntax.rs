//! Questions about the syntax of C++, as far as it is shared with C, that several rules ask.

use tx0_cpp::kind::{
    ARG_LIST, ARRAY_DECLARATOR, ASSIGN_EXPR, BINARY_EXPR, BREAK_STMT, CALL_EXPR, CHAR_LITERAL, COMPOUND_STMT,
    CONTINUE_STMT, DEFINE_DIRECTIVE, DO_STMT, ELIF_DIRECTIVE, ELIFDEF_DIRECTIVE, ELIFNDEF_DIRECTIVE,
    ELSE_DIRECTIVE, EMBED_DIRECTIVE, ENDIF_DIRECTIVE, ERROR_DIRECTIVE, EXPR_STMT, FOR_STMT,
    FUNCTION_DECLARATOR, GOTO_STMT, GT, GT_EQ, IF_DIRECTIVE, IF_STMT, IFDEF_DIRECTIVE, IFNDEF_DIRECTIVE,
    INCLUDE_DIRECTIVE, INT_LITERAL, LABELED_STMT, LINE_DIRECTIVE, LITERAL, MACRO_ARG, MACRO_INVOCATION,
    MACRO_STMT, MEMBER_LIST, MINUS2, NAME, NAME_REF, NULL_DIRECTIVE, OTHER_DIRECTIVE, PAREN_DECLARATOR,
    PAREN_EXPR, PLUS2, POINTER_DECLARATOR, POSTFIX_EXPR, PRAGMA_DIRECTIVE, PREFIX_EXPR, RETURN_STMT,
    STMT_EXPR, STRING_CONCAT, STRING_LITERAL, SWITCH_STMT, TOKEN_TREE, TRANSLATION_UNIT, UNDEF_DIRECTIVE,
    WARNING_DIRECTIVE, WHILE_STMT,
};
use tx0_rule::Context;
use tx0_syntax::{Element, SyntaxKind, SyntaxNode, SyntaxToken};

/// The kinds of declarators, which wrap the declared name.
pub(crate) const DECLARATORS: [SyntaxKind; 6] = [
    NAME,
    POINTER_DECLARATOR,
    PAREN_DECLARATOR,
    ARRAY_DECLARATOR,
    FUNCTION_DECLARATOR,
    tx0_cpp::kind::REFERENCE_DECLARATOR,
];

/// Conditional directives.
pub(crate) const CONDITIONALS: [SyntaxKind; 8] = [
    IF_DIRECTIVE,
    IFDEF_DIRECTIVE,
    IFNDEF_DIRECTIVE,
    ELIF_DIRECTIVE,
    ELIFDEF_DIRECTIVE,
    ELIFNDEF_DIRECTIVE,
    ELSE_DIRECTIVE,
    ENDIF_DIRECTIVE,
];

/// Whether a kind is that of a preprocessor directive.
pub(crate) fn is_directive(kind: SyntaxKind) -> bool {
    CONDITIONALS.contains(&kind)
        || [
            INCLUDE_DIRECTIVE,
            EMBED_DIRECTIVE,
            DEFINE_DIRECTIVE,
            UNDEF_DIRECTIVE,
            LINE_DIRECTIVE,
            ERROR_DIRECTIVE,
            WARNING_DIRECTIVE,
            PRAGMA_DIRECTIVE,
            NULL_DIRECTIVE,
            OTHER_DIRECTIVE,
        ]
        .contains(&kind)
}

/// The identifier a declarator declares: `x` in `*x[4]`, `f` in `(*f)(int)`. `None` for an
/// abstract declarator and for a name made by a macro, as in `FN(name)(int a)`.
pub(crate) fn declarator_name(declarator: SyntaxNode<'_>) -> Option<SyntaxToken<'_>> {
    declarator_name_node(declarator)?.first_token()
}

/// The `NAME` node of a declarator, as [`declarator_name`].
pub(crate) fn declarator_name_node(declarator: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut node = declarator;
    loop {
        if node.kind() == NAME {
            return node.child(TOKEN_TREE).is_none().then_some(node);
        }
        if !DECLARATORS.contains(&node.kind()) {
            return None;
        }
        node = node.children().find(|c| DECLARATORS.contains(&c.kind()))?;
    }
}

/// Whether two nodes consist of the same tokens, ignoring whitespace and comments.
pub(crate) fn same_tokens(a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
    fn significant(n: SyntaxNode<'_>) -> impl Iterator<Item = (SyntaxKind, &[u8])> {
        n.tokens().filter(|t| !t.text().is_empty()).map(|t| (t.kind(), t.text()))
    }
    significant(a).eq(significant(b))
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
    cx.text_of(node).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether evaluating the expression twice may give two different values or have effects,
/// as far as the syntax shows: it calls something, which may be a macro, assigns, increments
/// or decrements, or holds a statement expression or tokens the parser could not read as
/// an expression.
pub(crate) fn may_vary(expr: SyntaxNode<'_>) -> bool {
    std::iter::once(expr).chain(expr.descendants()).any(|n| {
        let kind = n.kind();
        [CALL_EXPR, ASSIGN_EXPR, STMT_EXPR, MACRO_ARG, SyntaxKind::ERROR].contains(&kind)
            || ((kind == PREFIX_EXPR || kind == POSTFIX_EXPR)
                && n.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2))
    })
}

/// Whether a node has a preprocessor directive inside it.
pub(crate) fn has_directive(node: SyntaxNode<'_>) -> bool {
    node.descendants().any(|d| is_directive(d.kind()))
}

/// The operator of a right shift, `>>`, which C++ writes as two `>` tokens so that
/// template argument lists can close one after the other. [`Operation::op`] returns it.
pub(crate) const GT2: SyntaxKind = SyntaxKind::new(u16::MAX);
/// The operator of a right shift assignment, `>>=`, written as `>` and `>=`.
pub(crate) const GT2_EQ: SyntaxKind = SyntaxKind::new(u16::MAX - 1);

/// A binary expression or an assignment, taken apart.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Operation<'a> {
    pub(crate) left: SyntaxNode<'a>,
    /// The operator token, or the first of the two that spell `>>` and `>>=`.
    pub(crate) operator: SyntaxToken<'a>,
    pub(crate) right: SyntaxNode<'a>,
    kind: SyntaxKind,
}

impl Operation<'_> {
    pub(crate) fn op(&self) -> SyntaxKind {
        self.kind
    }

    /// The operator as written, `>>` and `>>=` included.
    pub(crate) fn operator_text(&self) -> String {
        match self.kind {
            k if k == GT2 => ">>".to_owned(),
            k if k == GT2_EQ => ">>=".to_owned(),
            _ => String::from_utf8_lossy(self.operator.text()).into_owned(),
        }
    }
}

/// The parts of a `BINARY_EXPR` or `ASSIGN_EXPR`.
pub(crate) fn operation(expr: SyntaxNode<'_>) -> Option<Operation<'_>> {
    if expr.kind() != BINARY_EXPR && expr.kind() != ASSIGN_EXPR {
        return None;
    }
    let mut elements = expr.elements();
    let left = elements.next()?.into_node()?;
    let operator = elements.next()?.into_token()?;
    let mut kind = operator.kind();
    let right = match elements.next()? {
        Element::Node(right) => right,
        Element::Token(second)
            if operator.kind() == GT
                && (second.kind() == GT || second.kind() == GT_EQ)
                && operator.text_range().end == second.text_range().start =>
        {
            kind = if second.kind() == GT { GT2 } else { GT2_EQ };
            elements.next()?.into_node()?
        }
        Element::Token(_) => return None,
    };
    if elements.next().is_some() {
        return None;
    }
    Some(Operation { left, operator, right, kind })
}

/// A call of a function by its name, taken apart.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Call<'a> {
    pub(crate) node: SyntaxNode<'a>,
    /// The `NAME_REF` of the callee.
    pub(crate) callee: SyntaxNode<'a>,
    pub(crate) args: SyntaxNode<'a>,
}

impl<'a> Call<'a> {
    /// The parts of a `CALL_EXPR` whose callee is a plain name.
    pub(crate) fn of(call: SyntaxNode<'a>) -> Option<Self> {
        if call.kind() != CALL_EXPR {
            return None;
        }
        let callee = call.first_child()?;
        let callee =
            if callee.kind() == tx0_cpp::kind::QUALIFIED_NAME { std_member(callee)? } else { callee };
        if callee.kind() != NAME_REF {
            return None;
        }
        let args = call.child(ARG_LIST)?;
        Some(Self { node: call, callee, args })
    }

    pub(crate) fn name(&self) -> &'a [u8] {
        self.callee.text()
    }

    /// The arguments, if each is an expression with nothing else between the commas.
    pub(crate) fn arguments(&self) -> Option<Vec<SyntaxNode<'a>>> {
        let mut out = Vec::new();
        let mut expect_arg = true;
        for element in self.args.elements() {
            match element {
                Element::Node(n) if expect_arg && !is_directive(n.kind()) && n.kind() != MACRO_ARG => {
                    out.push(n);
                    expect_arg = false;
                }
                Element::Token(t) if t.kind() == tx0_cpp::kind::COMMA && !expect_arg => expect_arg = true,
                Element::Token(t)
                    if t.kind() == tx0_cpp::kind::L_PAREN || t.kind() == tx0_cpp::kind::R_PAREN => {}
                _ => return None,
            }
        }
        (out.is_empty() || !expect_arg).then_some(out)
    }
}

/// The last segment of `std::name` or `::name`, the name of a function of the standard
/// library or of the global namespace.
pub(crate) fn std_member(name: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let segments: Vec<_> = name.children().collect();
    let global = name.first_token().is_some_and(|t| t.kind() == tx0_cpp::kind::COLON2);
    match segments.as_slice() {
        [last] if global => Some(*last),
        [first, last] if !global && first.kind() == NAME_REF && first.text() == b"std" => Some(*last),
        _ => None,
    }
}

/// Whether a node is part of a statement or declaration the parser had to recover around:
/// one that contains a syntax error or comes right after one.
pub(crate) fn recovered(node: SyntaxNode<'_>) -> bool {
    let lists = [COMPOUND_STMT, TRANSLATION_UNIT, MEMBER_LIST, tx0_cpp::kind::DECLARATION_LIST];
    let statement = std::iter::once(node)
        .chain(node.ancestors())
        .find(|n| n.parent().is_some_and(|p| lists.contains(&p.kind())));
    let Some(statement) = statement else { return false };
    if statement.descendants().any(|d| d.kind() == SyntaxKind::ERROR) {
        return true;
    }
    let parent = statement.parent().expect("a statement has a parent");
    parent.children().take_while(|c| *c != statement).last().is_some_and(|c| c.kind() == SyntaxKind::ERROR)
}

/// Whether a node is an argument of a macro, or may be: it is inside the arguments of a
/// call whose callee is not one of the given functions, or of a statement or declaration
/// that the parser read as a macro use.
pub(crate) fn in_macro_use(node: SyntaxNode<'_>, known_function: impl Fn(&[u8]) -> bool) -> bool {
    let mut child = node;
    for ancestor in node.ancestors() {
        let kind = ancestor.kind();
        if [MACRO_STMT, MACRO_INVOCATION, MACRO_ARG, TOKEN_TREE].contains(&kind) {
            return true;
        }
        if kind == ARG_LIST && child.kind() != COMPOUND_STMT {
            let call = ancestor.parent();
            let named = call.and_then(Call::of);
            match named {
                Some(call) if known_function(call.name()) => {}
                _ => return true,
            }
        }
        if [COMPOUND_STMT, TRANSLATION_UNIT].contains(&kind) {
            return false;
        }
        child = ancestor;
    }
    false
}

/// Whether a node kind is a statement.
pub(crate) fn is_statement(kind: SyntaxKind) -> bool {
    [
        COMPOUND_STMT,
        LABELED_STMT,
        EXPR_STMT,
        IF_STMT,
        SWITCH_STMT,
        WHILE_STMT,
        DO_STMT,
        FOR_STMT,
        GOTO_STMT,
        CONTINUE_STMT,
        BREAK_STMT,
        RETURN_STMT,
        tx0_cpp::kind::EMPTY_STMT,
        tx0_cpp::kind::ASM_STMT,
        MACRO_STMT,
    ]
    .contains(&kind)
}

/// The value of an integer literal and whether it has a suffix that makes it `long` or
/// wider, or unsigned: `(value, long, unsigned)`. `None` for literals too large for 64 bits
/// and for spellings that are not plain C, such as user-defined suffixes.
pub(crate) fn int_literal(text: &[u8]) -> Option<(u64, bool, bool)> {
    let text: String = String::from_utf8_lossy(text).chars().filter(|&c| c != '\'').collect();
    let lower = text.to_ascii_lowercase();
    let digits_end = lower.trim_end_matches(['u', 'l', 'z']).len();
    let (digits, suffix) = lower.split_at(digits_end);
    let suffix = if let Some(rest) = digits.strip_suffix("wb") {
        // `_BitInt` literals: `1wb`, `1uwb`.
        return int_digits(rest.trim_end_matches('u')).map(|v| (v, true, rest.ends_with('u')));
    } else {
        suffix
    };
    if !matches!(suffix, "" | "u" | "l" | "ul" | "lu" | "ll" | "ull" | "llu" | "z" | "uz" | "zu") {
        return None;
    }
    let value = int_digits(digits)?;
    Some((value, suffix.contains('l') || suffix.contains('z'), suffix.contains('u')))
}

fn int_digits(digits: &str) -> Option<u64> {
    let (digits, radix) = if let Some(hex) = digits.strip_prefix("0x") {
        (hex, 16)
    } else if let Some(binary) = digits.strip_prefix("0b") {
        (binary, 2)
    } else if digits.len() > 1 && digits.starts_with('0') {
        (&digits[1..], 8)
    } else {
        (digits, 10)
    };
    if digits.is_empty() {
        return None;
    }
    u64::from_str_radix(digits, radix).ok()
}

/// The value of a plain character literal, as `'a'`, `'\n'`, `'\0'` or `'\x41'`. `None` for
/// literals with a prefix and for multi-character constants, whose values depend on the
/// compiler.
pub(crate) fn char_literal(text: &[u8]) -> Option<u64> {
    let inner = text.strip_prefix(b"'")?.strip_suffix(b"'")?;
    match inner {
        [c] if *c != b'\\' && c.is_ascii() => Some(u64::from(*c)),
        [b'\\', rest @ ..] => {
            let simple = match rest {
                [b'n'] => Some(10),
                [b't'] => Some(9),
                [b'r'] => Some(13),
                [b'0'] => Some(0),
                [b'\\'] => Some(92),
                [b'\''] => Some(39),
                [b'"'] => Some(34),
                [b'?'] => Some(63),
                [b'a'] => Some(7),
                [b'b'] => Some(8),
                [b'f'] => Some(12),
                [b'v'] => Some(11),
                [b'e'] => Some(27),
                _ => None,
            };
            if simple.is_some() {
                return simple;
            }
            let text = std::str::from_utf8(rest).ok()?;
            if let Some(hex) = text.strip_prefix('x') {
                return u64::from_str_radix(hex, 16).ok().filter(|v| *v < 256);
            }
            if (1..=3).contains(&text.len()) && text.bytes().all(|b| (b'0'..=b'7').contains(&b)) {
                return u64::from_str_radix(text, 8).ok().filter(|v| *v < 256);
            }
            None
        }
        _ => None,
    }
}

/// The literal token of a `LITERAL` node, if it is an integer or character literal.
pub(crate) fn literal_token(node: SyntaxNode<'_>) -> Option<SyntaxToken<'_>> {
    if node.kind() != LITERAL {
        return None;
    }
    node.first_token().filter(|t| t.kind() == INT_LITERAL || t.kind() == CHAR_LITERAL)
}

/// The contents of a string literal without its quotes, if it is a plain or `u8` literal
/// with no prefix that changes the width of its characters.
pub(crate) fn string_contents(token: SyntaxToken<'_>) -> Option<&[u8]> {
    if token.kind() != STRING_LITERAL {
        return None;
    }
    let text = token.text();
    let text = text.strip_prefix(b"u8").unwrap_or(text);
    text.strip_prefix(b"\"")?.strip_suffix(b"\"")
}

/// The text of a format string written as one string literal or adjacent string literals
/// only, joined, as in `"a" "b"`. `None` if a macro or anything else takes part, as in
/// `"%" PRIu64`.
pub(crate) fn literal_string(node: SyntaxNode<'_>) -> Option<Vec<u8>> {
    let node = unparen(node);
    let tokens: Vec<SyntaxToken<'_>> = match node.kind() {
        k if k == LITERAL || k == STRING_CONCAT => node.tokens().collect(),
        _ => return None,
    };
    let mut out = Vec::new();
    for token in tokens {
        out.extend_from_slice(string_contents(token)?);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{char_literal, int_literal};

    #[test]
    fn integer_literals() {
        assert_eq!(int_literal(b"0"), Some((0, false, false)));
        assert_eq!(int_literal(b"42u"), Some((42, false, true)));
        assert_eq!(int_literal(b"0x1Fll"), Some((31, true, false)));
        assert_eq!(int_literal(b"0b101"), Some((5, false, false)));
        assert_eq!(int_literal(b"017"), Some((15, false, false)));
        assert_eq!(int_literal(b"1'000"), Some((1000, false, false)));
        assert_eq!(int_literal(b"10ULL"), Some((10, true, true)));
        assert_eq!(int_literal(b"99999999999999999999"), None);
        assert_eq!(int_literal(b"1_kb"), None);
        assert_eq!(int_literal(b"08"), None);
    }

    #[test]
    fn character_literals() {
        assert_eq!(char_literal(b"'a'"), Some(97));
        assert_eq!(char_literal(b"'\\n'"), Some(10));
        assert_eq!(char_literal(b"'\\x41'"), Some(65));
        assert_eq!(char_literal(b"'\\101'"), Some(65));
        assert_eq!(char_literal(b"'ab'"), None);
        assert_eq!(char_literal(b"L'a'"), None);
    }
}
