use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::sql::{is_sql, statements};

/// `db.Query("SELECT * FROM t WHERE a = ? AND b = ?", a)`: the statement has two
/// placeholders and the call passes one value, so the driver rejects the statement every
/// time it runs. A value or a placeholder is missing.
///
/// Reported is a call of `Query`, `QueryRow`, `Exec` or their `Context` forms, in a file
/// that imports `database/sql`, with a constant SQL statement and no `args...`, whose
/// number of values differs from its placeholders: the `?` outside quotes, or the highest
/// `$n`. Statements that use both kinds are left alone.
pub(crate) struct PlaceholderCountMismatch(RuleInfo);

impl PlaceholderCountMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "placeholder-count-mismatch",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an SQL statement has a different number of placeholders than the values passed",
        ))
    }
}

impl Default for PlaceholderCountMismatch {
    fn default() -> Self {
        Self::new()
    }
}

/// The number of `?` placeholders and the highest `$n` of a statement, outside quotes.
fn placeholders(text: &[u8]) -> (usize, usize) {
    let (mut questions, mut highest) = (0, 0);
    let mut quote: Option<u8> = None;
    let mut i = 0;
    while i < text.len() {
        let b = text[i];
        match quote {
            Some(q) if b == q => quote = None,
            None if b == b'\'' || b == b'"' || b == b'`' => quote = Some(b),
            None if b == b'?' => questions += 1,
            None if b == b'$' => {
                let digits: Vec<u8> =
                    text[i + 1..].iter().take_while(|d| d.is_ascii_digit()).copied().collect();
                if let Ok(n) = std::str::from_utf8(&digits).unwrap_or("").parse::<usize>() {
                    highest = highest.max(n);
                }
            }
            Some(_) | None => {}
        }
        i += 1;
    }
    (questions, highest)
}

impl Rule for PlaceholderCountMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for statement in statements(cx, &scopes) {
            let Some(values) = statement.args else { continue };
            if !is_sql(&statement.text) {
                continue;
            }
            let (questions, highest) = placeholders(&statement.text);
            let expected = match (questions, highest) {
                (0, 0) => continue,
                (q, 0) => q,
                (0, h) => h,
                _ => continue,
            };
            if expected != values {
                cx.report(
                    statement.call,
                    format!("the statement has {expected} placeholders but {values} values are passed"),
                )
                .emit();
            }
        }
    }
}
