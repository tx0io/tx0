use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::OBJECT_CREATION;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::calls_named;
use crate::types::{type_child, type_text};

/// These serializers write type names into the data and create whatever types the data
/// names when reading it. Data from outside then decides which constructors and setters run,
/// which is enough to run arbitrary code. `System.Text.Json` and `DataContractSerializer`
/// with known types read only the types the code expects.
pub(crate) struct InsecureDeserializer(RuleInfo);

impl InsecureDeserializer {
    pub(crate) fn new() -> Self {
        Self(info(
            "insecure-deserializer",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-502"],
            "a serializer that can create any type from its input is used",
        ))
    }
}

impl Default for InsecureDeserializer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InsecureDeserializer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const TYPES: [&str; 5] = [
            "BinaryFormatter",
            "SoapFormatter",
            "NetDataContractSerializer",
            "LosFormatter",
            "ObjectStateFormatter",
        ];
        const FACTORIES: [&str; 0] = [];
        for creation in cx.nodes_of(OBJECT_CREATION) {
            let Some(simple) = created(creation) else { continue };
            if TYPES.contains(&simple.as_str()) {
                cx.report(creation, format!("`{simple}` can run code chosen by whoever controls the data"))
                    .emit();
            }
        }
        for call in calls_named(cx, &["Create"]) {
            let Some(receiver) = call.receiver else { continue };
            let owner = String::from_utf8_lossy(receiver.text()).into_owned();
            let simple = owner.rsplit('.').next().unwrap_or(&owner).to_owned();
            if FACTORIES.contains(&simple.as_str()) {
                cx.report(call.node, format!("`{simple}` can run code chosen by whoever controls the data"))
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
