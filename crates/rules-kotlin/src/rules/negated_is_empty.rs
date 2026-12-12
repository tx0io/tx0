use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `!items.isEmpty()` makes the reader undo a negation; `items.isNotEmpty()` says it
/// directly, and likewise `isNotBlank()` for `!text.isBlank()`. The fix is offered only
/// where the receiver is plainly a string, collection, map or array of the standard
/// library, which have the positive form; a class of the project may define only
/// `isEmpty()`.
pub(crate) struct NegatedIsEmpty(RuleInfo);

impl NegatedIsEmpty {
    pub(crate) fn new() -> Self {
        Self(info(
            "negated-emptiness-check",
            Tier::All,
            Level::Warning,
            &["style"],
            "`!x.isEmpty()` negates a check that has a positive form, `isNotEmpty()`",
        ))
    }
}

impl Default for NegatedIsEmpty {
    fn default() -> Self {
        Self::new()
    }
}

/// Text types of the standard library, which have `isNotEmpty()` and `isNotBlank()`.
const TEXTS: &[&str] = &["String", "CharSequence", "StringBuilder"];

/// Collections and maps of the standard library, which have `isNotEmpty()`.
const COLLECTIONS: &[&str] = &[
    "Collection",
    "MutableCollection",
    "List",
    "MutableList",
    "ArrayList",
    "Set",
    "MutableSet",
    "HashSet",
    "LinkedHashSet",
    "Map",
    "MutableMap",
    "HashMap",
    "LinkedHashMap",
    "ArrayDeque",
];

/// Whether a type of the standard library has `isNotEmpty()`: texts, collections, maps and
/// arrays.
fn has_is_not_empty(name: &str) -> bool {
    TEXTS.contains(&name) || COLLECTIONS.contains(&name) || ARRAYS.contains(&name)
}

/// Arrays of the standard library.
const ARRAYS: &[&str] = &[
    "Array",
    "IntArray",
    "LongArray",
    "ByteArray",
    "CharArray",
    "ShortArray",
    "FloatArray",
    "DoubleArray",
    "BooleanArray",
];

impl Rule for NegatedIsEmpty {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = crate::scope::Scopes::of(cx);
        for node in cx.nodes_of(PREFIX_EXPR) {
            if node.first_token().is_none_or(|t| t.kind() != BANG) {
                continue;
            }
            let Some(call) = node.first_child().and_then(Call::of) else { continue };
            let positive = match call.name() {
                Some("isEmpty") => "isNotEmpty",
                Some("isBlank") => "isNotBlank",
                _ => continue,
            };
            if call.arg_count() != 0 || call.callee.kind() != DOT_EXPR {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            let replacement = format!("{}.{positive}()", text(receiver));
            let standard = expr_type(&scopes, receiver).is_some_and(|known| {
                if positive == "isNotBlank" {
                    TEXTS.contains(&known.name.as_str())
                } else {
                    has_is_not_empty(&known.name)
                }
            });
            let report = cx.report(node, format!("`{positive}()` says this without the negation"));
            if standard {
                report
                    .fix(
                        Applicability::Safe,
                        format!("use `{positive}()`"),
                        vec![tx0_rule::replace(node, replacement)],
                    )
                    .emit();
            } else {
                report.emit();
            }
        }
    }
}
