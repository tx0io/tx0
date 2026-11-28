use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::{IDENT, INTERFACE_TYPE, METHOD_ELEM, TYPE_SPEC};
use tx0_rule::{Context, Rule};

use super::info;

/// An interface with many methods is hard to implement, so it gets one implementation and
/// a mock, and callers depend on far more than each of them uses. Small interfaces, as
/// `io.Reader` with one method, compose and are easy to satisfy.
///
/// Reported are interface types declared with more methods than the parameter
/// `max_methods`, 10 by default. Embedded interfaces are not counted.
pub(crate) struct LargeInterface(RuleInfo);

impl LargeInterface {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "large-interface",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "an interface declares more methods than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_methods".to_owned(),
            default: ParamValue::Integer(10),
            description: "the most methods an interface may declare".to_owned(),
        }];
        Self(info)
    }
}

impl Default for LargeInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LargeInterface {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_methods")).unwrap_or(usize::MAX);
        for spec in cx.nodes_of(TYPE_SPEC) {
            let Some(interface) = spec.children().find(|c| c.kind() == INTERFACE_TYPE) else { continue };
            let methods = interface.children().filter(|c| c.kind() == METHOD_ELEM).count();
            if methods <= max {
                continue;
            }
            let Some(name) = spec.child_token(IDENT) else { continue };
            let range = name.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(spec),
                format!(
                    "`{}` declares {methods} methods, more than {max}",
                    String::from_utf8_lossy(name.text())
                ),
            )
            .emit();
        }
    }
}
