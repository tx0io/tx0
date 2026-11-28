use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{EMPTY_STMT, FOR_STMT, FOREACH_STMT, IF_STMT, WHILE_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::may_vary;

/// `if (ready);` and `while (queue.isEmpty());` end in a semicolon, which is an empty
/// statement and the whole body: the block on the next line runs unconditionally, or once
/// after the loop. The semicolon is almost always a slip.
///
/// Reported are `if`, `else`, `for` and `while` bodies that are a lone `;` on the same line
/// as the statement's head. A `;` on a line of its own, and a `while` or `for` loop whose
/// head calls, assigns or increments, are left alone: such loops are often written with an
/// empty body on purpose, as is a `;` followed by a comment on the same line.
pub(crate) struct StraySemicolonBody(RuleInfo);

impl StraySemicolonBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "stray-semicolon-body",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the body of an `if`, `else` or loop is a lone `;` right after its head",
        ))
    }
}

impl Default for StraySemicolonBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StraySemicolonBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EMPTY_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for empty in cx.nodes_of(EMPTY_STMT) {
            let Some(parent) = empty.parent() else { continue };
            if ![IF_STMT, WHILE_STMT, FOR_STMT, FOREACH_STMT].contains(&parent.kind()) {
                continue;
            }
            let Some(semicolon) = empty.first_token() else { continue };
            let own_line = semicolon.leading_trivia().any(|p| p.text().contains(&b'\n'));
            // A loop whose head does the work, as `while ((c = read()) != '\n');`, may
            // have nothing left for its body.
            let busy_head = [WHILE_STMT, FOR_STMT].contains(&parent.kind()) && may_vary(parent);
            // A comment right after the `;`, as in `else ; // nothing to do`, says it is meant.
            let commented = semicolon.next_token().is_some_and(|t| {
                t.leading_trivia()
                    .take_while(|p| !p.text().contains(&b'\n'))
                    .any(|p| p.class() == tx0_syntax::TriviaClass::Comment)
            });
            if own_line || busy_head || commented {
                continue;
            }
            let keyword =
                String::from_utf8_lossy(parent.first_token().map_or(&b""[..], |t| t.text())).into_owned();
            let keyword = if parent.kind() == IF_STMT && parent.children().nth(2) == Some(empty) {
                "else".to_owned()
            } else {
                keyword
            };
            cx.report(empty, format!("this `;` is the whole body of the `{keyword}`"))
                .note("the code after it runs regardless; remove the semicolon")
                .emit();
        }
    }
}
