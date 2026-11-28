use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, OBJECT_CREATION};
use tx0_rule::{Context, Rule};

use crate::syntax::{operation, unparen};
use crate::types::{type_child, type_text};

use super::info;

/// With a resolver, external entities and DTDs in an XML document are fetched: a document can
/// read local files into its content or make the server request internal URLs. Setting
/// `XmlResolver` to `null` turns this off. The rule reports assignments of a new
/// `XmlUrlResolver` or `XmlSecureResolver` to an `XmlResolver` property.
pub(crate) struct XmlResolverEnabled(RuleInfo);

impl XmlResolverEnabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "xml-resolver-enabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-611"],
            "an XML reader or document is given an `XmlUrlResolver`, which lets the input load external files and URLs",
        ))
    }
}

impl Default for XmlResolverEnabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for XmlResolverEnabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["XmlResolver"]) {
            return;
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            if op.operator != "=" || !op.left.text().ends_with(b"XmlResolver") {
                continue;
            }
            let value = unparen(op.right);
            if value.kind() != OBJECT_CREATION {
                continue;
            }
            let ty = type_child(value).map(type_text).unwrap_or_default();
            if ty.ends_with("XmlUrlResolver") || ty.ends_with("XmlSecureResolver") {
                cx.report(assign, format!("an `{ty}` lets the document load external resources"))
                    .note("set `XmlResolver` to `null`")
                    .emit();
            }
        }
    }
}
