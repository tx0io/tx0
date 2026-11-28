use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;

/// `class Marker {}` says the same as `class Marker`; the empty braces can go.
pub(crate) struct EmptyClassBody(RuleInfo);

impl EmptyClassBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-class-body",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a class, object or interface has an empty body `{}`",
        ))
    }
}

impl Default for EmptyClassBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyClassBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [CLASS_DECL, OBJECT_DECL] {
            for decl in cx.nodes_of(kind) {
                let Some(body) = decl.child(CLASS_BODY) else { continue };
                if body.children().next().is_some() || body.tokens().count() != 2 {
                    continue;
                }
                let start = body
                    .first_token()
                    .and_then(tx0_syntax::SyntaxToken::prev_token)
                    .map_or(body.text_range().start, |t| t.text_range().end);
                let edit = tx0_diagnostics::Edit {
                    span: tx0_diagnostics::Span::new(start, body.text_range().end),
                    replacement: String::new(),
                };
                cx.report(body, "the body is empty")
                    .fix(Applicability::Safe, "remove the empty body", vec![edit])
                    .emit();
            }
        }
    }
}
