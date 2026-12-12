use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, CALL_EXPR, LITERAL, NUMBER, PAREN_EXPR, STRING, SWITCH_STMT};

use super::info;
use crate::syntax::{arguments, callee, callee_name};

/// Characters such as emoji take two UTF-16 code units. `charCodeAt` returns one half of
/// such a pair and `String.fromCharCode` builds strings from halves, so text handling with
/// them breaks on those characters. `codePointAt` and `String.fromCodePoint` work on whole
/// characters.
///
/// Reported are calls of `charCodeAt` and of `String.fromCharCode`, except where code units
/// are what the code means: `charCodeAt` compared with a number or switched over, as lexers
/// do with ASCII codes, or called on a string literal, and `String.fromCharCode` of number
/// literals.
pub(crate) struct CodeUnitStringMethod(RuleInfo);

impl CodeUnitStringMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "code-unit-string-method",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`charCodeAt` or `String.fromCharCode` works on UTF-16 code units, which splits characters outside the basic plane",
        ))
    }
}

impl Default for CodeUnitStringMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CodeUnitStringMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("harCode") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let name = callee_name(call);
            let code_at = name == Some("charCodeAt");
            if !(code_at || callee(call).is_some_and(|c| c.text() == b"String.fromCharCode")) {
                continue;
            }
            let exact = if code_at {
                compared_with_number(call)
                    || callee(call).and_then(SyntaxNode::first_child).is_some_and(|r| is_literal(r, STRING))
            } else {
                let args = arguments(call);
                !args.is_empty() && args.iter().all(|a| is_literal(*a, NUMBER))
            };
            if !exact {
                let whole =
                    if name == Some("charCodeAt") { "`codePointAt`" } else { "`String.fromCodePoint`" };
                cx.report(call, format!("this works on UTF-16 code units; {whole} handles whole characters"))
                    .emit();
            }
        }
    }
}

/// Whether `node` is a literal whose token is of `kind`.
fn is_literal(node: SyntaxNode<'_>, kind: tx0_syntax::SyntaxKind) -> bool {
    node.kind() == LITERAL && node.first_token().is_some_and(|t| t.kind() == kind)
}

/// Whether the code unit `call` reads is compared with a number, or is the value a
/// `switch` tests: a code unit and a code point agree on every number below the surrogates.
fn compared_with_number(call: SyntaxNode<'_>) -> bool {
    let mut node = call;
    // Through parentheses and offsets by a fixed code, `c - 48` or `c - "a".charCodeAt(0)`.
    while let Some(parent) = node.parent().filter(|p| {
        p.kind() == PAREN_EXPR
            || (p.kind() == BINARY_EXPR
                && p.child_tokens().any(|t| matches!(t.text(), b"-" | b"+"))
                && p.children().any(|c| c != node && (is_literal(c, NUMBER) || literal_code(c))))
    }) {
        node = parent;
    }
    let Some(parent) = node.parent() else { return false };
    if parent.kind() == SWITCH_STMT {
        return true;
    }
    parent.kind() == BINARY_EXPR
        && parent
            .child_tokens()
            .any(|t| matches!(t.text(), b"==" | b"===" | b"!=" | b"!==" | b"<" | b"<=" | b">" | b">="))
        && parent.children().any(|c| c != node && (is_literal(c, NUMBER) || literal_code(c)))
}

/// Whether `node` is `"a".charCodeAt(0)`: the code of a character written in the source.
fn literal_code(node: SyntaxNode<'_>) -> bool {
    node.kind() == CALL_EXPR
        && callee_name(node) == Some("charCodeAt")
        && callee(node).and_then(SyntaxNode::first_child).is_some_and(|r| is_literal(r, STRING))
}
