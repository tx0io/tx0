use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, IDENT, MEMBER_ACCESS};
use tx0_rule::{Context, Rule};

use super::info;

/// In ECB mode equal blocks of plaintext give equal blocks of ciphertext, so the structure of
/// the data shows through the encryption. CBC with a random IV, or an authenticated mode such
/// as GCM, hides it.
pub(crate) struct EcbMode(RuleInfo);

impl EcbMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "ecb-mode",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-327"],
            "a block cipher is used in ECB mode, which shows patterns of the plaintext",
        ))
    }
}

impl Default for EcbMode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EcbMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for access in cx.nodes_of(MEMBER_ACCESS) {
            let last = access.child_tokens().filter(|t| t.kind() == IDENT).last();
            let Some(receiver) = access.first_child() else { continue };
            let sets_mode = access.parent().is_some_and(|p| {
                p.kind() == ASSIGN_EXPR && p.first_child().is_some_and(|l| l.text().ends_with(b"Mode"))
            });
            if sets_mode
                && last.is_some_and(|t| t.text() == b"ECB")
                && receiver.text().ends_with(b"CipherMode")
            {
                cx.report(access, "ECB mode shows patterns of the plaintext")
                    .note("use CBC with a random IV, or GCM")
                    .emit();
            }
        }
    }
}
