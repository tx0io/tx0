use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{LITERAL, STRING};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::string_value;

/// A private key block or an access token of a well-known service written into a string
/// literal: anyone who can read the source, its history or the built binary can use it,
/// and it cannot be rotated without a new release. Secrets are read at run time from the
/// environment, a file or a secret store.
///
/// Reported are string literals that contain a PEM block whose type ends in
/// `PRIVATE KEY`, or that hold a token shaped like an AWS access key id (`AKIA` and 16
/// upper-case letters or digits), a GitHub token (`ghp_`, `gho_`, `ghu_`, `ghs_` or `ghr_`
/// and 36 letters or digits), a Slack token (`xoxb-`, `xoxp-`, `xoxa-` or `xoxr-` followed
/// by digits and dashes), or a Google API key (`AIza` and 35 more characters). Tokens
/// made of one repeated character, or containing `EXAMPLE`, are left alone.
pub(crate) struct SecretInLiteral(RuleInfo);

impl SecretInLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "secret-in-literal",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-798"],
            "a private key or a service token is written into a string literal",
        ))
    }
}

impl Default for SecretInLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SecretInLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == STRING) else { continue };
            if token.text().len() < 20 {
                continue;
            }
            let Some(value) = string_value(token.text()) else { continue };
            let Some(kind) = secret(&value) else { continue };
            cx.report(literal, format!("this string holds {kind}"))
                .note("read secrets at run time from the environment, a file or a secret store")
                .emit();
        }
    }
}

/// What kind of secret a string holds, if any.
fn secret(value: &[u8]) -> Option<&'static str> {
    let text = String::from_utf8_lossy(value);
    if let Some(at) = text.find("-----BEGIN ") {
        let header = &text[at + 11..];
        if header.split("-----").next().is_some_and(|t| t.ends_with("PRIVATE KEY"))
            && text.contains("-----END ")
        {
            return Some("a private key");
        }
    }
    if text.contains("EXAMPLE") {
        return None;
    }
    let shaped = |prefix: &str, len: usize, allowed: fn(u8) -> bool| {
        text.match_indices(prefix).any(|(at, _)| {
            let body = &text.as_bytes()[at + prefix.len()..];
            let token = &body[..body.len().min(len)];
            let bounded = body.get(len).is_none_or(|b| !b.is_ascii_alphanumeric());
            let before = at == 0 || !text.as_bytes()[at - 1].is_ascii_alphanumeric();
            token.len() == len
                && token.iter().all(|&b| allowed(b))
                && bounded
                && before
                && token.iter().any(|&b| b != token[0])
        })
    };
    let upper = |b: u8| b.is_ascii_uppercase() || b.is_ascii_digit();
    let alnum = |b: u8| b.is_ascii_alphanumeric();
    let key = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    if shaped("AKIA", 16, upper) {
        return Some("an AWS access key id");
    }
    if ["ghp_", "gho_", "ghu_", "ghs_", "ghr_"].iter().any(|p| shaped(p, 36, alnum)) {
        return Some("a GitHub token");
    }
    if shaped("AIza", 35, key) {
        return Some("a Google API key");
    }
    let slack = ["xoxb-", "xoxp-", "xoxa-", "xoxr-"].iter().any(|p| {
        text.match_indices(p).any(|(at, _)| {
            let body = &text.as_bytes()[at + p.len()..];
            let run = body.iter().take_while(|b| b.is_ascii_alphanumeric() || **b == b'-').count();
            run >= 20 && body[..run].iter().filter(|b| b.is_ascii_digit()).count() >= 10
        })
    });
    slack.then_some("a Slack token")
}
