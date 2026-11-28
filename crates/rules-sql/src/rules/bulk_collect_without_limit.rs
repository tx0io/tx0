use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{FETCH_STMT, INTO_CLAUSE};

use super::info;
use crate::syntax::dialect;

/// `FETCH c BULK COLLECT INTO rows` without `LIMIT` loads every row of the cursor into
/// memory at once, which grows with the table. `LIMIT n` in a loop processes the rows in
/// batches of bounded size.
pub(crate) struct BulkCollectWithoutLimit(RuleInfo);

impl BulkCollectWithoutLimit {
    pub(crate) fn new() -> Self {
        Self(info(
            "bulk-collect-without-limit",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a `FETCH ... BULK COLLECT` loads every row of a cursor at once, without `LIMIT`",
        ))
    }
}

impl Default for BulkCollectWithoutLimit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BulkCollectWithoutLimit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::PlSql {
            return;
        }
        for fetch in cx.nodes_of(FETCH_STMT) {
            let words: Vec<String> =
                fetch.tokens().map(|t| String::from_utf8_lossy(t.text()).to_ascii_lowercase()).collect();
            let bulk = words.windows(2).any(|w| w[0] == "bulk" && w[1] == "collect");
            if bulk && !words.iter().any(|w| w == "limit") && fetch.child(INTO_CLAUSE).is_none() {
                super::report(cx, fetch, "this loads every row of the cursor into memory; add `LIMIT`")
                    .emit();
            }
        }
    }
}
