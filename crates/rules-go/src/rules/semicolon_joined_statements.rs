use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, CASE_CLAUSE, COMM_CLAUSE, SEMICOLON};
use tx0_rule::{Context, Rule};
use tx0_syntax::Element;

use super::info;

/// `x := 1; y := 2`: two statements on one line are easy to miss when reading, a debugger
/// stops on the line rather than on each, and a diff of either changes both. `gofmt`
/// keeps them as written, so the rule finds them.
///
/// Reported is a statement that follows a written `;` on the same line, inside a block or
/// a case. The clauses of `if`, `for` and `switch` headers are not statements of a block
/// and are left alone.
pub(crate) struct SemicolonJoinedStatements(RuleInfo);

impl SemicolonJoinedStatements {
    pub(crate) fn new() -> Self {
        Self(info(
            "semicolon-joined-statements",
            Tier::All,
            Level::Warning,
            &["style"],
            "two statements are written on one line, separated by a semicolon",
        ))
    }
}

impl Default for SemicolonJoinedStatements {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SemicolonJoinedStatements {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text().as_bytes();
        let mut lists: Vec<_> = cx.nodes_of(BLOCK).collect();
        lists.extend(cx.nodes_of(CASE_CLAUSE));
        lists.extend(cx.nodes_of(COMM_CLAUSE));
        lists.sort_by_key(|n| n.text_range().start);
        for list in lists {
            let mut after_semicolon: Option<u32> = None;
            for element in list.elements() {
                match element {
                    Element::Token(t) if t.kind() == SEMICOLON && !t.text().is_empty() => {
                        after_semicolon = Some(t.text_range().end);
                    }
                    Element::Node(stmt) => {
                        if let Some(end) = after_semicolon.take() {
                            let start = stmt.text_range().start;
                            let same_line =
                                !text.get(end as usize..start as usize).unwrap_or_default().contains(&b'\n');
                            if same_line {
                                cx.report(stmt, "this statement shares its line with the one before").emit();
                            }
                        }
                    }
                    Element::Token(_) => after_semicolon = None,
                }
            }
        }
    }
}
