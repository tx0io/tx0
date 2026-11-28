use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ASSIGN_EXPR, IDENT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::operation;

/// With DTD processing on, an XML document can define entities that expand to the content of
/// local files or remote URLs, or to billions of characters. `DtdProcessing.Prohibit`, the
/// default of `XmlReader.Create`, rejects such documents. The settings checked are
/// `DtdProcessing = DtdProcessing.Parse` and `ProhibitDtd = false`.
pub(crate) struct DtdProcessingEnabled(RuleInfo);

impl DtdProcessingEnabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "dtd-processing-enabled",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-611"],
            "an XML reader is set to process DTDs, which can read files and exhaust memory",
        ))
    }
}

impl Default for DtdProcessingEnabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DtdProcessingEnabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            let Some(target) = op.left.tokens().filter(|t| t.kind() == IDENT).last() else { continue };
            let value = op.right.text();
            let enabled = target.text() == b"DtdProcessing" && value.ends_with(b"DtdProcessing.Parse")
                || target.text() == b"ProhibitDtd" && value == b"false";
            if enabled {
                cx.report(assign, "DTD processing is enabled for this XML reader").emit();
            }
        }
    }
}
