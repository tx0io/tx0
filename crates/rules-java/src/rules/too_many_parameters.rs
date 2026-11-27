use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{CONSTRUCTOR_DECL, METHOD_DECL, NAME, PARAM, PARAM_LIST, RECORD_DECL};
use tx0_rule::{Context, Rule};

use super::support::{annotated, info_with, limit, name_of};

/// A method with many parameters is hard to call correctly: arguments of the same type are
/// easily swapped, and every caller has to supply all of them. Related values grouped into
/// an object of their own make calls shorter and keep them in order.
///
/// Counted are the declared parameters of methods and constructors; the limit is the
/// parameter `max`, 7 by default. Methods marked `@Override` are left alone, since their
/// parameters are given by the method they override, and so are the constructors of
/// records, whose parameters are the components.
pub(crate) struct TooManyParameters(RuleInfo);

impl TooManyParameters {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-parameter-list",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "the parameter list of a method or constructor is longer than the limit",
            &[("max", ParamValue::Integer(7), "the most parameters a method or constructor may declare")],
        ))
    }
}

impl Default for TooManyParameters {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TooManyParameters {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max");
        let mut found = Vec::new();
        for kind in [METHOD_DECL, CONSTRUCTOR_DECL] {
            for method in cx.nodes_of(kind) {
                let count = method
                    .child(PARAM_LIST)
                    .map_or(0, |p| p.children().filter(|c| c.kind() == PARAM).count());
                let record = kind == CONSTRUCTOR_DECL
                    && method
                        .parent()
                        .and_then(tx0_syntax::SyntaxNode::parent)
                        .is_some_and(|d| d.kind() == RECORD_DECL);
                if count > max && !annotated(method, &["Override"]) && !record {
                    found.push((method, count));
                }
            }
        }
        found.sort_by_key(|(m, _)| m.id());
        for (method, count) in found {
            let name = name_of(method).unwrap_or("this method").to_owned();
            cx.report(
                method.child(NAME).unwrap_or(method),
                format!("`{name}` has {count} parameters, more than {max}"),
            )
            .emit();
        }
    }
}
