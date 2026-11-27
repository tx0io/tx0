use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{ARROW_FUNCTION, BLOCK};

use super::info;
use crate::scope::{BindingKind, Scopes};
use crate::syntax::{FUNCTIONS, recovered};

/// `function f(a, b, a)`: two parameters of the same name. The later one hides the
/// earlier, whose argument cannot be read. In strict code, which modules and classes
/// always are, and in arrow functions, methods, functions with default values or
/// destructuring, and TypeScript, this is an error; only plain functions of sloppy scripts
/// allow it.
///
/// Names bound by destructuring count as parameters. Declarations without a body, such
/// as overloads and the methods of declared classes, are left alone: their parameter names
/// are only documentation.
pub(crate) struct DuplicateParameter(RuleInfo);

impl DuplicateParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-parameter",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a function has two parameters of the same name",
        ))
    }
}

impl Default for DuplicateParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for var in scopes.variables() {
            let mut parameters = scopes.bindings(var).filter(|b| b.kind == BindingKind::Parameter);
            let Some(first) = parameters.next() else { continue };
            for later in parameters {
                if has_body(later.node) && !recovered(later.node) {
                    found.push((first.name, later.name, later.node));
                }
            }
        }
        for (first, later, node) in found {
            let name = String::from_utf8_lossy(later.text()).into_owned();
            let range = later.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(node),
                format!("the parameter `{name}` is declared twice; the earlier one cannot be read"),
            )
            .label(first.parent(), "first declared here")
            .emit();
        }
    }
}

/// Whether the function that a parameter belongs to has a body.
fn has_body(parameter: SyntaxNode<'_>) -> bool {
    let function = parameter.ancestors().find(|a| FUNCTIONS.contains(&a.kind()));
    function.is_some_and(|f| f.kind() == ARROW_FUNCTION || f.child(BLOCK).is_some())
}
