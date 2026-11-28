use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{EXTENDS_KW, NAME, TYPE_PARAM};

use super::info;
use crate::syntax::{recovered, simple_type_name};

/// `function wrap<T extends unknown>(value: T)`: every type extends `unknown` and `any`, so
/// such a constraint constrains nothing and only adds words.
///
/// The fix removes ` extends unknown` and is safe, except in `.tsx` files where `<T,>` or a
/// constraint keeps an arrow function's type parameters from reading as a JSX tag; there
/// the constraint of a lone type parameter of an arrow function is left alone.
pub(crate) struct TrivialTypeConstraint(RuleInfo);

impl TrivialTypeConstraint {
    pub(crate) fn new() -> Self {
        Self(info(
            "trivial-type-constraint",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a type parameter is constrained to `unknown` or `any`, which every type satisfies",
        ))
    }
}

impl Default for TrivialTypeConstraint {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TrivialTypeConstraint {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[TYPE_PARAM])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tsx = cx.tree().language().name == "tsx";
        for param in cx.nodes_of(TYPE_PARAM) {
            let Some(keyword) = param.child_token(EXTENDS_KW) else { continue };
            let Some(constraint) = param.children().find(|c| c.kind() != NAME) else { continue };
            let Some(name @ ("unknown" | "any")) = simple_type_name(constraint) else { continue };
            let arrow = param
                .parent()
                .and_then(tx0_syntax::SyntaxNode::parent)
                .is_some_and(|f| f.kind() == tx0_ts::kind::ARROW_FUNCTION);
            if (tsx && arrow) || recovered(param) {
                continue;
            }
            let start = param.child(NAME).map_or(keyword.text_range().start, |n| n.text_range().end);
            let span = Span::new(start, constraint.text_range().end);
            cx.report(constraint, format!("every type extends `{name}`, so this constrains nothing"))
                .fix(
                    Applicability::Safe,
                    "remove the constraint",
                    vec![Edit { span, replacement: String::new() }],
                )
                .emit();
        }
    }
}
