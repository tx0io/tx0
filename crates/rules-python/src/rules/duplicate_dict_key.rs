use std::collections::BTreeMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    DICT_ENTRY, DICT_EXPR, FALSE_KW, FLOAT, INT, LITERAL, MINUS, NONE_KW, STRING_LIT, TRUE_KW, UNARY_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{one_line, string_value, unparen};

/// `{"a": 1, "a": 2}`: when a dict display gives the same key twice, the later value
/// replaces the earlier one, which is then written for nothing. Keys are compared as Python
/// compares them: strings and bytes by their values, so `'a'` and `"\x61"` are the same
/// key, and numbers by value, so `1`, `1.0` and `True` are too. Only constants are
/// compared; two names may hold different values.
pub(crate) struct DuplicateDictKey(RuleInfo);

impl DuplicateDictKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-dict-key",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a dict display gives the same key twice",
        ))
    }
}

impl Default for DuplicateDictKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateDictKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DICT_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for dict in cx.nodes_of(DICT_EXPR) {
            // A key can repeat only among two entries or more.
            if dict.children().filter(|n| n.kind() == DICT_ENTRY).nth(1).is_none() {
                continue;
            }
            let mut seen: BTreeMap<Key, SyntaxNode<'_>> = BTreeMap::new();
            for entry in dict.children().filter(|n| n.kind() == DICT_ENTRY) {
                let Some(node) = entry.first_child() else { continue };
                let Some(key) = key(node) else { continue };
                if let Some(&first) = seen.get(&key) {
                    let text = one_line(cx, node);
                    cx.report(node, format!("the key `{text}` is given again, so its earlier value is lost"))
                        .label(first, "first given here")
                        .emit();
                } else {
                    seen.insert(key, node);
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Str(Vec<u8>),
    Bytes(Vec<u8>),
    /// An integer, or a float with an integral value.
    Int(i128),
    /// The bits of a float that is not integral, which equal for equal values.
    Float(u64),
    None,
}

fn key(node: SyntaxNode<'_>) -> Option<Key> {
    let node = unparen(node);
    let kind = node.kind();
    if kind == STRING_LIT {
        let value = string_value(node)?;
        return Some(if value.bytes { Key::Bytes(value.value) } else { Key::Str(value.value) });
    }
    if kind == UNARY_EXPR && node.first_token()?.kind() == MINUS {
        return match number(node.first_child()?)? {
            Key::Int(n) => Some(Key::Int(-n)),
            Key::Float(bits) => Some(Key::Float((-f64::from_bits(bits)).to_bits())),
            _ => None,
        };
    }
    match node.first_token()?.kind() {
        k if k == NONE_KW => Some(Key::None),
        k if k == TRUE_KW => Some(Key::Int(1)),
        k if k == FALSE_KW => Some(Key::Int(0)),
        _ => number(node),
    }
}

/// The value of an integer or float literal.
fn number(node: SyntaxNode<'_>) -> Option<Key> {
    if node.kind() != LITERAL {
        return None;
    }
    let token = node.first_token()?;
    let text: String = String::from_utf8_lossy(token.text()).chars().filter(|&c| c != '_').collect();
    if token.kind() == INT {
        let lower = text.to_ascii_lowercase();
        let (digits, radix) = match lower.get(..2) {
            Some("0x") => (&lower[2..], 16),
            Some("0o") => (&lower[2..], 8),
            Some("0b") => (&lower[2..], 2),
            _ => (lower.as_str(), 10),
        };
        return i128::from_str_radix(digits, radix).ok().map(Key::Int);
    }
    if token.kind() != FLOAT {
        return None;
    }
    let value: f64 = text.parse().ok()?;
    // Integral floats equal the integers of the same value. The bound keeps the cast exact.
    #[allow(clippy::cast_possible_truncation)]
    if value.fract() == 0.0 && value.abs() < 1e18 {
        return Some(Key::Int(value as i128));
    }
    value.is_finite().then_some(Key::Float(value.to_bits()))
}
