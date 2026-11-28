use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{DEFINE_DIRECTIVE, INCLUDE_DIRECTIVE, TRANSLATION_UNIT, UNDEF_DIRECTIVE};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::CONDITIONALS;

/// `#include "list.h"` written twice at the top level of a file: the second does nothing
/// if the header has a guard, and declares everything again if it has none.
///
/// Both must stand outside conditional directives and have no `#define` or `#undef`
/// between them, which would let a header be included again on purpose with other macros,
/// as X-macro lists are. The fix removes the second line.
pub(crate) struct DuplicateInclude(RuleInfo);

impl DuplicateInclude {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-include",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a header is included twice in the same file",
        ))
    }
}

impl Default for DuplicateInclude {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateInclude {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let Some(unit) = cx.nodes_of(TRANSLATION_UNIT).next() else { return };
        let mut seen: Vec<(Vec<u8>, tx0_syntax::SyntaxNode<'_>)> = Vec::new();
        for child in unit.children() {
            let kind = child.kind();
            if kind == DEFINE_DIRECTIVE || kind == UNDEF_DIRECTIVE || CONDITIONALS.contains(&kind) {
                seen.clear();
                if CONDITIONALS.contains(&kind) {
                    // Includes after a conditional are compared only with later ones.
                }
                continue;
            }
            if kind != INCLUDE_DIRECTIVE || scopes.regions().in_alternative(child.text_range().start) {
                continue;
            }
            let Some(header) = child.tokens().nth(2).map(|t| t.text().to_vec()) else { continue };
            if !header.ends_with(b".h>") && !header.ends_with(b".h\"") {
                continue;
            }
            if let Some((_, first)) = seen.iter().find(|(h, _)| *h == header) {
                let range = child.text_range();
                let end = if cx.text().as_bytes().get(range.end as usize) == Some(&b'\n') {
                    range.end + 1
                } else {
                    range.end
                };
                let name = String::from_utf8_lossy(&header).into_owned();
                cx.report(child, format!("{name} is already included above"))
                    .label(*first, "included here first")
                    .fix(
                        Applicability::Safe,
                        "remove the second include",
                        vec![Edit { span: Span::new(range.start, end), replacement: String::new() }],
                    )
                    .emit();
            } else {
                seen.push((header, child));
            }
        }
    }
}
