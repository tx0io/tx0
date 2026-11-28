use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_diagnostics::Edit;
use tx0_diagnostics::Span;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `{ it -> it.name }` declares what `{ it.name }` has implicitly.
pub(crate) struct ExplicitIt(RuleInfo);

impl ExplicitIt {
    pub(crate) fn new() -> Self {
        Self(info(
            "explicit-it-parameter",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a lambda names its only parameter `it`, which it is called anyway",
        ))
    }
}

impl Default for ExplicitIt {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExplicitIt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for params in cx.nodes_of(LAMBDA_PARAMS) {
            let all: Vec<_> = params.children().filter(|c| c.kind() == PARAM).collect();
            let [param] = all.as_slice() else { continue };
            if param.child(NAME).is_none_or(|n| n.text() != b"it") || declared_type(*param).is_some() {
                continue;
            }
            let Some(lambda) = params.parent() else { continue };
            let Some(arrow) = lambda.child_token(ARROW) else { continue };
            let mut end = arrow.text_range().end;
            if let Some(next) = arrow.next_token() {
                let gap = next.text_range().start;
                let spaces = cx.text().get(end as usize..gap as usize).unwrap_or("");
                if !spaces.contains('\n') {
                    end = gap;
                }
            }
            cx.report(params, "`it` is the implicit name of the parameter already")
                .fix(
                    Applicability::Safe,
                    "remove `it ->`",
                    vec![Edit {
                        span: Span::new(params.text_range().start, end),
                        replacement: String::new(),
                    }],
                )
                .emit();
        }
    }
}
