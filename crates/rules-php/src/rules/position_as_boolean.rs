use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, calls, int_value, literal_keyword};

/// `if (strpos($haystack, $needle))`: `strpos` and its relatives return the position of a
/// match, or `false` when there is none. A match at the very start is position 0, which
/// is falsy, so a truth test, `!`, or a loose comparison with `false` or `0` takes a match
/// at the start for no match. `array_search` returns the key, which is 0 for the first
/// element of a list, and has the same trap. `=== false` and `!== false` compare
/// correctly.
pub(crate) struct PositionAsBoolean(RuleInfo);

impl PositionAsBoolean {
    pub(crate) fn new() -> Self {
        Self(info(
            "position-as-boolean",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a string position or array key that can be 0 is tested for truth",
        ))
    }
}

const POSITION: [&str; 9] = [
    "strpos",
    "stripos",
    "strrpos",
    "strripos",
    "mb_strpos",
    "mb_stripos",
    "mb_strrpos",
    "mb_strripos",
    "array_search",
];

/// How the call's result is used as a boolean, if it is.
fn misuse(call: SyntaxNode<'_>) -> Option<&'static str> {
    let mut node = call;
    while let Some(parent) = node.parent() {
        if parent.kind() != PAREN_EXPR {
            break;
        }
        node = parent;
    }
    let parent = node.parent()?;
    match parent.kind() {
        IF_STMT | ELSEIF_CLAUSE | WHILE_STMT if parent.first_child() == Some(node) => {
            Some("used as a condition")
        }
        DO_STMT if parent.children().nth(1) == Some(node) => Some("used as a condition"),
        // `strpos(...) ?: $default` treats 0 like `false` on purpose.
        CONDITIONAL_EXPR if parent.first_child() == Some(node) && parent.children().count() == 3 => {
            Some("used as a condition")
        }
        PREFIX_EXPR if parent.first_token().is_some_and(|t| t.kind() == BANG) => Some("negated with `!`"),
        BINARY_EXPR => {
            let op = parent.child_tokens().next()?.kind();
            match op {
                AMP2 | PIPE2 | AND_KW | OR_KW | XOR_KW => Some("used as a condition"),
                EQ2 | NEQ => {
                    let other = parent.children().find(|c| *c != node)?;
                    let falsy = matches!(literal_keyword(other), Some(FALSE_KW | NULL_KW))
                        || int_value(other) == Some(0);
                    falsy.then_some("compared loosely with a falsy value")
                }
                _ => None,
            }
        }
        _ => None,
    }
}

impl Rule for PositionAsBoolean {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<Call<'_>> = calls(cx).filter(|c| POSITION.contains(&c.name())).collect();
        for call in found {
            let Some(how) = misuse(call.node) else { continue };
            let name = call.name().to_owned();
            let what = if name == "array_search" {
                "a key, 0 for the first element,"
            } else {
                "a position, 0 for a match at the start,"
            };
            cx.report(call.node, format!("the result of `{name}` is {how}"))
                .note(format!("`{name}` returns {what} or `false`; compare with `!== false` or `=== false`"))
                .emit();
        }
    }
}
