use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ARRAY_ELEMENT, CONDITIONAL_EXPR, ELSEIF_CLAUSE, FALSE_KW, FAT_ARROW, IF_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{calls, int_value, literal_keyword, plain_name, string_value};

/// `curl_setopt($ch, CURLOPT_SSL_VERIFYPEER, false)` and `'verify_peer' => false`: turning
/// off certificate checks lets anyone on the network path pose as the server and read or
/// change the traffic. cURL options, set one by one or in an array, stream context
/// options, and the `verify` option of HTTP clients such as Guzzle are checked. A setting
/// made under a condition about verification follows a switch the user sets and is left
/// alone.
pub(crate) struct TlsVerificationDisabled(RuleInfo);

impl TlsVerificationDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "tls-verification-disabled",
            Tier::Default,
            Level::Error,
            &["security", "cwe-295"],
            "TLS certificate or host name verification is turned off",
        ))
    }
}

/// Whether a value turns a check off: `false`, `0`, or for host name checks also `1`,
/// which cURL does not accept as checking.
fn off(value: SyntaxNode<'_>, host: bool) -> bool {
    literal_keyword(value) == Some(FALSE_KW)
        || int_value(value) == Some(0)
        || host && int_value(value) == Some(1)
}

/// The option an array key or constant names, if it is a verification option.
fn option(key: SyntaxNode<'_>) -> Option<(&'static str, bool)> {
    if let Some(name) = plain_name(key) {
        return match name.as_str() {
            "curlopt_ssl_verifypeer" => Some(("CURLOPT_SSL_VERIFYPEER", false)),
            "curlopt_ssl_verifyhost" => Some(("CURLOPT_SSL_VERIFYHOST", true)),
            "curlopt_proxy_ssl_verifypeer" => Some(("CURLOPT_PROXY_SSL_VERIFYPEER", false)),
            _ => None,
        };
    }
    match string_value(key)?.as_str() {
        "verify_peer" => Some(("verify_peer", false)),
        "verify_peer_name" => Some(("verify_peer_name", false)),
        "verify" => Some(("verify", false)),
        _ => None,
    }
}

/// Whether the setting is made under a condition about verification, as in
/// `if (!$options['verify'])`: then it follows a switch that the user sets.
fn configured(node: SyntaxNode<'_>) -> bool {
    node.ancestors().filter(|a| matches!(a.kind(), IF_STMT | ELSEIF_CLAUSE | CONDITIONAL_EXPR)).any(|a| {
        a.first_child().is_some_and(|c| {
            let text = String::from_utf8_lossy(c.text()).to_ascii_lowercase();
            ["verify", "ssl", "secure", "insecure", "cert"].iter().any(|w| text.contains(w))
        })
    })
}

impl Rule for TlsVerificationDisabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found: Vec<(SyntaxNode<'_>, &'static str)> = Vec::new();
        for call in calls(cx).filter(|c| c.name() == "curl_setopt") {
            let (Some(key), Some(value)) = (call.arg(1), call.arg(2)) else { continue };
            if let Some((name, host)) = option(key).filter(|(n, _)| n.starts_with("CURLOPT"))
                && off(value, host)
            {
                found.push((call.node, name));
            }
        }
        for element in cx.nodes_of(ARRAY_ELEMENT) {
            if element.child_token(FAT_ARROW).is_none() {
                continue;
            }
            let mut parts = element.children();
            let (Some(key), Some(value)) = (parts.next(), parts.next()) else { continue };
            if let Some((name, host)) = option(key)
                && off(value, host)
                && (name != "verify" || literal_keyword(value) == Some(FALSE_KW))
            {
                found.push((element, name));
            }
        }
        found.retain(|(node, _)| !configured(*node));
        for (node, name) in found {
            cx.report(node, format!("`{name}` turns off certificate verification"))
                .note("anyone on the network path can pose as the server; keep verification on and configure trusted certificates instead")
                .emit();
        }
    }
}
