use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{calls_named, string_value};

/// The XML digital signature API of the JDK checks signatures in a secure mode that
/// refuses weak algorithms and limits transforms and references. Setting the property
/// `org.jcp.xml.dsig.secureValidation` to `false` turns that off, which lets crafted
/// signatures pass or exhaust the validator (CWE-347), as the `javax.xml.crypto`
/// documentation says.
///
/// Reported is `setProperty` with that property and `false`.
pub(crate) struct InsecureXmlSignature(RuleInfo);

impl InsecureXmlSignature {
    pub(crate) fn new() -> Self {
        Self(info(
            "insecure-xml-signature",
            Tier::Default,
            Level::Error,
            &["security", "cwe-347"],
            "the secure validation of XML signatures is switched off",
        ))
    }
}

impl Default for InsecureXmlSignature {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InsecureXmlSignature {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["setProperty"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["setProperty"]) {
            let args: Vec<_> = call.arguments().collect();
            if args.len() == 2
                && string_value(args[0]).is_some_and(|p| p == "org.jcp.xml.dsig.secureValidation")
                && (args[1].text() == b"false" || args[1].text().ends_with(b"Boolean.FALSE"))
            {
                found.push((node, "XML signatures are now validated without the secure mode"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
