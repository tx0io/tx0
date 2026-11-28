use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A long file holds many things, and finding one means scrolling past the others.
/// Splitting it into modules gives each part a name. Every line counts. The maximum is the
/// parameter `max_lines`, 1000 by default.
pub(crate) struct LongFile(RuleInfo);

impl LongFile {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "long-file",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a file has more lines than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_lines".to_owned(),
            default: ParamValue::Integer(1000),
            description: "the most lines a file may have".to_owned(),
        }];
        Self(info)
    }
}

impl Default for LongFile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongFile {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_lines")).unwrap_or(usize::MAX);
        let lines = cx.text().lines().count();
        if lines > max {
            let Some(first) = cx.tree().root().first_token() else { return };
            crate::syntax::report_at(cx, first, format!("this file has {lines} lines, more than {max}"))
                .note("split it into modules")
                .emit();
        }
    }
}
