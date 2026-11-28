use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use crate::scope::{BindingKind, Scopes};

use super::info;

/// In many fonts `l` looks like `1` and `I`, and `O` like `0`, so `l = 1` or `O == 0` are easy
/// to misread. Checked are all names bound by assignment, `for`, `with`, `except`, a
/// parameter, `def` or `class`; uses of names bound elsewhere, such as attributes, are not.
pub(crate) struct AmbiguousName(RuleInfo);

impl AmbiguousName {
    pub(crate) fn new() -> Self {
        Self(info(
            "ambiguous-name",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a variable, parameter, function or class is named `l`, `O` or `I`",
        ))
    }
}

impl Default for AmbiguousName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AmbiguousName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for var in scopes.variables() {
            if !matches!(var.name, b"l" | b"O" | b"I") {
                continue;
            }
            for binding in scopes.bindings(var) {
                if matches!(binding.kind, BindingKind::Import | BindingKind::Delete) {
                    continue;
                }
                found.push((binding.name, binding.node));
                break;
            }
        }
        found.sort_by_key(|(name, _)| name.id());
        for (name, node) in found {
            let text = String::from_utf8_lossy(name.text()).into_owned();
            let range = name.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(node),
                format!("the name `{text}` is easy to confuse with a digit or another letter"),
            )
            .emit();
        }
    }
}
