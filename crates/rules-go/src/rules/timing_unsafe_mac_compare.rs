use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `if !bytes.Equal(mac, expected)`: `bytes.Equal` returns at the first byte that differs,
/// so the time it takes tells an attacker how many leading bytes of a forged MAC or
/// signature were right, and lets them find a valid one byte by byte. `hmac.Equal` and
/// `subtle.ConstantTimeCompare` take the same time whatever the bytes are.
///
/// Reported is a call of `bytes.Equal` or `reflect.DeepEqual` with an argument whose
/// names, split at case changes and underscores, contain the word `mac`, `hmac`,
/// `signature` or `sig`, in a file that imports `crypto/hmac`, `crypto/ed25519`,
/// `crypto/ecdsa` or `crypto/rsa`.
pub(crate) struct TimingUnsafeMacCompare(RuleInfo);

impl TimingUnsafeMacCompare {
    pub(crate) fn new() -> Self {
        Self(info(
            "timing-unsafe-mac-compare",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-208"],
            "a MAC or signature is compared in time that depends on its content",
        ))
    }
}

impl Default for TimingUnsafeMacCompare {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether an identifier contains one of the words, split at case changes, digits and
/// underscores: `expectedMAC`, `sig_bytes`, `hmacSum`.
fn mentions_mac(ident: &[u8]) -> bool {
    let mut words: Vec<Vec<u8>> = Vec::new();
    let mut current = Vec::new();
    for (i, &b) in ident.iter().enumerate() {
        let boundary = b == b'_'
            || (b.is_ascii_uppercase()
                && i > 0
                && (ident[i - 1].is_ascii_lowercase()
                    || ident.get(i + 1).is_some_and(u8::is_ascii_lowercase)
                        && ident[i - 1].is_ascii_uppercase()));
        if boundary && !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
        if b != b'_' {
            current.push(b.to_ascii_lowercase());
        }
    }
    words.push(current);
    words.iter().any(|w| matches!(w.as_slice(), b"mac" | b"hmac" | b"signature" | b"sig"))
}

fn secret(arg: SyntaxNode<'_>) -> bool {
    std::iter::once(arg)
        .chain(arg.descendants())
        .filter_map(|n| {
            n.child_token(tx0_go::kind::IDENT)
                .or_else(|| n.first_token().filter(|_| n.kind() == tx0_go::kind::NAME))
        })
        .any(|t| mentions_mac(t.text()))
}

impl Rule for TimingUnsafeMacCompare {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"bytes") && !scope::imports(tree, b"reflect") {
            return;
        }
        let signing = [&b"crypto/hmac"[..], b"crypto/ed25519", b"crypto/ecdsa", b"crypto/rsa"];
        if !signing.iter().any(|p| scope::imports(tree, p)) {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(called(&scopes, call), Some((b"bytes", b"Equal") | (b"reflect", b"DeepEqual"))) {
                continue;
            }
            if arguments(call).iter().any(|a| secret(*a)) {
                cx.report(call, "the comparison stops at the first differing byte, which leaks timing")
                    .note("compare with `hmac.Equal` or `subtle.ConstantTimeCompare`")
                    .emit();
            }
        }
    }
}
