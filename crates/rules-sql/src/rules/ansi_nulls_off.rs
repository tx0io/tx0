use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ON_KW, SET_STMT};

use super::info;

/// `SET ANSI_NULLS OFF` makes `= NULL` true for NULL values, against the standard. The
/// setting is deprecated, later versions of SQL Server will not support it, and code that
/// relies on it behaves differently wherever the setting differs. `SET QUOTED_IDENTIFIER
/// OFF` is deprecated in the same way, and both break indexed views and filtered indexes.
pub(crate) struct AnsiNullsOff(RuleInfo);

impl AnsiNullsOff {
    pub(crate) fn new() -> Self {
        Self(info(
            "ansi-nulls-off",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`ANSI_NULLS` or `QUOTED_IDENTIFIER` is turned off, which is deprecated and changes comparisons",
        ))
    }
}

impl Default for AnsiNullsOff {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AnsiNullsOff {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for set in cx.nodes_of(SET_STMT) {
            let tokens: Vec<_> = set.child_tokens().collect();
            let Some(option) = tokens.get(1) else { continue };
            let deprecated = option.text().eq_ignore_ascii_case(b"ansi_nulls")
                || option.text().eq_ignore_ascii_case(b"quoted_identifier");
            let off =
                tokens.last().is_some_and(|t| t.text().eq_ignore_ascii_case(b"off") && t.kind() != ON_KW);
            if deprecated && off {
                let name = String::from_utf8_lossy(option.text()).to_uppercase();
                super::report(
                    cx,
                    set,
                    format!("`{name} OFF` is deprecated and changes how the code behaves"),
                )
                .emit();
            }
        }
    }
}
