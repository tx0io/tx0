use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::support::info_with;

/// Each static import adds names that look as if the class declared them. With many, a
/// reader can no longer tell which class a call goes to.
///
/// The count includes imports on demand, `import static a.B.*`. Reported is the first
/// static import past the parameter `max`, 4 by default.
pub(crate) struct ManyStaticImports(RuleInfo);

impl ManyStaticImports {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "static-import-count",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a file has more static imports than the limit, so it is hard to tell where its unqualified names come from",
            &[("max", ParamValue::Integer(4), "the most static imports a file may have")],
        ))
    }
}

impl Default for ManyStaticImports {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManyStaticImports {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = super::support::limit(cx, "max");
        let statics: Vec<_> = super::support::imports(cx).into_iter().filter(|i| i.is_static).collect();
        if statics.len() <= max {
            return;
        }
        let node = statics[max].node;
        cx.report(node, format!("the file has more than {max} static imports")).emit();
    }
}
