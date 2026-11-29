use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{ATTRIBUTE_EXPR, FUNCTION_DEF, IDENT, NAME, RAISE_STMT, RETURN_STMT, YIELD_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::last_name;
use crate::defs::{Params, body, class_of, decorators, has_default, own_nodes};

/// `@property def size(self, unit):`: Python calls a property's getter with the instance
/// alone, its setter with the instance and the value, and its deleter with the instance
/// alone. An accessor that needs more, or cannot take that many, raises `TypeError` each
/// time the attribute is read, set or deleted. A getter whose body never returns a value
/// makes the attribute `None` every time, which is reported too, unless the body only
/// raises or is a placeholder such as `...` or `pass`.
pub(crate) struct PropertyAccessorArity(RuleInfo);

impl PropertyAccessorArity {
    pub(crate) fn new() -> Self {
        Self(info(
            "property-accessor-arity",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a property accessor takes the wrong arguments, or its getter returns nothing",
        ))
    }
}

impl Default for PropertyAccessorArity {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Accessor {
    Getter,
    Setter,
    Deleter,
}

fn accessor(def: tx0_syntax::SyntaxNode<'_>) -> Option<Accessor> {
    let mut found = None;
    for decorator in decorators(def) {
        let kind = match decorator.kind() {
            k if k == NAME && decorator.text() == b"property" => Accessor::Getter,
            k if k == ATTRIBUTE_EXPR => match last_name(decorator)? {
                b"setter" => Accessor::Setter,
                b"deleter" => Accessor::Deleter,
                b"getter" => Accessor::Getter,
                _ => return None,
            },
            _ => return None,
        };
        if found.replace(kind).is_some() {
            return None;
        }
    }
    found
}

impl Rule for PropertyAccessorArity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(FUNCTION_DEF) {
            if class_of(def).is_none() {
                continue;
            }
            let Some(kind) = accessor(def) else { continue };
            let Some(params) = Params::of(def) else { continue };
            let range =
                def.child_token(IDENT).map_or_else(|| def.text_range(), tx0_syntax::SyntaxToken::text_range);
            let span = Span::new(range.start, range.end);
            let wanted = if kind == Accessor::Setter { 2 } else { 1 };
            let takes = params.positional.len();
            let needs = takes - params.defaults;
            let fits = params.keyword_only.iter().all(|p| has_default(*p))
                && needs <= wanted
                && (takes >= wanted || params.star.is_some());
            let what = match kind {
                Accessor::Getter => "getter",
                Accessor::Setter => "setter",
                Accessor::Deleter => "deleter",
            };
            if !fits {
                let counted = if wanted == 1 { "the instance alone" } else { "the instance and the value" };
                cx.report_span(
                    span,
                    crate::symbol(def),
                    format!("Python calls a property {what} with {counted}, which this one does not take"),
                )
                .emit();
                continue;
            }
            if kind == Accessor::Getter && returns_nothing(def) {
                cx.report_span(
                    span,
                    crate::symbol(def),
                    "this property getter never returns a value, so the property is always `None`",
                )
                .emit();
            }
        }
    }
}

/// Whether a getter's body neither returns a value nor raises, and is more than a
/// placeholder. A getter annotated `-> NoReturn` or `-> Never` raises through what it
/// calls.
fn returns_nothing(def: tx0_syntax::SyntaxNode<'_>) -> bool {
    let statements = body(def);
    // `-> NoReturn` or `-> Never`: the getter is declared to raise, through a helper.
    if let Some(first) = statements.first() {
        let end = first.text_range().start.saturating_sub(def.text_range().start) as usize;
        let header = def.text().get(..end).unwrap_or_default();
        if header.windows(8).any(|w| w == b"NoReturn") || header.windows(8).any(|w| w == b"-> Never") {
            return false;
        }
    }
    let placeholder = statements.iter().all(|s| {
        s.kind() == tx0_python::kind::PASS_STMT
            || (s.kind() == tx0_python::kind::EXPR_STMT && s.text() == b"...")
    });
    if placeholder {
        return false;
    }
    !own_nodes(def).any(|n| {
        (n.kind() == RETURN_STMT && n.first_child().is_some())
            || n.kind() == RAISE_STMT
            || n.kind() == YIELD_EXPR
    })
}
