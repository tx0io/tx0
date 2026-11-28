use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::PACKAGE_CLAUSE;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::code_lines;

/// A very long file usually holds several concerns that grew together. Finding one's way
/// in it takes longer, and changes to unrelated parts of it meet in reviews and merges.
/// Go packages can spread over any number of files, so splitting costs nothing.
///
/// Lines of code are lines with at least one token; blank lines and lines with only
/// comments do not count. The maximum is the parameter `max_lines`, 1000 by default. The
/// finding is placed on the package clause.
pub(crate) struct LongFile(RuleInfo);

impl LongFile {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "long-file",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a file has more lines of code than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_lines".to_owned(),
            default: ParamValue::Integer(1000),
            description: "the most lines of code a file may have".to_owned(),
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
        // Each line of code but the last ends in a newline.
        if cx.text().bytes().filter(|&b| b == b'\n').count() < max {
            return;
        }
        let tree = cx.tree();
        let lines = code_lines(cx.text(), tree.root());
        if lines <= max {
            return;
        }
        let Some(package) = tree.root().child(PACKAGE_CLAUSE) else { return };
        cx.report(package, format!("this file has {lines} lines of code, more than {max}"))
            .note("split it into files by concern; a package can have any number of files")
            .emit();
    }
}
