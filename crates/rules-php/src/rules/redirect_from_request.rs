use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{METHOD_CALL, NEW_EXPR, STATIC_CALL};
use tx0_rule::{Context, Rule};

use super::{info, report_input};
use crate::syntax::{Call, call_args, calls, method_name, plain_name, string_value};

/// Whether a header starts with `Location:`, as written at the start of a concatenation or
/// an interpolated string.
fn location(header: tx0_syntax::SyntaxNode<'_>) -> bool {
    let mut first = header;
    while let Some(left) = first.first_child().filter(|_| first.kind() == tx0_php::kind::BINARY_EXPR) {
        first = left;
    }
    let text = string_value(first).unwrap_or_else(|| String::from_utf8_lossy(first.text()).into_owned());
    text.trim_start_matches(['"', '\'']).to_ascii_lowercase().starts_with("location")
}

/// `header('Location: ' . $_GET['next'])`: a redirect target taken from the request
/// sends users wherever a crafted link says, such as a look-alike login page. `Location`
/// headers, `wp_redirect`, `redirect`, Laravel's `redirect()->to/away` and `Redirect::to`,
/// Symfony's `new RedirectResponse(...)` and `$this->redirect(...)` in a file that uses
/// Symfony are checked; allow only known paths or hosts. Input after a path, a host or an
/// app scheme the code writes, as `'/profile/' . $id`, `'?page=' . $p` or
/// `'myapp://open/' . $id`, cannot send the browser to another site and is left alone.
pub(crate) struct RedirectFromRequest(RuleInfo);

impl RedirectFromRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "redirect-from-request",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-601"],
            "a redirect target is taken from request input",
        ))
    }
}

impl Rule for RedirectFromRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let sinks: Vec<_> = calls(cx)
            .filter(|c| matches!(c.name(), "header" | "wp_redirect" | "redirect"))
            .filter_map(|c| Some((c.node, c.arg(0)?)))
            .filter(|(call, arg)| Call::of(*call).is_some_and(|c| c.name() != "header") || location(*arg))
            .collect();
        let mut sinks = sinks;
        for new in cx.nodes_of(NEW_EXPR) {
            let response = new
                .first_child()
                .and_then(plain_name)
                .is_some_and(|n| n == "redirectresponse" || n.ends_with("\\redirectresponse"));
            if response {
                sinks.extend(call_args(new).next().map(|a| (new, a)));
            }
        }
        let symfony = cx.text_has("Symfony\\");
        for call in [METHOD_CALL, STATIC_CALL].into_iter().flat_map(|k| cx.nodes_of(k)).collect::<Vec<_>>() {
            let Some(name) = method_name(call) else { continue };
            let Some(receiver) = call.first_child() else { continue };
            let target = match name.as_str() {
                // `$this->redirect($url)` of Symfony's controllers.
                "redirect" => symfony && receiver.text() == b"$this",
                // Laravel's `redirect()->to($url)`, `redirect()->away($url)`, `Redirect::to($url)`.
                "to" | "away" => {
                    Call::of(receiver).is_some_and(|c| c.name() == "redirect" && c.arg_count() == 0)
                        || plain_name(receiver)
                            .is_some_and(|n| n == "redirect" || n.ends_with("\\facades\\redirect"))
                }
                _ => false,
            };
            if target {
                sinks.extend(call_args(call).next().map(|a| (call, a)));
            }
        }
        for (call, arg) in sinks {
            let header = Call::of(call).is_some_and(|c| c.name() == "header");
            let prefix: &[u8] = if header { b"location:" } else { b"" };
            let Some(arg) =
                crate::urls::deciding_target(arg, prefix, &|n| crate::taint::input(cx, n).is_some())
            else {
                continue;
            };
            report_input(cx, call, arg, "the redirect", "allow only known paths or hosts");
        }
    }
}
