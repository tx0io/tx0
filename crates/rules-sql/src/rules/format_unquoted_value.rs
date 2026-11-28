use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{CALL_EXPR, EXEC_STMT};

use super::info;
use crate::syntax::{call_args, call_name, dialect, is_constant, string_value, unparen};

/// `EXECUTE format('SELECT * FROM t WHERE name = ''%s''', name)`: `%s` pastes the value as
/// it is, so quotes in it end the literal and the rest runs as SQL. `%L` quotes a value
/// as a literal and `%I` a name, which is what `format` offers dynamic SQL for.
pub(crate) struct FormatUnquotedValue(RuleInfo);

impl FormatUnquotedValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-unquoted-value",
            Tier::Recommended,
            Level::Error,
            &["security", "cwe-89"],
            "dynamic SQL built with `format` pastes a value with `%s` instead of quoting it with `%L` or `%I`",
        ))
    }
}

impl Default for FormatUnquotedValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FormatUnquotedValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::Postgres {
            return;
        }
        for exec in cx.nodes_of(EXEC_STMT) {
            let Some(call) = exec.first_child().map(unparen).filter(|c| c.kind() == CALL_EXPR) else {
                continue;
            };
            if call_name(call).as_deref() != Some("format") {
                continue;
            }
            let args = call_args(call);
            let Some(template) = args.first().and_then(|t| string_value(*t)) else { continue };
            if !template.contains("%s") || args[1..].iter().all(|a| is_constant(*a)) {
                continue;
            }
            super::report(
                cx,
                call,
                "`%s` pastes the value unquoted into the statement; use `%L` for values or `%I` for names",
            )
            .emit();
        }
    }
}
