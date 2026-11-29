use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{COMPOUND_STMT, ELSE_KW, FOR_STMT, IF_STMT, WHILE_STMT};
use tx0_rule::{Context, Rule};

use super::empty_loop_body::column;
use super::{as_written, info};
use crate::scope::Scopes;

/// ```text
/// if (err)
///     log_error(err);
///     return err;
/// ```
///
/// The `return` is indented like the body of the `if`, but only the first statement is
/// the body, so it runs every time. Braces around both, or the indentation of the code
/// after the `if`, settle what is meant.
///
/// The body must start on a line after the head and be indented deeper than it, and the
/// next statement must start on a line after the body, in the same column.
pub(crate) struct MisleadingIndentation(RuleInfo);

impl MisleadingIndentation {
    pub(crate) fn new() -> Self {
        Self(info(
            "misleading-indentation",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a statement is indented as if it belonged to the body of an `if` or loop without braces, but runs after it",
        ))
    }
}

impl Default for MisleadingIndentation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MisleadingIndentation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let text = cx.text();
        for kind in [IF_STMT, WHILE_STMT, FOR_STMT] {
            for stmt in cx.nodes_of(kind) {
                if stmt.child_token(ELSE_KW).is_some() {
                    continue;
                }
                let Some(body) = stmt.children().last() else { continue };
                if body.kind() == COMPOUND_STMT || (kind == IF_STMT && stmt.children().count() != 2) {
                    continue;
                }
                let Some(next) = stmt.next_sibling() else { continue };
                let head = stmt.text_range().start;
                let (b, n) = (body.text_range(), next.text_range());
                let lines = |a: u32, z: u32| {
                    text.get(a as usize..z as usize).unwrap_or_default().matches('\n').count()
                };
                if lines(head, b.start) == 0 || lines(b.end, n.start) == 0 {
                    continue;
                }
                let indent = column(text, b.start);
                if indent <= column(text, head) || column(text, n.start) != indent {
                    continue;
                }
                if crate::syntax::is_directive(next.kind())
                    || !as_written(&scopes, stmt)
                    || !as_written(&scopes, next)
                {
                    continue;
                }
                cx.report(
                    next,
                    "this statement is indented as if it were in the body above, but runs after it",
                )
                .label(body, "the whole body")
                .emit();
            }
        }
    }
}
