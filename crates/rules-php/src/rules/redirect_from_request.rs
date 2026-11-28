use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, report_input};
use crate::syntax::{Call, calls, string_value};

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
/// headers, `wp_redirect` and `redirect` are checked; allow only known paths or hosts.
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
        for (call, arg) in sinks {
            report_input(cx, call, arg, "the redirect", "allow only known paths or hosts");
        }
    }
}
