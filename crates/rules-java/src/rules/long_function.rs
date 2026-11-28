use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, NAME};
use tx0_rule::{Context, Rule};

use super::metrics::methods;
use super::support::{Lines, info_with, limit, name_of};

/// A method whose body runs over many lines does several things, and each change to it has
/// to be understood against all of them.
///
/// The length is the number of lines of the body that hold code: lines with only comments
/// or nothing on them do not count. The limit is the parameter `max-lines`, 100 by default.
pub(crate) struct LongFunction(RuleInfo);

impl LongFunction {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-function",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "a method body has more lines of code than the limit",
            &[("max-lines", ParamValue::Integer(100), "the most lines of code a method body may have")],
        ))
    }
}

impl Default for LongFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max-lines");
        let lines = Lines::of(cx);
        for method in methods(cx) {
            let Some(body) = method.child(BLOCK) else { continue };
            let count = lines.code(body);
            if count <= max {
                continue;
            }
            let name = name_of(method).unwrap_or("this method").to_owned();
            cx.report(
                method.child(NAME).unwrap_or(method),
                format!("`{name}` has {count} lines of code, more than {max}"),
            )
            .emit();
        }
    }
}
