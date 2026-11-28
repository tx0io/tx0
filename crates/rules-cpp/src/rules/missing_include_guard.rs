use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{DEFINE_DIRECTIVE, IF_DIRECTIVE, IFNDEF_DIRECTIVE, PRAGMA_DIRECTIVE, TRANSLATION_UNIT};
use tx0_rule::{Context, Rule};

use super::info;

/// A header without a guard declares everything again when it is included twice, which
/// fails for type definitions. `#ifndef NAME_H` and `#define NAME_H` around the contents,
/// or `#pragma once`, include it once.
///
/// The first directive must be `#ifndef` or `#if !defined` followed by a `#define`, or
/// some directive must be `#pragma once`; headers without declarations are left alone.
pub(crate) struct MissingIncludeGuard(RuleInfo);

impl MissingIncludeGuard {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-include-guard",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a header has no include guard and no `#pragma once`",
        ))
    }
}

impl Default for MissingIncludeGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MissingIncludeGuard {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::has_extension(cx.path(), "h") {
            return;
        }
        let Some(unit) = cx.nodes_of(TRANSLATION_UNIT).next() else { return };
        let children: Vec<_> = unit.children().collect();
        let pragma = children.iter().any(|c| c.kind() == PRAGMA_DIRECTIVE && cx.text_of(*c).contains("once"));
        let mut directives = children
            .iter()
            .filter(|c| crate::syntax::is_directive(c.kind()) && c.kind() != tx0_cpp::kind::LINE_DIRECTIVE);
        let guarded = match (directives.next(), directives.next()) {
            (Some(first), Some(second)) => {
                let opens = first.kind() == IFNDEF_DIRECTIVE
                    || (first.kind() == IF_DIRECTIVE && cx.text_of(*first).contains("defined"));
                opens && second.kind() == DEFINE_DIRECTIVE
            }
            _ => false,
        };
        let declares = children.iter().any(|c| !crate::syntax::is_directive(c.kind()));
        if pragma || guarded || !declares {
            return;
        }
        let Some(first) = children.iter().find(|c| !crate::syntax::is_directive(c.kind())) else { return };
        let Some(token) = first.first_token() else { return };
        let range = token.text_range();
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            String::new(),
            "this header has no include guard",
        )
        .note("wrap it in `#ifndef NAME_H` / `#define NAME_H` / `#endif`, or add `#pragma once`")
        .emit();
    }
}
