use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

use super::support::{calls_named, is_true};

/// Apache XML-RPC's vendor extensions add types beyond the standard, among them
/// serialized Java objects. With `setEnabledForExtensions(true)` a client or server
/// deserializes what the other side sends (CWE-502), which has been used to run code on
/// servers.
///
/// Reported is `setEnabledForExtensions(true)`.
pub(crate) struct XmlRpcExtensions(RuleInfo);

impl XmlRpcExtensions {
    pub(crate) fn new() -> Self {
        Self(info(
            "rpc-object-extensions",
            Tier::Default,
            Level::Error,
            &["security", "cwe-502"],
            "the vendor extensions of Apache XML-RPC are switched on, which lets requests deserialize objects",
        ))
    }
}

impl Default for XmlRpcExtensions {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for XmlRpcExtensions {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["setEnabledForExtensions"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["setEnabledForExtensions"]) {
            if call.receiver.is_some() && call.arguments().last().is_some_and(is_true) {
                found.push((node, "the XML-RPC extensions let the other side send serialized Java objects"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
