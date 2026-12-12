use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{
    ARRAY_EXPR, CALL_EXPR, DECLARATOR, NAME, OBJECT_EXPR, OBJECT_TYPE, PAREN_EXPR, PROPERTY_SIGNATURE,
    TYPE_ARGS,
};

use super::{calls, info, vue};
use crate::sfc;
use crate::syntax::{arguments, callee, is_name_token, unparen};

/// Vue escapes what a template interpolates, except what `v-html` is given, which is
/// inserted as HTML. A value from the address of the page or from a prop can be chosen by
/// whoever writes the link or uses the component, and so can run script in the page.
///
/// Reported are `v-html` attributes in the template of a single-file component whose value
/// reads the query, the parameters, the hash or the full path of the route, through
/// `$route`, `useRoute()` or a variable that holds it, or is a prop of the component as it
/// is: `v-html="title"`, `v-html="props.title"`. A value passed through any call, such as
/// a sanitizer, is left alone.
pub(crate) struct VueRawHtml(RuleInfo);

impl VueRawHtml {
    pub(crate) fn new() -> Self {
        Self(info(
            "vue-raw-html",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-79", "vue"],
            "`v-html` is given a value from the route or a prop",
        ))
    }
}

impl Default for VueRawHtml {
    fn default() -> Self {
        Self::new()
    }
}

/// What a route object holds that the address of the page chooses.
const ROUTE_PARTS: &[&str] = &["query", "params", "hash", "fullPath"];

impl Rule for VueRawHtml {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.text(&["v-html"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !sfc::is_component(cx.path()) {
            return;
        }
        let text = cx.text().as_bytes();
        let scripts = sfc::scripts(text);
        let attributes = sfc::template_attributes(text, &scripts.blocks, b"v-html");
        if attributes.is_empty() {
            return;
        }
        let mut routes = vec!["$route".to_owned()];
        for call in calls::named(cx, &["useRoute"]) {
            let declarator = unparen_parent(call);
            if let Some(name) = declarator.filter(|d| d.kind() == DECLARATOR).and_then(|d| d.child(NAME)) {
                routes.push(String::from_utf8_lossy(name.text()).into_owned());
            }
        }
        let props = props(cx);
        for (start, value) in attributes {
            let value = String::from_utf8_lossy(value);
            let expr = value.trim();
            let what = if reads_route(expr, &routes) {
                Some("the address of the page")
            } else if is_prop(expr, &props) {
                Some("a prop")
            } else {
                None
            };
            let Some(what) = what else { continue };
            let offset = value.len() - value.trim_start().len();
            let at = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
            let span = Span::new(at(start + offset), at(start + offset + expr.len()));
            cx.report_span(span, String::new(), format!("`v-html` inserts {what} as HTML, without escaping"))
                .emit();
        }
    }
}

/// The node around a call, through parentheses.
fn unparen_parent(call: tx0_syntax::SyntaxNode<'_>) -> Option<tx0_syntax::SyntaxNode<'_>> {
    let mut at = call;
    while let Some(p) = at.parent().filter(|p| p.kind() == PAREN_EXPR) {
        at = p;
    }
    at.parent()
}

/// Whether an expression without calls reads a part of the route that the address chooses:
/// `$route.query.q`, `route.params.id`, `useRoute().hash`.
fn reads_route(expr: &str, routes: &[String]) -> bool {
    let expr = expr.replace("useRoute()", "$route");
    if expr.contains('(') {
        return false;
    }
    let bounded =
        |c: Option<char>| c.is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '$' || c == '.'));
    routes.iter().any(|r| {
        ROUTE_PARTS.iter().any(|part| {
            let needle = format!("{r}.{part}");
            expr.match_indices(&needle).any(|(at, _)| {
                let end = at + needle.len();
                let after = expr[end..].chars().next();
                bounded(expr[..at].chars().next_back())
                    && after.is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '$'))
            })
        })
    })
}

/// Whether an expression is a prop as it is: `title`, `props.title` or `$props.title`.
fn is_prop(expr: &str, props: &[String]) -> bool {
    let name = expr.strip_prefix("props.").or_else(|| expr.strip_prefix("$props.")).unwrap_or(expr);
    props.iter().any(|p| p == name)
}

/// The props a component declares: with `defineProps` in `<script setup>`, by a type or an
/// object, or in the `props` of its options.
fn props(cx: &Context<'_>) -> Vec<String> {
    let mut out = Vec::new();
    for call in calls::named(cx, &["defineProps"]) {
        if call.kind() != CALL_EXPR || callee(call).is_none_or(|c| c.text() != b"defineProps") {
            continue;
        }
        if let Some(object) = arguments(call).first().map(|a| unparen(*a)) {
            if object.kind() == OBJECT_EXPR {
                out.extend(vue::members(object).into_iter().map(|(n, _)| n));
            } else if object.kind() == ARRAY_EXPR {
                out.extend(object.children().filter_map(calls::string));
            }
        }
        let types = call.child(TYPE_ARGS).and_then(|t| t.children().find(|c| c.kind() == OBJECT_TYPE));
        for signature in types.iter().flat_map(|t| t.children()).filter(|s| s.kind() == PROPERTY_SIGNATURE) {
            if let Some(name) = signature.first_token().filter(|t| is_name_token(*t)) {
                out.push(String::from_utf8_lossy(name.text()).into_owned());
            }
        }
    }
    for options in vue::components(cx) {
        out.extend(vue::prop_names(options));
    }
    out
}
