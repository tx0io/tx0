use tx0_php::kind::NAME_EXPR;
use tx0_rule::Context;

use crate::syntax::plain_name;

rule! {
    /// `CURL_SSLVERSION_TLSv1_0` or `STREAM_CRYPTO_METHOD_SSLv3_CLIENT`: SSL 2 and 3 and
    /// TLS 1.0 and 1.1 have known attacks and are switched off by current servers and
    /// browsers. Let the library choose, or ask for TLS 1.2 or later. Constants are reported
    /// where they choose the protocol of a connection, not where they are listed.
    WeakTlsVersion,
    "weak-tls-version",
    Default,
    Error,
    ["security", "cwe-327"],
    "a connection is set to use SSL or TLS before 1.2",
}

fn weak(name: &str) -> bool {
    let tail = name.strip_prefix("curl_sslversion_").or_else(|| name.strip_prefix("stream_crypto_method_"));
    let Some(tail) = tail else { return false };
    let version = tail.trim_end_matches("_client").trim_end_matches("_server");
    matches!(
        version,
        "sslv2" | "sslv3" | "sslv23" | "tlsv1" | "tlsv1_0" | "tlsv1_1" | "max_tlsv1_0" | "max_tlsv1_1"
    )
}

/// Whether a constant is used to choose the protocol of a connection: as the value of
/// `CURLOPT_SSLVERSION`, of a `crypto_method` option, or of `stream_socket_enable_crypto`,
/// alone or combined with `|`. A constant listed in a table or compared is not.
fn selects(node: tx0_syntax::SyntaxNode<'_>) -> bool {
    use tx0_php::kind::*;
    let mut current = node;
    while let Some(parent) = current.parent() {
        match parent.kind() {
            PAREN_EXPR => current = parent,
            BINARY_EXPR if parent.child_tokens().next().is_some_and(|t| t.kind() == PIPE) => current = parent,
            ARG_LIST => {
                let Some(call) = parent.parent().and_then(crate::syntax::Call::of) else { return false };
                let position = parent.children().position(|c| c == current);
                return match call.name() {
                    "curl_setopt" => {
                        position == Some(2)
                            && call.arg(1).and_then(plain_name).is_some_and(|n| n == "curlopt_sslversion")
                    }
                    "stream_socket_enable_crypto" => position == Some(2),
                    _ => false,
                };
            }
            ARRAY_ELEMENT => {
                let key =
                    parent.first_child().filter(|k| *k != current).and_then(crate::syntax::string_value);
                return key.is_some_and(|k| k == "crypto_method" || k == "sslversion")
                    || parent
                        .first_child()
                        .filter(|k| *k != current)
                        .and_then(plain_name)
                        .is_some_and(|k| k == "curlopt_sslversion");
            }
            _ => return false,
        }
    }
    false
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("CURL_SSLVERSION_") && !cx.text().contains("STREAM_CRYPTO_METHOD_") {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(NAME_EXPR)
        .filter_map(|n| Some((n, plain_name(n)?)))
        .filter(|(n, name)| weak(name) && selects(*n))
        .collect();
    for (node, _) in found {
        let text = crate::syntax::text(node);
        cx.report(node, format!("`{text}` selects an outdated protocol version"))
            .note("let the library choose, or require TLS 1.2 or later")
            .emit();
    }
}
