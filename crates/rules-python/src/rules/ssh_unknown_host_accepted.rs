use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{method_call, only_argument, qualified};
use crate::scope::Scopes;

use super::info;

/// `AutoAddPolicy` and `WarningPolicy` let the client connect to a server it has never seen
/// and trust whatever key it presents, so anyone between client and server can pose as the
/// server and read the session. Known keys belong in a `known_hosts` file loaded with
/// `load_system_host_keys` or `load_host_keys`, and `RejectPolicy` refuses the rest.
pub(crate) struct SshUnknownHostAccepted(RuleInfo);

impl SshUnknownHostAccepted {
    pub(crate) fn new() -> Self {
        Self(info(
            "ssh-unknown-host-accepted",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-295"],
            "a `paramiko` SSH client accepts servers whose host key it does not know",
        ))
    }
}

impl Default for SshUnknownHostAccepted {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SshUnknownHostAccepted {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, b"set_missing_host_key_policy")) = method_call(call) else { continue };
            let Some(policy) = only_argument(call) else { continue };
            let class = if policy.kind() == CALL_EXPR { policy.first_child() } else { Some(policy) };
            let Some(class) = class else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let path = qualified(scopes, class);
            let name = match path.as_deref() {
                Some("paramiko.AutoAddPolicy" | "paramiko.client.AutoAddPolicy") => "AutoAddPolicy",
                Some("paramiko.WarningPolicy" | "paramiko.client.WarningPolicy") => "WarningPolicy",
                _ => continue,
            };
            cx.report(
                policy,
                format!("`{name}` trusts the key of any server the client has not seen before"),
            )
            .emit();
        }
    }
}
