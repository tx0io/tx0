use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, SyntaxToken};
use tx0_ts::kind::{
    AS_KW, BINDING_ELEMENT, COLON, EQ, EXPORT_SPECIFIER, IDENT, IMPORT_SPECIFIER, NAME, OBJECT_PATTERN,
};

use super::info;

/// `import { a as a }`, `export { b as b }` and `const { c: c } = o` rename a name to
/// itself. The rename adds words without changing anything, and a reader looks twice to
/// make sure the two names are really equal.
///
/// The fix, which is safe, keeps the name once.
pub(crate) struct RenameToSameName(RuleInfo);

impl RenameToSameName {
    pub(crate) fn new() -> Self {
        Self(info(
            "rename-to-same-name",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "an import, export or pattern spells out a rename whose target equals its source",
        ))
    }
}

impl Default for RenameToSameName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RenameToSameName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found: Vec<(SyntaxNode<'_>, SyntaxToken<'_>, SyntaxToken<'_>)> = Vec::new();
        let specifiers: Vec<_> = cx.nodes_of(IMPORT_SPECIFIER).chain(cx.nodes_of(EXPORT_SPECIFIER)).collect();
        for specifier in specifiers {
            if specifier.child_token(AS_KW).is_none() {
                continue;
            }
            let tokens: Vec<_> = specifier.tokens().filter(|t| t.kind() != AS_KW).collect();
            if let [first, last] = tokens.as_slice()
                && first.text() == last.text()
                && first.kind() == IDENT
            {
                found.push((specifier, *first, *last));
            }
        }
        for element in cx.nodes_of(BINDING_ELEMENT) {
            if element.parent().is_none_or(|p| p.kind() != OBJECT_PATTERN)
                || element.child_token(COLON).is_none()
            {
                continue;
            }
            let Some(key) = element.child_token(IDENT) else { continue };
            let Some(name) = element.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) else {
                continue;
            };
            if key.text() == name.text()
                && element.child_token(EQ).is_none_or(|eq| eq.text_range().start > name.text_range().end)
            {
                found.push((element, key, name));
            }
        }
        found.sort_by_key(|(n, _, _)| n.id().0);
        for (node, first, last) in found {
            let name = String::from_utf8_lossy(first.text()).into_owned();
            let span = Span::new(first.text_range().end, last.text_range().end);
            cx.report(node, format!("`{name}` is renamed to itself"))
                .fix(
                    Applicability::Safe,
                    "keep the name once",
                    vec![Edit { span, replacement: String::new() }],
                )
                .emit();
        }
    }
}
