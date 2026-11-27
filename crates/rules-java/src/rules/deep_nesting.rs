use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::metrics::FileMeasures;
use super::support::{info_with, limit};

/// Control statements nested deep inside each other are hard to follow: to understand the
/// innermost one, a reader has to keep every condition around it in mind. Returning early,
/// or moving the inner part into a method of its own, flattens the code.
///
/// The depth counts `if`, `for`, `while`, `do`, `switch`, `try` and `synchronized` around a
/// statement within one method; an `if` after `else` belongs to its chain and does not
/// count again. The statement that goes past the parameter `max-depth`, 4 by default, is
/// reported, and the statements inside it are not reported again.
pub(crate) struct DeepNesting(RuleInfo);

impl DeepNesting {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "deep-nesting",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "control statements are nested deeper than the limit",
            &[("max-depth", ParamValue::Integer(4), "the deepest nesting of control statements allowed")],
        ))
    }
}

impl Default for DeepNesting {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeepNesting {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max-depth");
        let measures = FileMeasures::of(cx);
        let tree = cx.tree();
        // The statements that first go past the limit; those inside them are not repeated.
        let mut found: Vec<_> = measures
            .nested
            .iter()
            .filter(|(_, depth)| *depth == max + 1)
            .map(|(n, d)| (tree.node(*n), *d))
            .collect();
        found.sort_by_key(|(n, _)| n.id());
        for (stmt, depth) in found {
            let keyword = stmt
                .first_token()
                .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                .unwrap_or_default();
            cx.report(stmt, format!("this `{keyword}` is nested {depth} levels deep, more than {max}"))
                .emit();
        }
    }
}
