use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, CONDITIONAL_EXPR, MEMBER_ACCESS, NAME_REF, SWITCH_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{bool_value, in_test_code, operation, text_has, unparen};

/// Mail and file transfers without TLS send the login and the content in clear text, for
/// anyone on the network path to read or change. `EnableSsl = false` on an `SmtpClient` or
/// an `FtpWebRequest`, and `SecureSocketOptions.None` for a `MailKit` client, switch the
/// encryption off. `SecureSocketOptions.None` as one side of a choice, as in
/// `useTls ? SecureSocketOptions.StartTls : SecureSocketOptions.None`, is left alone, and so
/// are tests, which often talk to a local test server.
pub(crate) struct TransferWithoutTls(RuleInfo);

impl TransferWithoutTls {
    pub(crate) fn new() -> Self {
        Self(info(
            "transfer-without-tls",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-319"],
            "a mail or file transfer client is set to send without encryption",
        ))
    }
}

impl Default for TransferWithoutTls {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TransferWithoutTls {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !text_has(cx, &["EnableSsl", "SecureSocketOptions.None"]) || in_test_code(cx, cx.tree().root()) {
            return;
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|op| op.operator == "=") else { continue };
            let target = unparen(op.left);
            let named = (target.kind() == NAME_REF || target.kind() == MEMBER_ACCESS)
                && (target.text() == b"EnableSsl" || target.text().ends_with(b".EnableSsl"));
            if named && bool_value(op.right) == Some(false) {
                cx.report(assign, "the transfer is set to run without TLS")
                    .note("set `EnableSsl` to `true`")
                    .emit();
            }
        }
        for access in cx.nodes_of(MEMBER_ACCESS) {
            // A choice between options, as in `useTls ? ... : SecureSocketOptions.None`, is configured.
            let chosen =
                access.ancestors().take(6).any(|a| a.kind() == CONDITIONAL_EXPR || a.kind() == SWITCH_EXPR);
            if access.text().ends_with(b"SecureSocketOptions.None") && !chosen {
                cx.report(access, "the mail connection is set to run without TLS")
                    .note("use `SecureSocketOptions.StartTls` or `SslOnConnect`")
                    .emit();
            }
        }
    }
}
