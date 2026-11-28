use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Enum entries are written like constants, `READY_TO_SEND`, or like classes, `ReadyToSend`.
/// A name that starts in lower case, or mixes the two styles, reads like neither.
pub(crate) struct EnumEntryNaming(RuleInfo);

impl EnumEntryNaming {
    pub(crate) fn new() -> Self {
        Self(info(
            "enum-entry-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an enum entry is named neither in upper case with underscores nor in upper camel case",
        ))
    }
}

impl Default for EnumEntryNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnumEntryNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for entry in cx.nodes_of(ENUM_ENTRY) {
            let Some(name) = entry.child(NAME) else { continue };
            let written = text(name);
            if written.starts_with('`') {
                continue;
            }
            let screaming = written.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
            let pascal = written.starts_with(|c: char| c.is_uppercase()) && !written.contains('_');
            if screaming || pascal {
                continue;
            }
            cx.report(name, format!("the enum entry `{written}` is not in upper case or upper camel case"))
                .emit();
        }
    }
}
