use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{BLOCK, COLON, EXCEPT_CLAUSE, EXCEPT_KW, NAME, RAISE_STMT, STAR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;

/// `except:` catches every exception, including `KeyboardInterrupt` and `SystemExit`,
/// which stop the program on Ctrl-C and on `sys.exit()`, and `GeneratorExit`. A handler
/// that ends with a bare `raise` lets them pass on and is not reported, and neither is one
/// after a clause that handles `SystemExit`, `KeyboardInterrupt` or `BaseException`.
///
/// This rule is in the recommended tier: catching everything is right in some places, and
/// `except BaseException:` then says so.
pub(crate) struct BareExcept(RuleInfo);

impl BareExcept {
    pub(crate) fn new() -> Self {
        Self(info(
            "bare-except",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`except:` without a type also catches `KeyboardInterrupt` and `SystemExit`",
        ))
    }
}

impl Default for BareExcept {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BareExcept {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXCEPT_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(EXCEPT_CLAUSE) {
            let bare = clause.children().all(|n| n.kind() == BLOCK) && clause.child_token(STAR).is_none();
            let Some(block) = clause.child(BLOCK).filter(|_| bare) else { continue };
            let reraises = block
                .children()
                .last()
                .is_some_and(|last| last.kind() == RAISE_STMT && last.first_child().is_none());
            if reraises || handled_before(clause) {
                continue;
            }
            let (Some(keyword), Some(colon)) = (clause.child_token(EXCEPT_KW), clause.child_token(COLON))
            else {
                continue;
            };
            let span = Span::new(keyword.text_range().start, colon.text_range().end);
            cx.report_span(span, crate::symbol(clause), "`except:` also catches `KeyboardInterrupt` and `SystemExit`")
                .note("write `except Exception:` to catch errors only, or `except BaseException:` to catch everything on purpose")
                .emit();
        }
    }
}

/// Whether an earlier clause of the same `try` names `SystemExit`, `KeyboardInterrupt` or
/// `BaseException`, which shows that the exceptions that stop a program were thought of.
fn handled_before(clause: SyntaxNode<'_>) -> bool {
    let Some(stmt) = clause.parent() else { return false };
    stmt.children().take_while(|c| *c != clause).filter(|c| c.kind() == EXCEPT_CLAUSE).any(|c| {
        c.descendants().any(|n| {
            n.kind() == NAME && matches!(n.text(), b"SystemExit" | b"KeyboardInterrupt" | b"BaseException")
        })
    })
}
