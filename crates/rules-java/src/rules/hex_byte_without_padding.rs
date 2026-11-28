use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ARG_LIST, STRING_LITERAL};

use super::support::calls_named;
use crate::syntax::{Call, LOOPS};

/// `Integer.toHexString(b & 0xff)` gives `"a"` for 10, not `"0a"`. Appended byte by byte,
/// the digits run together and the string no longer says which bytes it holds: a digest
/// printed this way comes out too short.
///
/// Reported is `Integer.toHexString` of an expression masked with `0xff`, appended inside a
/// loop whose body pads nowhere: it has no string literal `"0"` and does not ask for a
/// length.
pub(crate) struct HexByteWithoutPadding(RuleInfo);

impl HexByteWithoutPadding {
    pub(crate) fn new() -> Self {
        Self(info(
            "hex-byte-without-padding",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "bytes are turned into hexadecimal with `Integer.toHexString` in a loop without padding, so bytes below 16 lose their leading zero",
        ))
    }
}

impl Default for HexByteWithoutPadding {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HexByteWithoutPadding {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["toHexString"]) {
            if call.receiver.is_none_or(|r| r.text() != b"Integer") || call.arg_count() != 1 {
                continue;
            }
            let masked = call
                .arguments()
                .next()
                .and_then(|a| crate::syntax::operation(crate::syntax::unparen(a)))
                .is_some_and(|op| {
                    op.operator == "&"
                        && (op.right.text().eq_ignore_ascii_case(b"0xff")
                            || op.left.text().eq_ignore_ascii_case(b"0xff"))
                });
            let appended = node
                .parent()
                .filter(|p| p.kind() == ARG_LIST)
                .and_then(tx0_syntax::SyntaxNode::parent)
                .and_then(Call::of)
                .is_some_and(|c| c.named("append"));
            if !masked || !appended {
                continue;
            }
            let Some(body) = crate::syntax::enclosing(node).find(|a| LOOPS.contains(&a.kind())) else {
                continue;
            };
            let pads = body.tokens().any(|t| {
                (t.kind() == STRING_LITERAL && t.text() == b"\"0\"")
                    || t.text() == b"length"
                    || t.text() == b"format"
            });
            if !pads {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "bytes below 16 lose their leading zero here").emit();
        }
    }
}
