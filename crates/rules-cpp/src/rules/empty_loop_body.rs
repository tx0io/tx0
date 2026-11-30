use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{COMPOUND_STMT, EMPTY_STMT, FOR_STMT, R_PAREN, WHILE_STMT};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;

/// `while (n--); { total += n; }` or `for (i = 0; i < n; i++);` followed by an indented
/// statement: the semicolon on the line of the loop's head is the body, the loop runs
/// without doing anything, and the statement meant as its body runs once afterwards.
///
/// The semicolon must be on the same line as the closing parenthesis, and the next
/// statement either a block or one that starts on a later line indented deeper than the
/// loop. Loops that wait on purpose, `while (busy());`, are followed by a statement at the
/// same indentation and left alone.
pub(crate) struct EmptyLoopBody(RuleInfo);

impl EmptyLoopBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-loop-body",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a semicolon right after the head of a loop is its whole body, and the block after it runs once",
        ))
    }
}

impl Default for EmptyLoopBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyLoopBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let text = cx.text();
        for kind in [WHILE_STMT, FOR_STMT] {
            for stmt in cx.nodes_of(kind) {
                let Some(body) = stmt.children().last().filter(|b| b.kind() == EMPTY_STMT) else { continue };
                let Some(close) = stmt.child_tokens().filter(|t| t.kind() == R_PAREN).last() else {
                    continue;
                };
                let between = text
                    .get(close.text_range().end as usize..body.text_range().start as usize)
                    .unwrap_or_default();
                if between.contains('\n') {
                    continue;
                }
                let Some(next) = stmt.next_sibling() else { continue };
                let deeper = indented_deeper(text, next.text_range().start, stmt.text_range().start)
                    && text
                        .get(body.text_range().end as usize..next.text_range().start as usize)
                        .unwrap_or_default()
                        .contains('\n');
                if !(next.kind() == COMPOUND_STMT || deeper) || !as_written(&scopes, stmt) {
                    continue;
                }
                cx.report(body, "this semicolon is the whole body of the loop")
                    .label(next, "runs once, after the loop")
                    .note("remove the semicolon, or write `{}` on a line of its own if the loop is meant to be empty")
                    .emit();
            }
        }
    }
}

/// The column of an offset, counting a tab as eight columns.
/// Whether the line at `inner` is indented deeper than the line at `outer`. Where one line
/// is indented with tabs and the other with spaces, how deep each looks depends on the
/// width of a tab, so neither counts as deeper.
fn indented_deeper(text: &str, inner: u32, outer: u32) -> bool {
    let indent = |offset: u32| {
        let start = text[..offset as usize].rfind('\n').map_or(0, |i| i + 1);
        let line = &text[start..offset as usize];
        &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
    };
    let (inner, outer) = (indent(inner), indent(outer));
    inner.len() > outer.len() && inner.starts_with(outer)
}

pub(crate) fn column(text: &str, offset: u32) -> usize {
    let start = text[..offset as usize].rfind('\n').map_or(0, |i| i + 1);
    text[start..offset as usize].chars().fold(0, |c, ch| if ch == '\t' { (c / 8 + 1) * 8 } else { c + 1 })
}
