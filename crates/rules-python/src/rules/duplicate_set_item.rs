use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, LITERAL, NAME, SET_EXPR, STRING_LIT, TUPLE_EXPR, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use std::collections::BTreeSet;

use crate::syntax::{one_line, string_value, unparen};

/// `{"read", "write", "read"}`: a set keeps one of equal members, so the second is lost.
/// It was usually meant to be another value.
///
/// Compared are members written as literals, names and attribute chains, by their
/// tokens, and strings by their value, so `'a'` and `"a"` are the same.
pub(crate) struct DuplicateSetItem(RuleInfo);

impl DuplicateSetItem {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-set-item",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a set display lists the same member twice",
        ))
    }
}

impl Default for DuplicateSetItem {
    fn default() -> Self {
        Self::new()
    }
}

fn comparable(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    let kind = node.kind();
    if [LITERAL, NAME, STRING_LIT].contains(&kind) {
        return kind != STRING_LIT || string_value(node).is_some();
    }
    if kind == ATTRIBUTE_EXPR || kind == UNARY_EXPR || kind == TUPLE_EXPR {
        return node.children().all(comparable);
    }
    false
}

/// What a member is compared by: the value of a string, or the significant tokens of
/// anything else, each with its kind.
fn key(node: SyntaxNode<'_>) -> Vec<u8> {
    let node = unparen(node);
    if let Some(value) = (node.kind() == STRING_LIT).then(|| string_value(node)).flatten() {
        let mut key = vec![0, u8::from(value.bytes)];
        key.extend(value.value);
        return key;
    }
    let mut key = vec![1];
    for token in node.tokens().filter(|t| !t.text().is_empty()) {
        key.extend(token.kind().raw().to_le_bytes());
        key.extend(token.text());
        key.push(0xff);
    }
    key
}

impl Rule for DuplicateSetItem {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SET_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for set in cx.nodes_of(SET_EXPR) {
            let mut seen: BTreeSet<Vec<u8>> = BTreeSet::new();
            for member in set.children().filter(|m| comparable(*m)) {
                if !seen.insert(key(member)) {
                    let shown = one_line(cx, member);
                    cx.report(member, format!("`{shown}` is already in this set")).emit();
                }
            }
        }
    }
}
