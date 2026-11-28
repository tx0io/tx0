use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FUNC_DECL, IDENT, PARAM_DECL, SHORT_VAR_DECL, VAR_SPEC};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxToken;

use super::info;
use crate::scope::{Decl, Scopes, Target};

/// `func parse_header()` or `max_size := 10`: Go names are written in mixed caps, as in
/// `parseHeader` and `maxSize`, throughout the standard library and the community, and
/// `golint`-style tools and readers expect it.
///
/// Function names and the names of local variables and parameters that contain an
/// underscore between letters or digits are reported. Test, benchmark, example and fuzz
/// functions in test files, whose names may separate cases with underscores, and names of
/// generated-looking constants in all caps are left alone, as are names of package-level
/// variables and constants, which often mirror external names.
pub(crate) struct UnderscoreName(RuleInfo);

impl UnderscoreName {
    pub(crate) fn new() -> Self {
        Self(info(
            "underscore-name",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a function or local variable is named with underscores instead of mixed caps",
        ))
    }
}

impl Default for UnderscoreName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnderscoreName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let test_file = cx.path().ends_with("_test.go");
        let mut found: Vec<(SyntaxToken<'_>, &str)> = Vec::new();
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(name) = function.child_token(IDENT) else { continue };
            let text = name.text();
            let test_function =
                ["Test", "Benchmark", "Example", "Fuzz"].iter().any(|p| text.starts_with(p.as_bytes()));
            if !(test_file && test_function) && text.contains(&b'_') {
                found.push((name, "function"));
            }
        }
        for kind in [VAR_SPEC, PARAM_DECL] {
            for decl in cx.nodes_of(kind) {
                if kind == VAR_SPEC && decl.ancestors().all(|a| a.kind() != FUNC_DECL) {
                    continue;
                }
                found.extend(
                    decl.child_tokens()
                        .filter(|t| t.kind() == IDENT && t.text().contains(&b'_'))
                        .map(|t| (t, "variable")),
                );
            }
        }
        for decl in cx.nodes_of(SHORT_VAR_DECL) {
            let Some(names) = decl.first_child() else { continue };
            for name in names.children() {
                // A name without an underscore is never reported.
                if !name.text().contains(&b'_') {
                    continue;
                }
                if matches!(scopes.resolve(name), Target::Decl(Decl { node, .. }) if node == decl) {
                    found.extend(name.first_token().map(|t| (t, "variable")));
                }
            }
        }
        found.sort_by_key(|(t, _)| t.text_range().start);
        for (token, what) in found {
            let text = String::from_utf8_lossy(token.text()).into_owned();
            let inner = text.trim_matches('_');
            let screaming = text.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
            if !inner.contains('_') || screaming {
                continue;
            }
            let range = token.text_range();
            let symbol = cx.tree().root().token_parent(token.id()).map(crate::symbol).unwrap_or_default();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                symbol,
                format!("the {what} name `{text}` uses underscores instead of mixed caps"),
            )
            .emit();
        }
    }
}
