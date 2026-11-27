use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, TUPLE_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, callee_last};
use crate::syntax::{string_value, unparen};

/// `sock.bind(("0.0.0.0", 8080))`, `app.run(host="0.0.0.0")`: listening on every
/// interface makes a service reachable from every network the machine is on, not only
/// from the one it is meant for (CWE-200). Listening on `127.0.0.1`, or on the address
/// of one interface, limits who can connect.
///
/// Reported are the addresses `0.0.0.0` and `::` as the first element of the tuple given
/// to a `bind` method, and as a `host` keyword argument.
pub(crate) struct ListenOnAnyAddress(RuleInfo);

impl ListenOnAnyAddress {
    pub(crate) fn new() -> Self {
        Self(info(
            "listen-on-any-address",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-200"],
            "a socket or server is given the address `0.0.0.0` or `::`",
        ))
    }
}

impl Default for ListenOnAnyAddress {
    fn default() -> Self {
        Self::new()
    }
}

fn everywhere(node: SyntaxNode<'_>) -> bool {
    string_value(unparen(node)).is_some_and(|v| v.value == b"0.0.0.0" || v.value == b"::")
}

impl Rule for ListenOnAnyAddress {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(args) = Args::of(call) else { continue };
            let address = if callee_last(call) == Some(b"bind") {
                args.positional
                    .first()
                    .map(|a| unparen(*a))
                    .filter(|a| a.kind() == TUPLE_EXPR)
                    .and_then(tx0_syntax::SyntaxNode::first_child)
            } else {
                None
            };
            let Some(address) = address
                .filter(|a| everywhere(*a))
                .or_else(|| args.keyword("host").filter(|h| everywhere(*h)))
            else {
                continue;
            };
            cx.report(address, "this listens on every network interface of the machine")
                .note("listen on `127.0.0.1` or on the one interface that should be reachable")
                .emit();
        }
    }
}
