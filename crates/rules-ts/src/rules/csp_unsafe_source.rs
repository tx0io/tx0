use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ARRAY_EXPR, PROPERTY};

use super::{calls, info};
use crate::syntax::unparen;

/// A Content Security Policy is the last line of defence against injected script. The
/// sources `'unsafe-inline'` and `'unsafe-eval'` in its script directives allow exactly
/// the inline script and `eval` that an injection relies on.
///
/// Reported are the string literals `'unsafe-inline'` and `'unsafe-eval'` in the value of
/// a `scriptSrc`, `script-src`, `defaultSrc` or `default-src` property, alone or in a list, as helmet and
/// similar middleware take the directives, and in a literal `Content-Security-Policy`
/// header value.
pub(crate) struct CspUnsafeSource(RuleInfo);

impl CspUnsafeSource {
    pub(crate) fn new() -> Self {
        Self(info(
            "csp-unsafe-source",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-693"],
            "a content security policy allows inline script or `eval`",
        ))
    }
}

impl Default for CspUnsafeSource {
    fn default() -> Self {
        Self::new()
    }
}

const DIRECTIVES: [&[u8]; 6] =
    [b"scriptsrc", b"script-src", b"defaultsrc", b"default-src", b"scriptsrcelem", b"script-src-elem"];

impl Rule for CspUnsafeSource {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PROPERTY])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for property in cx.nodes_of(PROPERTY) {
            let Some(name) = calls::property_name(property) else { continue };
            let name = name.to_ascii_lowercase();
            let Some(value) = property.children().last() else { continue };
            if name == b"content-security-policy" {
                if let Some(text) = calls::string(value).filter(|t| unsafe_script(t)) {
                    cx.report(value, format!("this policy allows {}", which(&text))).emit();
                }
                continue;
            }
            if !DIRECTIVES.contains(&name.as_slice()) {
                continue;
            }
            let value = unparen(value);
            let sources: Vec<_> =
                if value.kind() == ARRAY_EXPR { value.children().collect() } else { vec![value] };
            for literal in sources {
                let Some(text) = calls::string(literal) else { continue };
                if text == "'unsafe-inline'" || text == "'unsafe-eval'" {
                    cx.report(literal, format!("{text} allows the script an injection would add")).emit();
                }
            }
        }
    }
}

/// Whether a policy string allows inline script or `eval` in a script directive.
fn unsafe_script(policy: &str) -> bool {
    policy.split(';').any(|directive| {
        let mut parts = directive.split_whitespace();
        let name = parts.next().unwrap_or("").to_ascii_lowercase();
        DIRECTIVES.contains(&name.as_bytes()) && parts.any(|p| p == "'unsafe-inline'" || p == "'unsafe-eval'")
    })
}

fn which(policy: &str) -> &'static str {
    if policy.contains("'unsafe-eval'") { "`eval`" } else { "inline script" }
}
