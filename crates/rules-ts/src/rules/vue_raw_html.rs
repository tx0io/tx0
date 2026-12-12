use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{DECLARATOR, NAME, PAREN_EXPR};

use super::{calls, info};
use crate::sfc;

/// Vue escapes what a template interpolates, except what `v-html` is given, which is
/// inserted as HTML. A value from the address of the page can be chosen by whoever writes
/// the link, and so can run script in the page of whoever follows it.
///
/// Reported are `v-html` attributes in the template of a single-file component whose value
/// reads the query, the parameters, the hash or the full path of the route, through
/// `$route`, `useRoute()` or a variable that holds it. A value passed through any call, such
/// as a sanitizer, is left alone. A prop is not reported: the component that passes it
/// decides what it holds, and most props given to `v-html` are markup the application
/// rendered itself.
pub(crate) struct VueRawHtml(RuleInfo);

impl VueRawHtml {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "vue-raw-html",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-79"],
            "`v-html` is given a value from the address of the page",
        );
        // 2: props are no longer reported.
        info.version = 2;
        Self(info)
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
        for (start, value) in attributes {
            let value = String::from_utf8_lossy(value);
            let expr = value.trim();
            if !reads_route(expr, &routes) {
                continue;
            }
            let offset = value.len() - value.trim_start().len();
            let at = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
            let span = Span::new(at(start + offset), at(start + offset + expr.len()));
            cx.report_span(
                span,
                String::new(),
                "`v-html` inserts the address of the page as HTML, without escaping",
            )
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
