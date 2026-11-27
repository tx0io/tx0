use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, calls_named, enclosing};
use crate::types::names_class;

/// `DocumentBuilderFactory.newInstance()` and the other JAXP factories create parsers that,
/// by default, resolve external entities and fetch external documents: an XML document from
/// outside can then read local files, reach internal hosts or exhaust memory (CWE-611).
/// Disabling `DOCTYPE` declarations, or external entities and schemas, with `setFeature`,
/// `setAttribute` or `setProperty` on the factory hardens it.
///
/// Reported is a factory created in a method that never calls any of `setFeature`,
/// `setAttribute`, `setProperty`, `setExpandEntityReferences` or `setXIncludeAware`.
pub(crate) struct UnhardenedXmlParser(RuleInfo);

impl UnhardenedXmlParser {
    pub(crate) fn new() -> Self {
        Self(info(
            "unhardened-xml-parser",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-611"],
            "an XML parser factory is created without any setting that limits external entities",
        ))
    }
}

impl Default for UnhardenedXmlParser {
    fn default() -> Self {
        Self::new()
    }
}

const FACTORIES: [(&str, &str); 6] = [
    ("javax.xml.parsers.DocumentBuilderFactory", "newInstance"),
    ("javax.xml.parsers.SAXParserFactory", "newInstance"),
    ("javax.xml.stream.XMLInputFactory", "newInstance"),
    ("javax.xml.stream.XMLInputFactory", "newFactory"),
    ("javax.xml.transform.TransformerFactory", "newInstance"),
    ("javax.xml.validation.SchemaFactory", "newInstance"),
];

const HARDENING: [&str; 5] =
    ["setFeature", "setAttribute", "setProperty", "setExpandEntityReferences", "setXIncludeAware"];

impl Rule for UnhardenedXmlParser {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (expr, call) in calls_named(cx, &["newInstance", "newFactory"]) {
            let Some(receiver) = call.receiver else { continue };
            let Some((class, _)) =
                FACTORIES.iter().find(|(c, m)| call.named(m) && names_class(&scopes, receiver, c))
            else {
                continue;
            };
            let Some(body) = enclosing(expr).last() else { continue };
            let hardened =
                body.descendants().filter_map(Call::of).any(|c| HARDENING.iter().any(|m| c.named(m)));
            if hardened {
                continue;
            }
            let simple = class.rsplit('.').next().unwrap_or(class);
            cx.report(expr, format!("this `{simple}` resolves external entities by default"))
                .note("disable DOCTYPE declarations or external entities with `setFeature` before parsing")
                .emit();
        }
    }
}
