use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{calls, info};
use crate::syntax::{Constant, constant};

/// An XML parser that expands external entities lets a document pull in local files, such
/// as `/etc/passwd`, or make the server fetch URLs on its behalf.
///
/// Reported are calls of `parseXml`, `parseXmlString` and `parseXmlAsync`, as `libxmljs`
/// offers them, with the option `noent: true`, which turns entity expansion on.
pub(crate) struct XmlExternalEntities(RuleInfo);

impl XmlExternalEntities {
    pub(crate) fn new() -> Self {
        Self(info(
            "xml-external-entities",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-611"],
            "an XML parser is configured to expand external entities",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&[
            "parseXml",
            "parseXmlString",
            "parseXmlAsync",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls::named(cx, &["parseXml", "parseXmlString", "parseXmlAsync"]) {
            for arg in calls::args(call) {
                let Some(value) = calls::property(arg, "noent") else { continue };
                if constant(value) == Some(Constant::Bool(true)) {
                    cx.report(value, "`noent: true` expands external entities, which can read local files")
                        .emit();
                }
            }
        }
    }
}
