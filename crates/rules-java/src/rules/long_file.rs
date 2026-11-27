use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::NAME;
use tx0_rule::{Context, Rule};

use super::support::{Lines, info_with, limit};

/// A source file with a great many lines usually holds more than one idea, and is hard to
/// find one's way around in.
///
/// Counted are the lines that hold code, not those with only comments or nothing on them.
/// A file above the parameter `max-lines`, 1000 by default, is reported at the name of its
/// first type.
pub(crate) struct LongFile(RuleInfo);

impl LongFile {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-file",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a file has more lines of code than the limit",
            &[("max-lines", ParamValue::Integer(1000), "the most lines of code a file may have")],
        ))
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
        let max = limit(cx, "max-lines");
        let root = cx.tree().root();
        let count = Lines::of(cx).code(root);
        if count <= max {
            return;
        }
        let at = root.children().find_map(|c| c.child(NAME)).or_else(|| root.first_child()).unwrap_or(root);
        cx.report(at, format!("this file has {count} lines of code, more than {max}")).emit();
    }
}
