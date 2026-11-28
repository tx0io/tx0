use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Logs are stored and read by more people than the data deserves. A password or token
    /// passed to `info!`, `debug!` and the other logging macros ends up there in clear text.
    SecretInLog, "secret-in-log-macro", Recommended, Warning, ["security", "cwe-532"],
    "a variable named like a password, token or secret is written with a logging macro"
}

impl SecretInLog {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            if !matches!(
                macro_name(call),
                Some("trace" | "debug" | "info" | "warn" | "error" | "println" | "eprintln")
            ) {
                continue;
            }
            // Logging macros keep their input as tokens: the template is the first string, the
            // values are the identifiers after it.
            let tokens: Vec<_> = call
                .children()
                .filter(|n| matches!(n.kind(), TOKEN_TREE | MACRO_ARGS))
                .flat_map(tx0_syntax::SyntaxNode::tokens)
                .collect();
            let template = tokens.iter().find_map(|t| string_value(*t)).unwrap_or("");
            let inline =
                template.split('{').skip(1).filter_map(|p| p.split(['}', ':']).next()).map(str::to_owned);
            let named = tokens.iter().filter(|t| t.kind() == IDENT).map(|t| text(*t).to_owned());
            let secret = inline.chain(named).find(|n| secret_name(n));
            if let Some(secret) = secret {
                cx.report(call, format!("`{secret}` is written to the log"))
                    .note("leave secrets out of log messages")
                    .emit();
            }
        }
    }
}

fn secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["password", "passwd", "secret", "token", "api_key", "apikey", "private_key", "credentials"]
        .iter()
        .any(|w| lower.ends_with(w))
        && lower != "token"
        && !["len", "count", "kind", "type", "id", "expired", "invalid"].iter().any(|w| lower.ends_with(w))
}
