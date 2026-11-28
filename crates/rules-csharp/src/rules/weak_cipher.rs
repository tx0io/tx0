use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::OBJECT_CREATION;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::calls_named;
use crate::types::{type_child, type_text};

/// DES and RC2 have keys short enough to search, and triple DES has a block size small
/// enough that long messages leak. AES, through `Aes.Create()`, is the replacement.
pub(crate) struct WeakCipher(RuleInfo);

impl WeakCipher {
    pub(crate) fn new() -> Self {
        Self(info(
            "weak-cipher",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-327"],
            "a weak or obsolete cipher, DES, triple DES or RC2, is used",
        ))
    }
}

impl Default for WeakCipher {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakCipher {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const TYPES: [&str; 4] = [
            "DESCryptoServiceProvider",
            "TripleDESCryptoServiceProvider",
            "RC2CryptoServiceProvider",
            "RijndaelManaged",
        ];
        const FACTORIES: [&str; 3] = ["DES", "TripleDES", "RC2"];
        for creation in cx.nodes_of(OBJECT_CREATION) {
            let Some(simple) = created(creation) else { continue };
            if TYPES.contains(&simple.as_str()) {
                cx.report(creation, format!("`{simple}` is a weak or obsolete cipher")).emit();
            }
        }
        for call in calls_named(cx, &["Create"]) {
            let Some(receiver) = call.receiver else { continue };
            let owner = String::from_utf8_lossy(receiver.text()).into_owned();
            let simple = owner.rsplit('.').next().unwrap_or(&owner).to_owned();
            if FACTORIES.contains(&simple.as_str()) {
                cx.report(call.node, format!("`{simple}` is a weak or obsolete cipher")).emit();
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
