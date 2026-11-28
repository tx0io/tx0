use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ASSIGN_EXPR, CALL_EXPR};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, member, operation, recovered, string_constant, unparen};

/// `element.innerHTML = message`, `node.insertAdjacentHTML("beforeend", row)`,
/// `document.write(html)`: these parse a string as HTML. If any part of it comes from a
/// user, a URL or a server response, it can carry a `<script>` or an `onerror` handler that
/// runs in the page, which is cross-site scripting.
///
/// Reported are assignments to `innerHTML` and `outerHTML`, calls of `insertAdjacentHTML`,
/// and `document.write` and `document.writeln` on the global `document`, whose HTML is not
/// a string literal. `textContent` sets text without parsing it.
pub(crate) struct HtmlStringSink(RuleInfo);

impl HtmlStringSink {
    pub(crate) fn new() -> Self {
        Self(info(
            "html-string-sink",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-79"],
            "a computed string is parsed as HTML through `innerHTML`, `insertAdjacentHTML` or `document.write`",
        ))
    }
}

impl Default for HtmlStringSink {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HtmlStringSink {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR, CALL_EXPR]).text(&["HTML", "write"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Every sink below is spelled with `HTML` or `write`.
        if !cx.text().contains("HTML") && !cx.text().contains("write") {
            return;
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|o| o.operator == "=" || o.operator == "+=") else {
                continue;
            };
            let Some((_, name @ ("innerHTML" | "outerHTML"))) = member(op.left) else { continue };
            if string_constant(unparen(op.right)).is_some() || recovered(assign) {
                continue;
            }
            cx.report(assign, format!("this sets `{name}` from a computed string, which is parsed as HTML"))
                .note("use `textContent`, or build the elements with DOM methods")
                .emit();
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((object, method)) = call.first_child().and_then(member) else { continue };
            if !matches!(method, "insertAdjacentHTML" | "write" | "writeln") {
                continue;
            }
            let args = arguments(call);
            let html = match method {
                "insertAdjacentHTML" => args.get(1),
                "write" | "writeln" => {
                    let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                    if scopes.global(object) != Some("document") {
                        continue;
                    }
                    args.first()
                }
                _ => continue,
            };
            let Some(html) = html.map(|h| unparen(*h)) else { continue };
            if string_constant(html).is_some() || recovered(call) {
                continue;
            }
            cx.report(call, format!("`{method}` parses this computed string as HTML")).emit();
        }
    }
}
