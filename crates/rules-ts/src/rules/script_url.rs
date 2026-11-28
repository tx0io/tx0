use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ASSIGN_EXPR, JSX_ATTRIBUTE, NAME_REF};

use super::info;
use crate::jsx::{attribute_name, expression_value, string_value};
use crate::syntax::{member, operation, recovered, string_constant, unparen};

/// `<a href="javascript:void(0)">`, `location.href = "javascript:" + code`: a
/// `javascript:` URL runs its text as code when followed. It is a form of `eval`, it is
/// blocked by content security policies, and React warns that it will stop rendering such
/// URLs. A button with a click handler does the same without a URL.
///
/// Reported are string literals that start with `javascript:`, ignoring case and leading
/// spaces, given to the JSX attributes `href`, `src`, `action` and `formAction`, or
/// assigned, alone or at the start of a concatenation, to `location` or to a member named
/// `href`, `src`, `action` or `location`. Other strings, as those a sanitizer compares
/// URLs with, are left alone.
pub(crate) struct ScriptUrl(RuleInfo);

impl ScriptUrl {
    pub(crate) fn new() -> Self {
        Self(info(
            "script-url",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-79"],
            "a `javascript:` URL runs its text as code when it is followed",
        ))
    }
}

impl Default for ScriptUrl {
    fn default() -> Self {
        Self::new()
    }
}

fn script(url: &str) -> bool {
    url.trim_start().to_ascii_lowercase().starts_with("javascript:")
}

impl Rule for ScriptUrl {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[JSX_ATTRIBUTE, ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for attr in cx.nodes_of(JSX_ATTRIBUTE) {
            if !matches!(attribute_name(attr).as_deref(), Some("href" | "src" | "action" | "formAction")) {
                continue;
            }
            if string_value(attr).is_some_and(|v| script(&v)) && !recovered(attr) {
                cx.report(attr, "this `javascript:` URL runs code when followed").emit();
            }
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|o| o.operator == "=") else { continue };
            let target = member(op.left).map(|(_, n)| n);
            let named = matches!(target, Some("href" | "src" | "action" | "location"))
                || (op.left.kind() == NAME_REF && op.left.text() == b"location");
            let value = unparen(op.right);
            let value = operation(value).filter(|o| o.operator == "+").map_or(value, |o| unparen(o.left));
            if named && string_constant(value).is_some_and(|v| script(&v)) && !recovered(assign) {
                cx.report(assign, "this `javascript:` URL runs code when followed").emit();
            }
        }
        for attr in cx.nodes_of(JSX_ATTRIBUTE) {
            if !matches!(attribute_name(attr).as_deref(), Some("href" | "src" | "action" | "formAction")) {
                continue;
            }
            let value = expression_value(attr).map(unparen);
            if value.and_then(string_constant).is_some_and(|v| script(&v)) && !recovered(attr) {
                cx.report(attr, "this `javascript:` URL runs code when followed").emit();
            }
        }
    }
}
