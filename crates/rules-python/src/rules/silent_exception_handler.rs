use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, ELLIPSIS, EXCEPT_CLAUSE, EXPR_STMT, NAME, PASS_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `except Exception: pass` swallows every error, including the ones nobody expected, such
/// as a misspelled name or a broken invariant, and the program goes on in a state that no
/// one checked. Handling the specific exceptions that may happen, or at least logging what
/// was caught, keeps errors visible. Reported are handlers for `Exception`, `BaseException`
/// and bare `except:` whose body is only `pass` or `...`.
pub(crate) struct SilentExceptionHandler(RuleInfo);

impl SilentExceptionHandler {
    pub(crate) fn new() -> Self {
        Self(info(
            "silent-exception-handler",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an `except` clause for `Exception` or `BaseException` does nothing but `pass`",
        ))
    }
}

impl Default for SilentExceptionHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SilentExceptionHandler {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXCEPT_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(EXCEPT_CLAUSE) {
            let Some(block) = clause.child(BLOCK) else { continue };
            let caught = clause.children().find(|c| c.kind() != BLOCK);
            let broad = match caught {
                None => true,
                Some(c) => c.kind() == NAME && matches!(c.text(), b"Exception" | b"BaseException"),
            };
            let empty = block.children().all(|s| {
                s.kind() == PASS_STMT
                    || (s.kind() == EXPR_STMT && s.first_token().is_some_and(|t| t.kind() == ELLIPSIS))
            });
            if broad && empty {
                let Some(keyword) = clause.first_token() else { continue };
                let range = keyword.text_range();
                cx.report_span(
                    tx0_diagnostics::Span::new(range.start, range.end),
                    crate::symbol(clause),
                    "this handler swallows every error without a trace",
                )
                .emit();
            }
        }
    }
}
