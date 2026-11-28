use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// In `mapOf("a" to 1, "a" to 2)` the second pair replaces the first; in `setOf(1, 1)` the
/// copy disappears. Either the key was meant to be another one or the line is a leftover.
pub(crate) struct DuplicateCollectionKey(RuleInfo);

impl DuplicateCollectionKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-key-in-literal-map",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`mapOf` or `setOf` lists the same literal key or element twice, so one of them is lost",
        ))
    }
}

impl Default for DuplicateCollectionKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateCollectionKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            let pairs = matches!(name, "mapOf" | "mutableMapOf" | "hashMapOf" | "linkedMapOf");
            let elements = matches!(name, "setOf" | "mutableSetOf" | "hashSetOf" | "linkedSetOf");
            if !(pairs || elements) || call.callee.kind() != NAME_REF {
                continue;
            }
            let mut seen: Vec<&str> = Vec::new();
            for arg in call.args() {
                let key = if pairs {
                    let arg = unparen(arg);
                    if arg.kind() != BINARY_EXPR || operator(arg).is_none_or(|op| token_text(op) != "to") {
                        continue;
                    }
                    let Some((key, _)) = operands(arg) else { continue };
                    key
                } else {
                    arg
                };
                let literal = string_value(key).is_some()
                    || is_literal(key, &[INT_LITERAL, CHAR_LITERAL, TRUE_KW, FALSE_KW]);
                if !literal {
                    continue;
                }
                let written = text(key);
                if seen.contains(&written) {
                    let what = if pairs { "key" } else { "element" };
                    cx.report(key, format!("the {what} `{written}` is listed twice")).emit();
                } else {
                    seen.push(written);
                }
            }
        }
    }
}
