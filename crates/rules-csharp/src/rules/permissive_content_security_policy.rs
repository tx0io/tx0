use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::LITERAL;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{string_value, text_has};

/// A Content Security Policy tells the browser which scripts a page may run, so that markup
/// injected into the page cannot run its own. `'unsafe-inline'` in the policy for scripts
/// allows exactly the inline scripts and event handlers an injection adds, and
/// `'unsafe-eval'` allows code built from strings; either leaves the policy without its
/// main protection. Nonces or hashes allow chosen inline scripts instead.
///
/// Reported are string literals that hold a policy whose `script-src` directive, or its
/// `default-src` when it has none, allows `'unsafe-inline'` without a nonce, a hash or
/// `'strict-dynamic'`, which make browsers ignore it, or allows `'unsafe-eval'`.
pub(crate) struct PermissiveContentSecurityPolicy(RuleInfo);

impl PermissiveContentSecurityPolicy {
    pub(crate) fn new() -> Self {
        Self(info(
            "permissive-content-security-policy",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-693"],
            "a content security policy lets pages run inline scripts or code built from strings",
        ))
    }
}

impl Default for PermissiveContentSecurityPolicy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PermissiveContentSecurityPolicy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !text_has(cx, &["unsafe-inline", "unsafe-eval"]) {
            return;
        }
        for literal in cx.nodes_of(LITERAL) {
            let Some(value) = string_value(literal) else { continue };
            if let Some(keyword) = weakness(&value) {
                cx.report(literal, format!("the policy allows `{keyword}` for scripts"))
                    .note("allow chosen inline scripts with nonces or hashes instead")
                    .emit();
            }
        }
    }
}

/// The keyword that weakens the script policy of a CSP text, if any.
fn weakness(policy: &str) -> Option<&'static str> {
    let directives: Vec<(String, Vec<&str>)> = policy
        .split(';')
        .filter_map(|d| {
            let mut words = d.split_whitespace();
            let name = words.next()?.to_ascii_lowercase();
            Some((name, words.collect()))
        })
        .collect();
    if !directives.iter().any(|(n, _)| n.ends_with("-src")) {
        return None;
    }
    let sources = directives
        .iter()
        .find(|(n, _)| n == "script-src")
        .or_else(|| directives.iter().find(|(n, _)| n == "default-src"))
        .map(|(_, s)| s)?;
    let has = |w: &str| sources.iter().any(|s| s.eq_ignore_ascii_case(w));
    if has("'unsafe-eval'") {
        return Some("'unsafe-eval'");
    }
    let overridden = sources.iter().any(|s| {
        let s = s.to_ascii_lowercase();
        s.starts_with("'nonce-")
            || s.starts_with("'sha256-")
            || s.starts_with("'sha384-")
            || s.starts_with("'sha512-")
            || s == "'strict-dynamic'"
    });
    (has("'unsafe-inline'") && !overridden).then_some("'unsafe-inline'")
}
