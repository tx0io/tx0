use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::calls_named;

/// `ftplib.FTP(host)`, `telnetlib.Telnet(host)`: FTP and Telnet send passwords and data
/// unencrypted, so anyone on the network path can read and change them (CWE-319).
/// `ftplib.FTP_TLS`, SFTP or SSH encrypt the connection.
pub(crate) struct UnencryptedConnection(RuleInfo);

impl UnencryptedConnection {
    pub(crate) fn new() -> Self {
        Self(info(
            "unencrypted-connection",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-319"],
            "a connection is opened with FTP or Telnet, which encrypt nothing",
        ))
    }
}

impl Default for UnencryptedConnection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnencryptedConnection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &["ftplib.FTP", "telnetlib.Telnet"]) {
            cx.report(call, format!("`{name}` sends everything, passwords included, unencrypted"))
                .note("use an encrypted protocol such as `ftplib.FTP_TLS`, SFTP or SSH")
                .emit();
        }
    }
}
