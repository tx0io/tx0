use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{CURSOR_DECL, CURSOR_KW, DECLARE_STMT, FOR_KW};

use super::info;
use crate::syntax::dialect;

/// A T-SQL cursor declared without `LOCAL` is global by default: it outlives the procedure
/// that declares it, and a second call fails while the first cursor still exists. `LOCAL
/// FAST_FORWARD` is the usual choice.
pub(crate) struct GlobalCursor(RuleInfo);

impl GlobalCursor {
    pub(crate) fn new() -> Self {
        Self(info(
            "global-cursor",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a T-SQL cursor is declared without `LOCAL` and is global to the session",
        ))
    }
}

impl Default for GlobalCursor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GlobalCursor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for cursor in cx.nodes_of(CURSOR_DECL) {
            if cursor.parent().is_none_or(|p| p.kind() != DECLARE_STMT) {
                continue;
            }
            let options: Vec<_> = cursor.child_tokens().take_while(|t| t.kind() != FOR_KW).collect();
            if !options.iter().any(|t| t.kind() == CURSOR_KW)
                || options.first().is_some_and(|t| t.kind() == tx0_sql::kind::VARIABLE)
            {
                continue;
            }
            if !options.iter().any(|t| t.text().eq_ignore_ascii_case(b"local")) {
                super::report(cx, cursor, "this cursor is global to the session; declare it `LOCAL`").emit();
            }
        }
    }
}
