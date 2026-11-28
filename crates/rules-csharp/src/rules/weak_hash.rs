use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::OBJECT_CREATION;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::calls_named;
use crate::types::{type_child, type_text};

/// Collisions for MD5 and SHA-1 can be computed, so they no longer protect the integrity of
/// data, signatures or stored passwords. SHA-256 or stronger hashes do. Uses for checksums
/// that need no security, such as cache keys, can be suppressed with a reason.
pub(crate) struct WeakHash(RuleInfo);

impl WeakHash {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-hash",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-328"],
            "a broken hash algorithm, MD5 or SHA-1, is used",
        ))
    }
}

impl Default for WeakHash {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakHash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const TYPES: [&str; 7] = [
            "MD5CryptoServiceProvider",
            "SHA1CryptoServiceProvider",
            "SHA1Managed",
            "MD5Cng",
            "SHA1Cng",
            "HMACMD5",
            "HMACSHA1",
        ];
        const FACTORIES: [&str; 2] = ["MD5", "SHA1"];
        for creation in cx.nodes_of(OBJECT_CREATION) {
            let Some(simple) = created(creation) else { continue };
            if TYPES.contains(&simple.as_str()) {
                cx.report(creation, format!("`{simple}` is a broken hash algorithm")).emit();
            }
        }
        for call in calls_named(cx, &["Create"]) {
            let Some(receiver) = call.receiver else { continue };
            let owner = String::from_utf8_lossy(receiver.text()).into_owned();
            let simple = owner.rsplit('.').next().unwrap_or(&owner).to_owned();
            if FACTORIES.contains(&simple.as_str()) {
                cx.report(call.node, format!("`{simple}` is a broken hash algorithm")).emit();
            }
        }
    }
}

/// The simple name of the type an object creation creates: `MD5CryptoServiceProvider` for
/// `new System.Security.Cryptography.MD5CryptoServiceProvider()`.
fn created(creation: SyntaxNode<'_>) -> Option<String> {
    let name = type_text(type_child(creation)?);
    let simple = name.rsplit('.').next().unwrap_or(&name);
    Some(simple.split('<').next().unwrap_or(simple).to_owned())
}
