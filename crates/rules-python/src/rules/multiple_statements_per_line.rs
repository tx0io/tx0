use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, ELLIPSIS, EXPR_STMT, INDENT, MODULE, PASS_STMT, SEMICOLON};
use tx0_rule::{Context, Rule};

use super::info;

/// `x = 1; y = 2` and `if ready: start()` put more than one statement on a line, which hides
/// the second one from readers who scan the left edge, and from coverage tools that count
/// lines. Stubs, where `def f(): ...` is the custom, and bodies that consist only of `...`
/// or `pass` are left alone.
pub(crate) struct MultipleStatementsPerLine(RuleInfo);

impl MultipleStatementsPerLine {
    pub(crate) fn new() -> Self {
        Self(info(
            "multiple-statements-per-line",
            Tier::Strict,
            Level::Note,
            &["style"],
            "several statements share one line, joined by `;` or after the colon of a compound statement",
        ))
    }
}

impl Default for MultipleStatementsPerLine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MultipleStatementsPerLine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        let mut found = Vec::new();
        for list in std::iter::once(cx.tree().root()).chain(cx.nodes_of(BLOCK)) {
            if list.kind() != MODULE && list.kind() != BLOCK {
                continue;
            }
            let inline = list.kind() == BLOCK && list.child_token(INDENT).is_none();
            let semicolon = list.child_tokens().any(|t| t.kind() == SEMICOLON);
            if !inline && !semicolon {
                continue;
            }
            let stmts: Vec<_> = list.children().collect();
            let trivial = stmts.iter().all(|s| {
                s.kind() == PASS_STMT
                    || (s.kind() == EXPR_STMT && s.first_token().is_some_and(|t| t.kind() == ELLIPSIS))
            });
            if inline && !semicolon && trivial {
                continue;
            }
            if inline {
                if let Some(first) = stmts.first() {
                    found.push(*first);
                }
            } else {
                // The statements after a `;` on the same line.
                for pair in stmts.windows(2) {
                    let between = cx
                        .text()
                        .get(pair[0].text_range().end as usize..pair[1].text_range().start as usize)
                        .unwrap_or("");
                    if between.contains(';') && !between.contains('\n') {
                        found.push(pair[1]);
                    }
                }
            }
        }
        found.sort_by_key(|s| s.id());
        found.dedup();
        for stmt in found {
            cx.report(stmt, "this statement shares its line with another").emit();
        }
    }
}
