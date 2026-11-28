use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{IDENT, INTERFACE_TYPE, METHOD_ELEM, TYPE_SPEC};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `type Validation interface { Validate() error }`: Go names an interface with one
/// method after the method plus `-er`, as `io.Reader` and `fmt.Stringer` do, so that the
/// name says what a value of it can do. Following the convention lets readers recognize
/// such interfaces at a glance.
///
/// Reported are exported interface types with exactly one method and no embedded types
/// whose name does not end in `er`, `or`, `ar` or `able`, and is not the method name
/// itself.
pub(crate) struct SingleMethodInterfaceName(RuleInfo);

impl SingleMethodInterfaceName {
    pub(crate) fn new() -> Self {
        Self(info(
            "single-method-interface-name",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an interface with a single method is not named after the method with `-er`",
        ))
    }
}

impl Default for SingleMethodInterfaceName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SingleMethodInterfaceName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[TYPE_SPEC])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for spec in cx.nodes_of(TYPE_SPEC) {
            let Some(name) = spec.child_token(IDENT) else { continue };
            let Some(interface) = spec.children().last().filter(|t| t.kind() == INTERFACE_TYPE) else {
                continue;
            };
            let elements: Vec<_> = interface.children().collect();
            let [method] = elements.as_slice() else { continue };
            if method.kind() != METHOD_ELEM {
                continue;
            }
            let Some(method_name) = method.child_token(IDENT) else { continue };
            let text = String::from_utf8_lossy(name.text()).into_owned();
            let exported = text.chars().next().is_some_and(char::is_uppercase);
            let conventional = ["er", "or", "ar", "able"].iter().any(|s| text.ends_with(s))
                || text.as_bytes() == method_name.text();
            if !exported || conventional {
                continue;
            }
            let method_name = String::from_utf8_lossy(method_name.text()).into_owned();
            let range = name.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                text.clone(),
                format!(
                    "`{text}` has the single method `{method_name}` but is not named after it with `-er`"
                ),
            )
            .emit();
        }
    }
}
