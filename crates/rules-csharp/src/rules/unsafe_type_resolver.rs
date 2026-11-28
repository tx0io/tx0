use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::OBJECT_CREATION;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::types::{type_child, type_text};

/// With a `SimpleTypeResolver`, `JavaScriptSerializer` creates the types named in the `__type`
/// fields of the JSON it reads, so untrusted input decides which code runs while it is
/// deserialized.
pub(crate) struct UnsafeTypeResolver(RuleInfo);

impl UnsafeTypeResolver {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsafe-type-resolver",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-502"],
            "`JavaScriptSerializer` is given a `SimpleTypeResolver`, which lets the input choose types",
        ))
    }
}

impl Default for UnsafeTypeResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnsafeTypeResolver {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for creation in cx.nodes_of(OBJECT_CREATION) {
            if created(creation).as_deref() == Some("SimpleTypeResolver") {
                cx.report(creation, "`SimpleTypeResolver` lets the JSON choose the types that are created")
                    .emit();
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
