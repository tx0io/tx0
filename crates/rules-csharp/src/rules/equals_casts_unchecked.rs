use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{AS_EXPR, CAST_EXPR, IS_EXPR, METHOD_DECL, NAME, OVERRIDE_KW, PARAM, PARAM_LIST};
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, body, has_modifier, is_null, mentions, name, operation, unparen};

use super::info;

/// `Equals(object)` may be called with any object, including `null` and objects of other
/// types: collections of `object` and `object.Equals(a, b)` do so. An override that casts the
/// argument with `(T)other` throws `InvalidCastException` or `NullReferenceException` instead
/// of returning false. The rule reports such a cast when the method never tests the argument
/// with `is`, `as`, `GetType` or a comparison with `null`.
pub(crate) struct EqualsCastsUnchecked(RuleInfo);

impl EqualsCastsUnchecked {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-casts-unchecked",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`Equals(object)` casts its argument without checking its type, so comparing with another type throws",
        ))
    }
}

impl Default for EqualsCastsUnchecked {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsCastsUnchecked {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Equals"]) {
            return;
        }
        for decl in cx.nodes_of(METHOD_DECL) {
            if name(decl) != Some(b"Equals") || !has_modifier(decl, OVERRIDE_KW) {
                continue;
            }
            let mut params = decl
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|p| p.kind() == PARAM);
            let (Some(param), None) = (params.next(), params.next()) else { continue };
            let Some(arg) = param.child(NAME).map(tx0_syntax::SyntaxNode::text) else { continue };
            let Some(code) = body(decl) else { continue };
            let checked = code.descendants().any(|n| {
                let kind = n.kind();
                ((kind == IS_EXPR || kind == AS_EXPR) && n.first_child().is_some_and(|v| mentions(v, arg)))
                    || Call::of(n).is_some_and(|c| {
                        (c.named("GetType") && c.receiver.is_some_and(|r| mentions(r, arg)))
                            || ((c.named("ReferenceEquals") || c.named("Equals"))
                                && c.args.descendants().any(|a| a.text() == arg))
                    })
                    || operation(n).is_some_and(|o| {
                        (o.operator == "==" || o.operator == "!=")
                            && (is_null(o.left) || is_null(o.right))
                            && (mentions(o.left, arg) || mentions(o.right, arg))
                    })
            });
            if checked {
                continue;
            }
            let cast = code.descendants().find(|n| {
                n.kind() == CAST_EXPR && n.children().last().map(unparen).is_some_and(|v| v.text() == arg)
            });
            if let Some(cast) = cast {
                cx.report(cast, "the argument of `Equals` is cast without checking its type").emit();
            }
        }
    }
}
