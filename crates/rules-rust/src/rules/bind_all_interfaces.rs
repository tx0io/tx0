use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Binding to all interfaces exposes the service to every network the machine is on, not
    /// only to the local one. Services meant for local use bind to `127.0.0.1`.
    BindAllInterfaces, "listen-on-all-interfaces", Strict, Warning, ["security", "cwe-1327"],
    "a server binds to `0.0.0.0` or `[::]`, which accepts connections from every network"
}

impl BindAllInterfaces {
    fn run(cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(value) = literal.first_token().and_then(string_value) else { continue };
            if !(value.starts_with("0.0.0.0:") || value.starts_with("[::]:")) {
                continue;
            }
            cx.report(literal, format!("`{value}` accepts connections on every network interface")).emit();
        }
    }
}
