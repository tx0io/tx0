use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `net.Listen("tcp", "0.0.0.0:8080")`: the unspecified address accepts connections on
/// every network interface of the machine, including public ones, so a service meant for
/// the local machine or one network is reachable from all of them. Binding to
/// `127.0.0.1` or the address of the intended interface limits that.
///
/// Reported are constant addresses whose host is `0.0.0.0` or `[::]`, given to `Listen`
/// or `ListenPacket` of `net`, or to `ListenAndServe` or `ListenAndServeTLS` of
/// `net/http`, resolved through the imports. An address with an empty host, as `":8080"`,
/// listens on all interfaces too but is the common way to serve everyone on purpose, so
/// it is left alone. Containers and servers bind to all interfaces on purpose, so the rule
/// is strict.
pub(crate) struct ListenAllInterfaces(RuleInfo);

impl ListenAllInterfaces {
    pub(crate) fn new() -> Self {
        Self(info(
            "listen-all-interfaces",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-1327"],
            "a server listens on the unspecified address, which accepts connections on every interface",
        ))
    }
}

impl Default for ListenAllInterfaces {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ListenAllInterfaces {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["net", "net/http"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"net") && !scope::imports(tree, b"net/http") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let at = match called(&scopes, call) {
                Some((b"net", b"Listen" | b"ListenPacket")) => 1,
                Some((b"net/http", b"ListenAndServe" | b"ListenAndServeTLS")) => 0,
                _ => continue,
            };
            let Some(address) = arguments(call).get(at).copied() else { continue };
            let Some(value) = scopes.constant_string(address) else { continue };
            if !value.starts_with(b"0.0.0.0:") && !value.starts_with(b"[::]:") && value != b"0.0.0.0" {
                continue;
            }
            let shown = String::from_utf8_lossy(&value).into_owned();
            cx.report(address, format!("`{shown}` accepts connections on every network interface"))
                .note("bind to the address of the interface that should be reachable")
                .emit();
        }
    }
}
