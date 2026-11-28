use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `DocumentBuilderFactory.newInstance()` and the other JAXP factories resolve external
/// entities by default, so a document can make the parser read local files or make network
/// requests. Reported when the file never calls `setFeature`, `setAttribute`, `setProperty` or
/// `setExpandEntityReferences` to configure them.
pub(crate) struct XmlExternalEntities(RuleInfo);

impl XmlExternalEntities {
    pub(crate) fn new() -> Self {
        Self(info(
            "xml-parser-without-hardening",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-611"],
            "an XML parser factory is created and never configured against external entities",
        ))
    }
}

impl Default for XmlExternalEntities {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for XmlExternalEntities {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let configured = cx.nodes_of(CALL_EXPR).any(|n| {
            Call::of(n).and_then(Call::name).is_some_and(|name| {
                matches!(
                    name,
                    "setFeature"
                        | "setAttribute"
                        | "setProperty"
                        | "setExpandEntityReferences"
                        | "setXIncludeAware"
                )
            })
        });
        if configured {
            return;
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("newInstance") {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            let factory = [
                "DocumentBuilderFactory",
                "SAXParserFactory",
                "XMLInputFactory",
                "TransformerFactory",
                "SchemaFactory",
            ]
            .into_iter()
            .find(|f| names(receiver, f));
            let Some(factory) = factory else { continue };
            cx.report(
                node,
                format!("the `{factory}` resolves external entities, and nothing turns that off"),
            )
            .note("disable DTDs or external entities with `setFeature`")
            .emit();
        }
    }
}
