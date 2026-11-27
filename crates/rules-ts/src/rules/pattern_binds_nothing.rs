use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{ARRAY_PATTERN, BINDING_ELEMENT, DECLARATOR, OBJECT_PATTERN, PARAM};

use super::info;
use crate::syntax::recovered;

/// `const { options: {} } = config` or `const [] = list`: a destructuring pattern with
/// nothing in it binds no names. Nested inside another pattern, it is usually a default
/// value written with `:` instead of `=`, as `{ options = {} }` was meant.
///
/// Empty patterns that are a whole parameter, as `function Page({}: Props)`, are a common
/// way to say that an argument is ignored and are left alone.
pub(crate) struct PatternBindsNothing(RuleInfo);

impl PatternBindsNothing {
    pub(crate) fn new() -> Self {
        Self(info(
            "pattern-binds-nothing",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an empty `{}` or `[]` in a declaration binds no name",
        ))
    }
}

impl Default for PatternBindsNothing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PatternBindsNothing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [OBJECT_PATTERN, ARRAY_PATTERN] {
            for pattern in cx.nodes_of(kind) {
                if pattern.children().next().is_some() || !reported_place(pattern) || recovered(pattern) {
                    continue;
                }
                let shape = if kind == OBJECT_PATTERN { "{}" } else { "[]" };
                cx.report(pattern, format!("the pattern `{shape}` binds nothing"))
                    .note("a default value is written with `=`, as in `{ options = {} }`")
                    .emit();
            }
        }
    }
}

/// Whether an empty pattern is in a variable declaration or nested in another pattern,
/// rather than a whole parameter.
fn reported_place(pattern: SyntaxNode<'_>) -> bool {
    match pattern.parent() {
        Some(parent) if parent.kind() == BINDING_ELEMENT => true,
        Some(parent) if parent.kind() == DECLARATOR => parent.parent().is_some_and(|p| p.kind() != PARAM),
        _ => false,
    }
}
