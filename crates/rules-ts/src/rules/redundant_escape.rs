use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxToken;
use tx0_ts::kind::{
    JSX_ATTRIBUTE, LITERAL, NO_SUBST_TEMPLATE, STRING, TAGGED_TEMPLATE_EXPR, TEMPLATE_EXPR, TEMPLATE_HEAD,
    TEMPLATE_MIDDLE, TEMPLATE_TAIL,
};

use super::info;
use super::string_escapes::escapes;

/// A backslash before a character that has no escape meaning, as in `"\d"` or `'\"'`,
/// is dropped: the string is the same without it. It suggests an escape that is not
/// there, as when a regular expression is written as a string and `"\d"` was meant as
/// `"\\d"`.
///
/// Reported are backslashes in string and template literals before characters other than
/// the escapes the language defines, line breaks, digits, the quote that delimits the
/// literal and, in templates, `` ` ``, `$` and `{`. A backslash before `/` is left alone,
/// since `"<\/script>"` is written that way on purpose, and so are tagged templates, whose
/// tag may read the raw text. The fix, which is safe, removes the backslash.
pub(crate) struct RedundantEscape(RuleInfo);

impl RedundantEscape {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-escape",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a backslash escapes a character that means the same without it",
        ))
    }
}

impl Default for RedundantEscape {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantEscape {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut tokens: Vec<SyntaxToken<'_>> = cx
            .nodes_of(LITERAL)
            .filter(|l| l.parent().is_none_or(|p| p.kind() != JSX_ATTRIBUTE))
            .filter_map(|l| l.first_token().filter(|t| t.kind() == STRING))
            .collect();
        for template in cx.nodes_of(TEMPLATE_EXPR) {
            if template.parent().is_some_and(|p| p.kind() == TAGGED_TEMPLATE_EXPR) {
                continue;
            }
            tokens.extend(template.child_tokens().filter(|t| {
                [NO_SUBST_TEMPLATE, TEMPLATE_HEAD, TEMPLATE_MIDDLE, TEMPLATE_TAIL].contains(&t.kind())
            }));
        }
        tokens.sort_by_key(|t| t.text_range().start);
        for token in tokens {
            let Ok(text) = std::str::from_utf8(token.text()) else { continue };
            let template = token.kind() != STRING;
            let quote = text.chars().next().unwrap_or('"');
            for escape in escapes(text) {
                let meaningful = matches!(
                    escape.next,
                    'b' | 'f'
                        | 'n'
                        | 'r'
                        | 't'
                        | 'v'
                        | 'x'
                        | 'u'
                        | '\\'
                        | '\n'
                        | '\r'
                        | '\u{2028}'
                        | '\u{2029}'
                        | '/'
                ) || escape.next.is_ascii_digit()
                    || escape.next == quote
                    || (template && matches!(escape.next, '`' | '$' | '{'));
                if meaningful {
                    continue;
                }
                let start = token.text_range().start + u32::try_from(escape.at).unwrap_or(0);
                let span = Span::new(start, start + 1);
                let message = format!(
                    "`\\{}` is the same as `{}`; the backslash does nothing",
                    escape.next, escape.next
                );
                cx.report_span(span, crate::symbol(token.parent()), message)
                    .fix(
                        Applicability::Safe,
                        "remove the backslash",
                        vec![Edit { span, replacement: String::new() }],
                    )
                    .emit();
            }
        }
    }
}
