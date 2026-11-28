use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_TYPE, LITERAL, NEW_EXPR, STRING_LITERAL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::names_type;
use crate::scope::Scopes;
use crate::syntax::{calls_named, unparen};
use crate::types::names_class;

/// `new SimpleDateFormat("YYYY-MM-dd")` prints the week-based year, not the calendar year:
/// for the last days of December that fall in the first week of the next year, and the
/// first days of January in the last week of the previous one, it is off by one. `yyyy`
/// (or `uuuu` with `DateTimeFormatter`) is the calendar year.
///
/// Reported for literal patterns given to `SimpleDateFormat` or
/// `DateTimeFormatter.ofPattern` that use `Y` together with a month (`M`) and a day of the
/// month (`d`) but no week (`w`), outside quoted text.
pub(crate) struct WeekYearPattern(RuleInfo);

impl WeekYearPattern {
    pub(crate) fn new() -> Self {
        Self(info(
            "week-year-pattern",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a date pattern with month and day uses `Y`, the week-based year, which is off by one around New Year",
        ))
    }
}

impl Default for WeekYearPattern {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeekYearPattern {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR, tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut patterns = Vec::new();
        for new in cx.nodes_of(NEW_EXPR) {
            let format =
                new.child(CLASS_TYPE).is_some_and(|t| names_type(&scopes, t, "java.text.SimpleDateFormat"));
            if format && let Some(arg) = new.child(tx0_java::kind::ARG_LIST).and_then(|a| a.children().next())
            {
                patterns.push(arg);
            }
        }
        for (_, call) in calls_named(cx, &["ofPattern"]) {
            let formatter =
                call.receiver.is_some_and(|r| names_class(&scopes, r, "java.time.format.DateTimeFormatter"));
            if formatter
                && call.named("ofPattern")
                && let Some(arg) = call.arguments().next()
            {
                patterns.push(arg);
            }
        }
        patterns.sort_by_key(|n| n.text_range().start);
        for arg in patterns {
            let Some(pattern) = literal(arg) else { continue };
            if week_year_with_date(&pattern) {
                cx.report(arg, "`Y` in this pattern is the week-based year, not the calendar year")
                    .note("around New Year it differs by one; `y` is the calendar year")
                    .emit();
            }
        }
    }
}

fn literal(arg: SyntaxNode<'_>) -> Option<String> {
    let arg = unparen(arg);
    let token = arg.first_token().filter(|t| arg.kind() == LITERAL && t.kind() == STRING_LITERAL)?;
    let text = String::from_utf8_lossy(token.text()).into_owned();
    Some(text.trim_matches('"').to_owned())
}

/// Whether a pattern uses the week-based year with a month and day of month but no week,
/// outside quoted text.
fn week_year_with_date(pattern: &str) -> bool {
    let mut quoted = false;
    let (mut year, mut month, mut day, mut week) = (false, false, false, false);
    for c in pattern.chars() {
        if c == '\'' {
            quoted = !quoted;
            continue;
        }
        if quoted {
            continue;
        }
        match c {
            'Y' => year = true,
            'M' | 'L' => month = true,
            'd' => day = true,
            'w' | 'W' => week = true,
            _ => {}
        }
    }
    year && month && day && !week
}
