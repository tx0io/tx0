use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_TYPE, METHOD_CALL, RETURN_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{calls_named, enclosing_code, news_of, receiver_is};
use crate::scope::Scopes;
use crate::syntax::Call;

/// An XML parser factory made with its defaults, as `DocumentBuilderFactory.newInstance()`,
/// resolves external entities and DTDs: a document can then make the parser read local files
/// or fetch URLs, and send their contents back in the parsed result.
///
/// A factory is reported when the code that makes it never calls `setFeature`,
/// `setAttribute`, `setProperty`, `setXIncludeAware` or `setExpandEntityReferences`, and
/// does not return it to a caller that may configure it. Covered are the factories of DOM,
/// SAX, `StAX`, XSLT and schemas in the JDK, and the builders of dom4j and JDOM.
pub(crate) struct XmlExternalEntities(RuleInfo);

impl XmlExternalEntities {
    pub(crate) fn new() -> Self {
        Self(info(
            "xml-external-entities",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-611"],
            "an XML parser is created without turning off external entities",
        ))
    }
}

impl Default for XmlExternalEntities {
    fn default() -> Self {
        Self::new()
    }
}

/// Factory classes and the static methods that make them.
const FACTORIES: [(&str, &[&str]); 7] = [
    (
        "DocumentBuilderFactory",
        &["newInstance", "newDefaultInstance", "newNSInstance", "newDefaultNSInstance"],
    ),
    ("SAXParserFactory", &["newInstance", "newDefaultInstance", "newNSInstance", "newDefaultNSInstance"]),
    ("XMLInputFactory", &["newInstance", "newFactory", "newDefaultFactory"]),
    ("TransformerFactory", &["newInstance", "newDefaultInstance"]),
    ("SAXTransformerFactory", &["newInstance", "newDefaultInstance"]),
    ("SchemaFactory", &["newInstance", "newDefaultInstance"]),
    ("XMLReaderFactory", &["createXMLReader"]),
];

const BUILDERS: [&str; 2] = ["SAXReader", "SAXBuilder"];

const SETTERS: [&str; 7] = [
    "setFeature",
    "setAttribute",
    "setProperty",
    "setXIncludeAware",
    "setExpandEntityReferences",
    "setEntityResolver",
    "setValidation",
];

impl Rule for XmlExternalEntities {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(
            cx,
            &[
                "newInstance",
                "newDefaultInstance",
                "newNSInstance",
                "newDefaultNSInstance",
                "newFactory",
                "newDefaultFactory",
                "createXMLReader",
            ],
        ) {
            let Some((class, _)) = FACTORIES.iter().find(|(class, methods)| {
                methods.iter().any(|m| call.named(m)) && receiver_is(&scopes, &call, class)
            }) else {
                continue;
            };
            found.push((node, *class));
        }
        for expr in news_of(cx, &["SAXReader", "SAXBuilder"]) {
            let class = expr.child(CLASS_TYPE).and_then(tx0_syntax::SyntaxNode::last_token);
            if let Some(class) = class.and_then(|c| BUILDERS.iter().find(|b| c.text() == b.as_bytes())) {
                found.push((expr, *class));
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        for (node, class) in found {
            if configured(node) {
                continue;
            }
            cx.report(node, format!("this `{class}` resolves external entities, as nothing turns them off"))
                .note("setting the feature `http://apache.org/xml/features/disallow-doctype-decl`, or `XMLConstants.FEATURE_SECURE_PROCESSING` with the external access properties, closes it")
                .emit();
        }
    }
}

/// Whether the code that makes a factory configures some factory, or hands it to a caller.
fn configured(node: SyntaxNode<'_>) -> bool {
    if node.ancestors().take_while(|a| a.kind() != tx0_java::kind::BLOCK).any(|a| a.kind() == RETURN_STMT) {
        return true;
    }
    let Some(code) = enclosing_code(node) else { return true };
    code.descendants()
        .filter(|d| d.kind() == METHOD_CALL)
        .filter_map(Call::of)
        .any(|c| SETTERS.iter().any(|s| c.named(s)))
}
