use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, testing};

/// `getBy` queries throw when the element is missing, so `expect(getBy...).not.toBeInTheDocument()`
/// fails with the query's error instead of passing. `queryBy` returns `null` instead, so
/// it is the query for absence, while `getBy` states presence more clearly than
/// `expect(queryBy...).toBeInTheDocument()`.
///
/// Reported are `expect` of a `getBy` query followed by a negated presence matcher, and of a
/// `queryBy` query followed by a presence matcher that is not negated.
pub(crate) struct QueryPresenceMismatch(RuleInfo);

impl QueryPresenceMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "query-presence-mismatch",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a Testing Library query that throws or returns `null` is used against the kind of presence check it cannot serve",
        ))
    }
}

impl Default for QueryPresenceMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for QueryPresenceMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const PRESENCE: &[&str] =
            &["toBeInTheDocument", "toBeTruthy", "toBeDefined", "toBeVisible", "toExist"];
        if !cx.text().contains("@testing-library/") {
            return;
        }
        for found in testing::expects(cx) {
            let Some(subject) = found.subject.filter(|s| s.kind() == tx0_ts::kind::CALL_EXPR) else {
                continue;
            };
            let Some(query) = testing::query(subject) else { continue };
            let Some(matcher) =
                found.matcher().filter(|m| PRESENCE.contains(m) || *m == "toBeNull" || *m == "toBeFalsy")
            else {
                continue;
            };
            let asserts_absent = found.negated() != (matcher == "toBeNull" || matcher == "toBeFalsy");
            if query.starts_with("getBy") && asserts_absent {
                cx.report(
                    found.end,
                    format!(
                        "`{query}` throws when the element is missing, so this absence check cannot pass"
                    ),
                )
                .emit();
            } else if query.starts_with("queryBy") && !asserts_absent && matcher != "toBeVisible" {
                cx.report(
                    found.end,
                    format!("`{query}` is meant for absence; a `getBy` query states presence"),
                )
                .emit();
            }
        }
    }
}
