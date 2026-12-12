use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ANNOTATION, ARG_LIST, ARRAY_INIT, BINARY_EXPR, CLASS_TYPE, DECLARATOR, DIM_EXPR, ENUM_CONSTANT,
    FIELD_DECL, FINAL_KW, FLOAT_LITERAL, INT_LITERAL, LITERAL, LOCAL_VAR_DECL, METHOD_DECL, MINUS,
    NAME_TOKENS, NEW_EXPR, PREFIX_EXPR, SWITCH_LABEL,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{has_modifier, name_of};
use crate::syntax::{Call, operation};

/// A number such as `86400` or `0.15` in the middle of code says nothing about what it
/// stands for, and when it changes, every copy has to be found. A named constant says what
/// it is and keeps it in one place.
///
/// Not reported are numbers whose meaning is plain where they stand:
///
/// - the integers from 0 to 10, 16, 32, 64, 100, 128, 255, 256, 1000 and 1024, and 0.5,
///   also negated and in their floating-point forms;
/// - integers written in hexadecimal, octal or binary, which are bit patterns, and the
///   right side of a shift or a bitwise operator;
/// - numbers that initialize a `final` field or local variable, which names them;
/// - numbers in annotations, `case` labels, enum constant arguments, array sizes and array
///   initializers, and the capacity given to a new collection, buffer or builder;
/// - arguments of assertions, as in `assertEquals(3, list.size())` or `hasSize(3)`;
/// - numbers inside `hashCode` methods, where multipliers such as 31 are customary.
pub(crate) struct MagicNumber(RuleInfo);

impl MagicNumber {
    pub(crate) fn new() -> Self {
        Self(info(
            "inline-numeric-literal",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a numeric literal other than a small common one is written inline instead of named",
        ))
    }
}

impl Default for MagicNumber {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MagicNumber {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        let mut exempt_at = None;
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token() else { continue };
            if (token.kind() != INT_LITERAL && token.kind() != FLOAT_LITERAL) || plain(token.text()) {
                continue;
            }
            let negative =
                literal.parent().filter(|p| p.kind() == PREFIX_EXPR && p.child_token(MINUS).is_some());
            let number = negative.unwrap_or(literal);
            let tree = cx.tree();
            if !exempt_at.get_or_insert_with(|| exempt(tree))[number.id().0 as usize] {
                found.push(number);
            }
        }
        for number in found {
            let text = cx.text_of(number).to_owned();
            cx.report(number, format!("the number `{text}` is written inline")).emit();
        }
    }
}

/// The numbers that are left alone wherever they stand, without separators and suffixes.
const PLAIN: [&[u8]; 21] = [
    b"0", b"1", b"2", b"3", b"4", b"5", b"6", b"7", b"8", b"9", b"10", b"16", b"32", b"64", b"100", b"128",
    b"255", b"256", b"1000", b"1024", b"0.5",
];

/// Whether a literal's text is a number whose meaning is plain, or a bit pattern.
fn plain(text: &[u8]) -> bool {
    let radix =
        text.len() > 1 && text[0] == b'0' && matches!(text[1], b'x' | b'X' | b'b' | b'B' | b'0'..=b'7');
    if radix && !text.iter().any(|b| matches!(b, b'.' | b'e' | b'E' | b'p' | b'P')) {
        return true;
    }
    let mut digits = [0u8; 8];
    let mut len = 0;
    for &b in text {
        if matches!(b, b'_' | b'l' | b'L' | b'f' | b'F' | b'd' | b'D') {
            continue;
        }
        if len == digits.len() {
            return false;
        }
        digits[len] = b;
        len += 1;
    }
    let mut value = &digits[..len];
    if let Some(whole) = value.strip_suffix(b".0").or_else(|| value.strip_suffix(b".")) {
        value = whole;
    }
    if value.first() == Some(&b'.') {
        return value == b".5";
    }
    PLAIN.contains(&value)
}

/// For every node, by node id, whether a number there stands where numbers are customary,
/// or where it gets a name anyway: the answer for a node is that of its parent unless the
/// parent settles it, so one pass over the tree answers for all, where a walk up from each
/// number would take time in the square of an `else if` chain.
fn exempt(tree: &tx0_syntax::SyntaxTree) -> Vec<bool> {
    tx0_syntax::shape::inherited(tree, false, |child, &above| {
        child.parent().is_some_and(|a| settles(a, child).unwrap_or(above))
    })
}

/// Whether `a`, the parent of `child`, makes a number in `child` exempt or not, if it decides.
fn settles(a: SyntaxNode<'_>, child: SyntaxNode<'_>) -> Option<bool> {
    let kind = a.kind();
    if [ANNOTATION, SWITCH_LABEL, ENUM_CONSTANT, DIM_EXPR, ARRAY_INIT].contains(&kind) {
        return Some(true);
    }
    if kind == BINARY_EXPR
        && operation(a)
            .is_some_and(|o| o.right == child && matches!(o.operator, "<<" | ">>" | ">>>" | "&" | "|" | "^"))
    {
        return Some(true);
    }
    if kind == DECLARATOR
        && a.parent()
            .filter(|p| p.kind() == FIELD_DECL || p.kind() == LOCAL_VAR_DECL)
            .is_some_and(|d| has_modifier(d, FINAL_KW))
    {
        return Some(true);
    }
    if kind == ARG_LIST {
        let owner = a.parent();
        if owner.is_some_and(|o| o.kind() == NEW_EXPR && makes_container(o))
            || owner.and_then(Call::of).is_some_and(|c| assertion(c.name.text()))
        {
            return Some(true);
        }
    }
    if kind == METHOD_DECL {
        return Some(name_of(a) == Some("hashCode"));
    }
    None
}

/// Whether an instance creation makes a collection, buffer, stream or builder, whose number
/// argument is a capacity or a size.
fn makes_container(new: SyntaxNode<'_>) -> bool {
    let class = new
        .child(CLASS_TYPE)
        .and_then(|t| t.child_tokens().filter(|t| NAME_TOKENS.contains(t.kind())).last());
    class.is_some_and(|c| {
        let name = c.text();
        [&b"List"[..], b"Map", b"Set", b"Queue", b"Deque", b"Builder", b"Buffer", b"Stream", b"Vector"]
            .iter()
            .any(|suffix| name.ends_with(suffix))
    })
}

/// Whether a method name is that of an assertion of a test library.
fn assertion(name: &[u8]) -> bool {
    name.starts_with(b"assert")
        || name.starts_with(b"is")
        || name.starts_with(b"has")
        || matches!(name, b"equalTo" | b"closeTo" | b"containsExactly" | b"times" | b"expect")
}
