use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, NAME};
use tx0_rule::{Context, Rule};

use crate::syntax::{attributes, name_text};

use super::info;

/// A theory runs once per row of data from `[InlineData]`, `[MemberData]`, `[ClassData]` or
/// another data attribute. Without any, xUnit reports the theory as failed or skips it,
/// depending on the version; either way nothing is tested. A test without parameters is a
/// `[Fact]`.
pub(crate) struct TheoryWithoutData(RuleInfo);

impl TheoryWithoutData {
    pub(crate) fn new() -> Self {
        Self(info(
            "theory-without-data",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an xUnit `[Theory]` has no data attribute, so it has no cases to run",
        ))
    }
}

impl Default for TheoryWithoutData {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TheoryWithoutData {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Theory"]) {
            return;
        }
        for method in cx.nodes_of(METHOD_DECL) {
            let attrs = attributes(method);
            if attrs.iter().any(|a| a == "Theory")
                && !attrs
                    .iter()
                    .any(|a| a.ends_with("Data") || a.ends_with("Source") || a.starts_with("Auto"))
            {
                let name = name_text(method);
                cx.report(method.child(NAME).unwrap_or(method), format!("the theory `{name}` has no data"))
                    .emit();
            }
        }
    }
}
