use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::{FIELD_DECL, IMPORT_SPEC, LITERAL, STRING};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// A string that appears again and again, such as a key, a header name or a message, must
/// be changed in every place at once, and a typo in one copy goes unnoticed. A named
/// constant gives it one place and a name.
///
/// String literals of at least five characters that contain a letter are counted in each
/// file; import paths and struct tags are not counted. The fourth occurrence, and with it
/// every later one, is reported when the parameter `max_repeats` is 3, the default. Test
/// files, whose tables repeat values by nature, are left alone.
pub(crate) struct RepeatedStringLiteral(RuleInfo);

impl RepeatedStringLiteral {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "repeated-string-literal",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "the same string literal is written more times than the configured maximum in one file",
        );
        info.params = vec![Param {
            name: "max_repeats".to_owned(),
            default: ParamValue::Integer(3),
            description: "how often a string literal may appear in a file".to_owned(),
        }];
        Self(info)
    }
}

impl Default for RepeatedStringLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedStringLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().ends_with("_test.go") {
            return;
        }
        let max = usize::try_from(cx.integer("max_repeats")).unwrap_or(usize::MAX);
        let mut seen: std::collections::BTreeMap<&[u8], usize> = std::collections::BTreeMap::new();
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == STRING) else { continue };
            let text = token.text();
            if text.len() < 7 || !text.iter().any(u8::is_ascii_alphabetic) {
                continue;
            }
            if literal.parent().is_some_and(|p| p.kind() == IMPORT_SPEC || p.kind() == FIELD_DECL) {
                continue;
            }
            let count = seen.entry(text).or_insert(0);
            *count += 1;
            if *count > max {
                found.push((literal, *count));
            }
        }
        for (literal, count) in found {
            let text = cx.text_of(literal).to_owned();
            cx.report(literal, format!("{text} appears {count} times in this file"))
                .note("give it a name with a constant")
                .emit();
        }
    }
}
