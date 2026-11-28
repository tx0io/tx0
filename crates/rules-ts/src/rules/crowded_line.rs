use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, MODULE_BLOCK, SOURCE_FILE};

use super::info;

/// One statement per line keeps each change on its own line in diffs, lets debuggers stop
/// at each statement and makes long lines rarer.
///
/// Reported are statements that start on the line where the previous statement of the
/// same block starts.
pub(crate) struct CrowdedLine(RuleInfo);

impl CrowdedLine {
    pub(crate) fn new() -> Self {
        Self(info(
            "crowded-line",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "two statements are written on the same line",
        ))
    }
}

impl Default for CrowdedLine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CrowdedLine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let lines = super::shape::lines(cx);
        let lists: Vec<_> = cx
            .nodes_of(BLOCK)
            .chain(cx.nodes_of(MODULE_BLOCK))
            .chain(std::iter::once(cx.tree().root()).filter(|r| r.kind() == SOURCE_FILE))
            .collect();
        for list in lists {
            let statements: Vec<_> = list.children().collect();
            for pair in statements.windows(2) {
                let same_line =
                    lines.line(pair[0].text_range().start) == lines.line(pair[1].text_range().start);
                if same_line && pair[0].text_range().end <= pair[1].text_range().start {
                    let message = "this statement is on the same line as the one before";
                    cx.report(pair[1], message).emit();
                }
            }
        }
    }
}
