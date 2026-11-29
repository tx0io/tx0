use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    DEFINE_DIRECTIVE, FLOAT_LITERAL, INT_LITERAL, MACRO_BODY, MACRO_PARAMS, NAME, STRING_LITERAL,
};
use tx0_rule::{Context, Rule};

use super::info;

/// `#define LIMIT 64` replaces the token everywhere, ignores namespaces and has no type, and
/// debuggers do not see it. `constexpr int limit = 64;` behaves like the literal and obeys the
/// language's rules. Macros used by the preprocessor itself, in `#if`, still need `#define`.
pub(crate) struct MacroForConstant(RuleInfo);

impl MacroForConstant {
    pub(crate) fn new() -> Self {
        Self(info(
            "macro-for-constant",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a macro stands for a number or string, where a `constexpr` variable would have a type and a scope",
        ))
    }
}

impl Default for MacroForConstant {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MacroForConstant {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("#define") && !cx.text_has("# define") {
            return;
        }
        // The lines of `#if` and `#elif`, collected once: searching the whole text for each
        // macro took time quadratic in the length of the file.
        let mut conditions: Option<String> = None;
        for directive in cx.nodes_of(DEFINE_DIRECTIVE) {
            if directive.child(MACRO_PARAMS).is_some() {
                continue;
            }
            let Some(body) = directive.child(MACRO_BODY) else { continue };
            let tokens: Vec<_> = body.tokens().filter(|t| !t.text().is_empty()).collect();
            let literal = match tokens.as_slice() {
                [t] => [INT_LITERAL, FLOAT_LITERAL, STRING_LITERAL].contains(&t.kind()),
                [minus, t] => minus.text() == b"-" && [INT_LITERAL, FLOAT_LITERAL].contains(&t.kind()),
                _ => false,
            };
            let Some(name) = directive.child(NAME) else { continue };
            if !literal {
                continue;
            }
            let written = String::from_utf8_lossy(name.text());
            let conditions = conditions.get_or_insert_with(|| {
                let mut lines = String::new();
                for l in cx.text().lines().map(str::trim_start) {
                    if l.starts_with("#if") || l.starts_with("#elif") {
                        lines.push_str(l);
                        lines.push('\n');
                    }
                }
                lines
            });
            tx0_budget::step(u32::try_from(conditions.len() / 64).unwrap_or(u32::MAX));
            // A name has no line break, so it is in one of the lines exactly when it is in
            // their concatenation.
            let referenced_by_preprocessor = conditions.contains(&*written);
            if referenced_by_preprocessor {
                continue;
            }
            cx.report(name, format!("the macro `{written}` stands for a constant"))
                .note("declare a `constexpr` variable instead")
                .emit();
        }
    }
}
