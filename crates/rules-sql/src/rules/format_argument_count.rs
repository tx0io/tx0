use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{CALL_EXPR, COMMA, RAISE_STMT, STRING};

use super::info;
use crate::syntax::{call_args, call_name, dialect, string_value};

/// In PostgreSQL, `format('%s and %s', a)` and `RAISE NOTICE 'x = %, y = %', x;` have more
/// placeholders than arguments, which fails when the code runs; more arguments than
/// placeholders is rejected by `RAISE` and ignored by `format`, usually by mistake.
pub(crate) struct FormatArgumentCount(RuleInfo);

impl FormatArgumentCount {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-argument-count",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a `format` call or `RAISE` message has a different number of placeholders than arguments",
        ))
    }
}

impl Default for FormatArgumentCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FormatArgumentCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::Postgres {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if call_name(call).as_deref() != Some("format") {
                continue;
            }
            let args = call_args(call);
            let Some(template) = args.first().and_then(|t| string_value(*t)) else { continue };
            let Some(placeholders) = format_placeholders(&template) else { continue };
            let given = args.len() - 1;
            if placeholders > given {
                super::report(cx, call, format!("{placeholders} placeholders but {given} arguments")).emit();
            }
        }
        for raise in cx.nodes_of(RAISE_STMT) {
            let tokens: Vec<_> = raise.child_tokens().collect();
            let Some(at) = tokens.iter().position(|t| t.kind() == STRING) else { continue };
            if tokens.iter().any(|t| t.text().eq_ignore_ascii_case(b"using")) {
                continue;
            }
            let strings = tokens[at..].iter().take_while(|t| t.kind() == STRING).count();
            let text: String = tokens[at..at + strings]
                .iter()
                .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                .collect();
            let placeholders = text.matches('%').count() - 2 * text.matches("%%").count();
            let mut depth = 0i32;
            let mut given = 0;
            for t in &tokens[at + strings..] {
                match t.kind() {
                    k if k == tx0_sql::kind::L_PAREN => depth += 1,
                    k if k == tx0_sql::kind::R_PAREN => depth -= 1,
                    k if k == COMMA && depth == 0 => given += 1,
                    _ => {}
                }
            }
            if placeholders != given {
                super::report(
                    cx,
                    raise,
                    format!("the message has {placeholders} placeholders but {given} arguments follow"),
                )
                .emit();
            }
        }
    }
}

/// The number of arguments a `format` template consumes, or `None` when it uses positions
/// or `*` widths, which make the count depend on more than the template.
fn format_placeholders(template: &str) -> Option<usize> {
    let bytes = template.as_bytes();
    let mut count = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            match bytes.get(i + 1) {
                Some(b'%') => i += 2,
                Some(b's' | b'I' | b'L') => {
                    count += 1;
                    i += 2;
                }
                _ => return None,
            }
        } else {
            i += 1;
        }
    }
    Some(count)
}
