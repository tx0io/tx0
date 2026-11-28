use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::called;

/// `HostKeyCallback: ssh.InsecureIgnoreHostKey()`: an SSH client that accepts any host key
/// cannot tell the server it meant from one that sits in between, which then sees the
/// password, the commands and their output. `knownhosts.New` checks keys against a
/// `known_hosts` file; `ssh.FixedHostKey` against one known key.
///
/// Reported are calls of `InsecureIgnoreHostKey` of `golang.org/x/crypto/ssh`, resolved
/// through the imports.
pub(crate) struct SshHostKeyIgnored(RuleInfo);

impl SshHostKeyIgnored {
    pub(crate) fn new() -> Self {
        Self(info(
            "ssh-host-key-ignored",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-322"],
            "an SSH client accepts any host key, so it cannot tell the server from an impostor",
        ))
    }
}

impl Default for SshHostKeyIgnored {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SshHostKeyIgnored {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["golang.org/x/crypto/ssh"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"golang.org/x/crypto/ssh") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"golang.org/x/crypto/ssh", b"InsecureIgnoreHostKey")) {
                continue;
            }
            cx.report(call, "the SSH client accepts every host key")
                .note("check keys with `knownhosts.New` or `ssh.FixedHostKey`")
                .emit();
        }
    }
}
