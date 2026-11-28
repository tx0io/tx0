use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::CALL_EXPR;

use super::info;
use crate::syntax::{call_args, call_name, dialect, string_value};

/// `TO_DATE('01/02/2024')` without a format mask reads the string by the session's
/// `NLS_DATE_FORMAT`, so the same code gives different dates, or fails, depending on who
/// runs it. A format mask makes the conversion mean one thing.
pub(crate) struct ConversionWithoutFormat(RuleInfo);

impl ConversionWithoutFormat {
    pub(crate) fn new() -> Self {
        Self(info(
            "conversion-without-format",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a string is converted to a date without a format mask, so the session's settings decide",
        ))
    }
}

impl Default for ConversionWithoutFormat {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConversionWithoutFormat {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::PlSql {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = call_name(call) else { continue };
            if !matches!(name.as_str(), "to_date" | "to_timestamp" | "to_timestamp_tz") {
                continue;
            }
            let args = call_args(call);
            if args.len() == 1 && string_value(args[0]).is_some() {
                super::report(
                    cx,
                    call,
                    format!("`{name}` without a format mask depends on the session's date format"),
                )
                .emit();
            }
        }
    }
}
