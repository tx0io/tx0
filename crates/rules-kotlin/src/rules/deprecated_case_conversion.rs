use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// These functions use the default locale, so `"title".toUpperCase()` gives `"TİTLE"` on a
/// device set to Turkish, which breaks comparisons, keys and protocol text. The standard
/// library deprecates them in favor of `uppercase()`, `lowercase()` and `replaceFirstChar`,
/// which use the invariant locale, or take a locale for text meant for people.
///
/// The fix writes the replacement that the standard library names in its deprecation. It is
/// unsafe: the result no longer follows the default locale.
pub(crate) struct DeprecatedCaseConversion(RuleInfo);

impl DeprecatedCaseConversion {
    pub(crate) fn new() -> Self {
        Self(info(
            "locale-dependent-case-conversion",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`toUpperCase`, `toLowerCase`, `capitalize` or `decapitalize` converts case by the default locale",
        ))
    }
}

impl Default for DeprecatedCaseConversion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeprecatedCaseConversion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            let replacement = match name {
                "toUpperCase" => "uppercase()",
                "toLowerCase" => "lowercase()",
                "capitalize" => "replaceFirstChar { it.titlecase() }",
                "decapitalize" => "replaceFirstChar { it.lowercase() }",
                _ => continue,
            };
            if call.arg_count() != 0 || call.receiver().is_none() || !call.lambdas().is_empty() {
                continue;
            }
            let Some(token) = call.callee.last_token() else { continue };
            let edit = Edit {
                span: Span::new(token.text_range().start, node.text_range().end),
                replacement: replacement.to_owned(),
            };
            cx.report(call.callee, format!("`{name}()` depends on the default locale"))
                .note(format!("use `{replacement}`"))
                .fix(Applicability::Unsafe, format!("use `{replacement}`"), vec![edit])
                .emit();
        }
    }
}
