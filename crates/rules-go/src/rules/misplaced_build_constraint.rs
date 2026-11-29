use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_go::kind::PACKAGE_CLAUSE;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{comments, covering_offset};

/// A `//go:build` line after the `package` clause: the go tool reads build constraints
/// only from the comments before the package clause, so the file is built for every
/// platform and tag, which usually ends in duplicate declarations on some platforms or
/// code that does not compile on others. The same holds for the older `// +build` form.
///
/// Reported are line comments that start with `//go:build ` or `// +build ` anywhere after
/// the package clause.
pub(crate) struct MisplacedBuildConstraint(RuleInfo);

impl MisplacedBuildConstraint {
    pub(crate) fn new() -> Self {
        Self(info(
            "misplaced-build-constraint",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a build constraint comes after the package clause, where the go tool ignores it",
        ))
    }
}

impl Default for MisplacedBuildConstraint {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MisplacedBuildConstraint {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let root = cx.tree().root();
        let Some(package) = root.child(PACKAGE_CLAUSE) else { return };
        let after = package.text_range().end;
        let text = cx.text().as_bytes();
        let comments = comments(cx);
        for &(start, end, _) in comments.0.iter().filter(|(start, ..)| *start >= after) {
            let comment = text.get(start as usize..end as usize).unwrap_or_default();
            if !comment.starts_with(b"//go:build ") && !comment.starts_with(b"// +build ") {
                continue;
            }
            let symbol = crate::symbol(covering_offset(root, start));
            cx.report_span(
                Span::new(start, end),
                symbol,
                "this build constraint follows the package clause, so it has no effect",
            )
            .note("build constraints go before `package`, followed by a blank line")
            .emit();
        }
    }
}
