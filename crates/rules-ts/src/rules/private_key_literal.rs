use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{LITERAL, NO_SUBST_TEMPLATE, STRING, TEMPLATE_EXPR};

use super::info;

/// A private key in the source is readable by everyone with access to the repository, its
/// history and every build made from it, and cannot be rotated without a code change.
///
/// Reported are string and template literals that contain the header of a PEM private
/// key, such as `-----BEGIN RSA PRIVATE KEY-----`, followed by key data. A header alone,
/// as in code that parses keys, is left alone.
pub(crate) struct PrivateKeyLiteral(RuleInfo);

impl PrivateKeyLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "private-key-literal",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-321"],
            "a string literal contains a PEM private key",
        ))
    }
}

impl Default for PrivateKeyLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PrivateKeyLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let literals: Vec<_> = cx.nodes_of(LITERAL).chain(cx.nodes_of(TEMPLATE_EXPR)).collect();
        for literal in literals {
            let Some(token) = literal.first_token() else { continue };
            if token.kind() != STRING && token.kind() != NO_SUBST_TEMPLATE && literal.kind() != TEMPLATE_EXPR
            {
                continue;
            }
            if literal.kind() == TEMPLATE_EXPR && literal.parent().is_some_and(|p| p.kind() == TEMPLATE_EXPR)
            {
                continue;
            }
            if holds_key(cx.text_of(literal)) {
                cx.report(literal, "this literal contains a private key").emit();
            }
        }
    }
}

/// Whether text holds a PEM private key header followed by at least a line of base64.
fn holds_key(text: &str) -> bool {
    let Some(start) = text.find("-----BEGIN ") else { return false };
    let rest = &text[start + 11..];
    let Some(end) = rest.find("-----") else { return false };
    if !rest[..end].ends_with("PRIVATE KEY") {
        return false;
    }
    let body = rest[end + 5..].replace("\\n", "\n");
    let data: String = body.chars().take_while(|c| *c != '-').filter(|c| !c.is_whitespace()).collect();
    data.len() >= 40
        && data
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '=' || c == ':' || c == ',')
}
