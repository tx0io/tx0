use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{METHOD_CALL, NAME_REF};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{Call, calls_named, unparen};

/// `BeanUtils.populate(user, request.getParameterMap())` sets every property of the bean that
/// the request names, not only the ones of the form: a request with `admin=true` or
/// `role=ADMIN` sets those too (CWE-915, mass assignment), and nested names such as
/// `class.classLoader...` reach objects far from the bean.
///
/// Reported is `populate` of Commons `BeanUtils` (`BeanUtils`, `BeanUtilsBean`) whose map is
/// the parameter map of a request, `getParameterMap()`, directly or through a local
/// variable.
pub(crate) struct RequestParametersPopulateBean(RuleInfo);

impl RequestParametersPopulateBean {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-parameters-populate-bean",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-915"],
            "all parameters of a request are copied into a bean, whichever properties they name",
        ))
    }
}

impl Default for RequestParametersPopulateBean {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RequestParametersPopulateBean {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL]).tokens(&["populate"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("getParameterMap") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["populate"]) {
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            let text = receiver.text();
            let bean_utils = text.ends_with(b"BeanUtils") || text.ends_with(b"BeanUtilsBean.getInstance()");
            if !bean_utils || call.arg_count() != 2 {
                continue;
            }
            if call.arguments().nth(1).is_some_and(|m| parameter_map(&scopes, m, 2)) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "every parameter of the request is copied into the bean")
                .note("copy the fields the form has, one by one, or bind to a class that has only those")
                .emit();
        }
    }
}

/// Whether an expression is `getParameterMap()` of a request, or a local variable that holds
/// it.
fn parameter_map(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, depth: u32) -> bool {
    let expr = unparen(expr);
    if let Some(call) = Call::of(expr) {
        return call.named("getParameterMap") && call.arg_count() == 0 && call.receiver.is_some();
    }
    if depth > 0
        && expr.kind() == NAME_REF
        && let Target::Variable(var) = scopes.resolve(expr)
        && var.node.kind() == tx0_java::kind::DECLARATOR
    {
        return var
            .node
            .children()
            .last()
            .is_some_and(|init| init != expr && parameter_map(scopes, init, depth - 1));
    }
    false
}
