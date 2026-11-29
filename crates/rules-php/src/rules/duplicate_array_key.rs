use std::borrow::Cow;
use std::collections::HashMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ARRAY_ELEMENT, ARRAY_EXPR, ASSIGN_EXPR, FAT_ARROW, FOREACH_STMT, LITERAL, STRING};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{int_value, string_value, unparen};

/// `['id' => 1, 'name' => $n, 'id' => 2]`: when an array literal names the same key twice,
/// the later value silently replaces the earlier one. Keys are compared as PHP compares
/// them: the string `'1'` and the integer `1` are the same key.
pub(crate) struct DuplicateArrayKey(RuleInfo);

impl DuplicateArrayKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-array-key",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an array literal gives the same key twice",
        ))
    }
}

/// The key as PHP stores it, for literal keys: decimal integer strings become integers.
#[derive(PartialEq, Eq, Hash)]
enum Key<'a> {
    Int(i64),
    /// The value of a string, borrowed from the tree when it has no escapes.
    Str(Cow<'a, [u8]>),
}

fn key(node: SyntaxNode<'_>) -> Option<Key<'_>> {
    if let Some(n) = int_value(node) {
        return Some(Key::Int(n));
    }
    let integer = |s: &[u8]| {
        // Only the integer's own decimal form: no sign but `-`, no leading zeros, no spaces.
        let digits = s.strip_prefix(b"-").unwrap_or(s);
        let canonical = !digits.is_empty()
            && digits.iter().all(u8::is_ascii_digit)
            && (digits == b"0" || digits[0] != b'0')
            && s != b"-0";
        if !canonical {
            return None;
        }
        std::str::from_utf8(s).ok()?.parse::<i64>().ok()
    };
    if let Some(raw) = plain_string(node) {
        return Some(integer(raw).map_or(Key::Str(Cow::Borrowed(raw)), Key::Int));
    }
    let s = string_value(node)?;
    Some(integer(s.as_bytes()).map_or_else(|| Key::Str(Cow::Owned(s.into_bytes())), Key::Int))
}

/// The body of a string literal in which no byte is escaped, borrowed from the tree.
fn plain_string(node: SyntaxNode<'_>) -> Option<&[u8]> {
    let node = unparen(node);
    if node.kind() != LITERAL {
        return None;
    }
    let token = node.first_token()?;
    if token.kind() != STRING {
        return None;
    }
    let text = token.text();
    let ([b'\'', body @ .., b'\''] | [b'"', body @ .., b'"']) = text else { return None };
    (!body.contains(&b'\\') && std::str::from_utf8(body).is_ok()).then_some(body)
}

/// Whether the array is the target of a destructuring assignment, where keys select
/// values and may repeat.
fn destructuring(array: SyntaxNode<'_>) -> bool {
    let mut node = array;
    while let Some(parent) = node.parent() {
        match parent.kind() {
            ARRAY_ELEMENT | ARRAY_EXPR => node = parent,
            ASSIGN_EXPR => return parent.first_child() == Some(node),
            FOREACH_STMT => return parent.first_child() != Some(node),
            _ => return false,
        }
    }
    false
}

impl Rule for DuplicateArrayKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // The first element of each key in the array; a map, since generated arrays can
        // have tens of thousands of keys.
        let mut seen: HashMap<Key<'_>, SyntaxNode<'_>> = HashMap::new();
        for array in cx.nodes_of(ARRAY_EXPR) {
            if destructuring(array) {
                continue;
            }
            seen.clear();
            for element in array.children().filter(|e| e.kind() == ARRAY_ELEMENT) {
                if element.child_token(FAT_ARROW).is_none() {
                    continue;
                }
                let Some(k) = element.first_child().and_then(key) else { continue };
                if let Some(first) = seen.get(&k) {
                    let text = String::from_utf8_lossy(element.first_child().map_or(&[][..], |c| c.text()))
                        .into_owned();
                    cx.report(element, format!("the key {text} is given twice in this array"))
                        .label(*first, "first given here")
                        .note("the later value replaces the earlier one")
                        .emit();
                } else {
                    seen.insert(k, element);
                }
            }
        }
    }
}
