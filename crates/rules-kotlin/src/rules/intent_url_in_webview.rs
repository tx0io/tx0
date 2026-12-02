use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, VarKind};
use crate::syntax::*;

/// `webView.loadUrl(intent.getStringExtra("url")!!)` opens whatever address the intent
/// carries. When another app can start the activity, it chooses the page, which then runs
/// with the settings of this web view: its JavaScript bridges, its file access and the
/// cookies of the app (CWE-939). A check of the host, or a fixed address with the value only
/// as a parameter, keeps the choice in the app.
///
/// Reported is `loadUrl` with one argument that is read from the intent of the activity in
/// the same function: `intent.getStringExtra`, `intent.data`, `intent.dataString`,
/// `intent.extras?.getString` and their `getIntent()` forms, also through local `val`s,
/// `!!`, `?:`, `toString()` and string templates. A value that the function reads in the
/// condition of an `if` or `when`, or in `require` or `check`, counts as checked; a test for
/// `null` alone does not. Whether the activity is exported is in the manifest, which the rule
/// does not read, so it is strict.
pub(crate) struct IntentUrlInWebview(RuleInfo);

impl IntentUrlInWebview {
    pub(crate) fn new() -> Self {
        Self(info(
            "intent-url-in-webview",
            Tier::Strict,
            Level::Warning,
            &["security", "android", "cwe-939"],
            "a web view loads an address taken from the intent that started the activity",
        ))
    }
}

impl Default for IntentUrlInWebview {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IntentUrlInWebview {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("loadUrl") || !cx.text_has("ntent") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in calls_named(cx, &["loadUrl"]) {
            if call.receiver().is_none() || call.arg_count() != 1 {
                continue;
            }
            let Some(&arg) = call.args().first() else { continue };
            if let Some(source) = from_intent(&scopes, arg, 4) {
                found.push((arg, text(source).split_whitespace().collect::<Vec<_>>().join(" ")));
            }
        }
        for (arg, source) in found {
            cx.report(arg, format!("the web view loads an address from the intent (`{source}`) without a check"))
                .note("check the host against the ones the app means to show, or build the address from a fixed one")
                .emit();
        }
    }
}

/// The read of the intent that an expression carries, if any.
fn from_intent<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'a>, depth: usize) -> Option<SyntaxNode<'a>> {
    if depth == 0 {
        return None;
    }
    let expr = unparen(expr);
    match expr.kind() {
        NAME_REF => {
            let var = scopes.var_of(expr)?;
            if var.kind != VarKind::Local || var.mutable || checked(scopes, &var.reads) {
                return None;
            }
            from_intent(scopes, initializer(scopes.node(var.decl))?, depth - 1)
        }
        STRING_TEMPLATE => expr
            .children()
            .filter(|c| matches!(c.kind(), SHORT_TEMPLATE | LONG_TEMPLATE))
            .find_map(|t| t.children().find_map(|e| from_intent(scopes, e, depth - 1)))
            // Only an address that the value starts: after a fixed scheme and host it is a path.
            .filter(|_| starts_with_value(expr)),
        BINARY_EXPR => {
            let op = operator(expr)?;
            let (left, _) = operands(expr)?;
            matches!(op.kind(), ELVIS).then(|| from_intent(scopes, left, depth - 1)).flatten()
        }
        POSTFIX_EXPR if expr.child_tokens().any(|t| t.kind() == BANG2) => {
            from_intent(scopes, expr.first_child()?, depth)
        }
        CALL_EXPR | DOT_EXPR | SAFE_EXPR => {
            if reads_intent(expr) {
                return Some(expr);
            }
            let call = Call::of(expr)?;
            if matches!(call.name(), Some("toString" | "trim")) {
                return from_intent(scopes, call.receiver()?, depth - 1);
            }
            None
        }
        _ => None,
    }
}

/// Whether a template starts with a value rather than with fixed text.
fn starts_with_value(template: SyntaxNode<'_>) -> bool {
    let written = text(template).trim_start_matches('"');
    written.starts_with('$')
}

/// Whether an expression reads the intent of the activity: `intent.getStringExtra(...)`,
/// `intent.data`, `intent.dataString`, `intent.extras?.getString(...)` and the same on
/// `getIntent()` or `activity?.intent`.
fn reads_intent(expr: SyntaxNode<'_>) -> bool {
    let written: String = text(expr).chars().filter(|c| !c.is_whitespace()).collect();
    let written = written.replace("?.", ".").replace("!!.", ".");
    let rest = ["requireActivity().intent.", "activity.intent.", "getIntent().", "intent."]
        .iter()
        .find_map(|prefix| written.strip_prefix(prefix));
    let Some(rest) = rest else { return false };
    ["getStringExtra(", "data", "dataString", "extras.getString(", "getCharSequenceExtra("]
        .iter()
        .any(|member| rest.starts_with(member))
}

/// Whether the function checks the value: reads it in the condition of an `if`, the subject
/// or a condition of a `when`, or the arguments of `require` or `check`. A test for `null`
/// alone checks nothing about the address.
fn checked(scopes: &Scopes<'_>, reads: &[tx0_syntax::NodeId]) -> bool {
    reads.iter().any(|&r| {
        let read = scopes.node(r);
        let null_test = read.parent().is_some_and(|p| {
            p.kind() == BINARY_EXPR
                && operator(p).is_some_and(|op| matches!(op.kind(), EQ2 | NEQ))
                && operands(p).is_some_and(|(l, r)| is_literal(l, &[NULL_KW]) || is_literal(r, &[NULL_KW]))
        });
        !null_test
            && read.ancestors().take_while(|a| !matches!(a.kind(), FUN_DECL | BLOCK | LAMBDA_EXPR)).any(|a| {
                match a.kind() {
                    WHEN_SUBJECT | WHEN_CONDITION => true,
                    CALL_EXPR => {
                        Call::of(a).and_then(Call::name).is_some_and(|n| matches!(n, "require" | "check"))
                    }
                    _ => a.parent().is_some_and(|p| {
                        p.kind() == IF_EXPR && if_condition(p).is_some_and(|c| c.id() == a.id())
                    }),
                }
            })
    })
}
