use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ATTRIBUTE, ATTRIBUTE_LIST, METHOD_DECL, MODIFIERS, NAMED_TYPE};
use tx0_rule::{Context, Rule};

use crate::syntax::same_tokens;

use super::info;

/// Two identical `[InlineData]`, `[TestCase]` or `[DataRow]` rows on one test run the same
/// case twice; usually one of them was copied and not edited. xUnit also refuses to list
/// duplicate rows as separate tests.
pub(crate) struct DuplicateTestData(RuleInfo);

impl DuplicateTestData {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-test-data",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a test has the same data row twice, so one case runs twice and was probably meant to be another",
        ))
    }
}

impl Default for DuplicateTestData {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateTestData {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["InlineData", "TestCase", "DataRow"]) {
            return;
        }
        for method in cx.nodes_of(METHOD_DECL) {
            let rows: Vec<_> = method
                .child(MODIFIERS)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|l| l.kind() == ATTRIBUTE_LIST)
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|a| a.kind() == ATTRIBUTE)
                .filter(|a| {
                    a.child(NAMED_TYPE)
                        .is_some_and(|n| matches!(n.text(), b"InlineData" | b"TestCase" | b"DataRow"))
                })
                .collect();
            for (i, row) in rows.iter().enumerate() {
                if rows[..i].iter().any(|earlier| same_tokens(*earlier, *row)) {
                    cx.report(*row, "this data row repeats an earlier one").emit();
                }
            }
        }
    }
}
