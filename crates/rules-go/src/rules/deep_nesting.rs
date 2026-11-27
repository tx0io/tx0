use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::{FOR_STMT, FUNC_DECL, FUNC_LIT, IF_STMT, SELECT_STMT, SWITCH_STMT, TYPE_SWITCH_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// Each `if`, `for`, `switch` or `select` inside another adds a condition that the reader
/// must keep in mind to understand the code within. Past a few levels the innermost code
/// is hard to follow and hard to test; returning early, or moving the inner part into a
/// function, flattens it.
///
/// The depth of a statement is the number of `if`, `for`, `switch`, type switch and
/// `select` statements it is inside of, counting itself, within one function; an `else if`
/// counts as part of its chain rather than as a level, and a function literal starts
/// again from zero. A statement is reported when its depth first goes beyond the
/// parameter `max_depth`, 5 by default, and statements nested in it are not reported
/// again.
pub(crate) struct DeepNesting(RuleInfo);

impl DeepNesting {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "deep-nesting",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "control statements are nested deeper than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_depth".to_owned(),
            default: ParamValue::Integer(5),
            description: "the deepest nesting of control statements allowed".to_owned(),
        }];
        Self(info)
    }
}

impl Default for DeepNesting {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeepNesting {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_depth")).unwrap_or(usize::MAX);
        let mut found = Vec::new();
        for kind in [IF_STMT, FOR_STMT, SWITCH_STMT, TYPE_SWITCH_STMT, SELECT_STMT] {
            for stmt in cx.nodes_of(kind) {
                if is_else_if(stmt) {
                    continue;
                }
                let depth = depth(stmt);
                // Only the outermost statement beyond the limit: its parent level is at the limit.
                if depth == max + 1 {
                    found.push(stmt);
                }
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for stmt in found {
            let keyword = stmt
                .first_token()
                .map_or_else(String::new, |t| String::from_utf8_lossy(t.text()).into_owned());
            let Some(token) = stmt.first_token() else { continue };
            let range = token.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(stmt),
                format!("this `{keyword}` is nested {} levels deep, more than {max}", max + 1),
            )
            .note("return early, or move the inner part into a function")
            .emit();
        }
    }
}

fn is_control(node: SyntaxNode<'_>) -> bool {
    [IF_STMT, FOR_STMT, SWITCH_STMT, TYPE_SWITCH_STMT, SELECT_STMT].contains(&node.kind())
}

/// Whether an `if` is the `else` branch of another `if`.
fn is_else_if(stmt: SyntaxNode<'_>) -> bool {
    stmt.kind() == IF_STMT && stmt.parent().is_some_and(|p| p.kind() == IF_STMT)
}

/// The number of control statements a statement is in, counting itself, up to the
/// nearest function.
fn depth(stmt: SyntaxNode<'_>) -> usize {
    let mut depth = 1;
    for ancestor in stmt.ancestors() {
        if ancestor.kind() == FUNC_DECL || ancestor.kind() == FUNC_LIT {
            break;
        }
        if is_control(ancestor) && !is_else_if(ancestor) {
            depth += 1;
        }
    }
    depth
}
