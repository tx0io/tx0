use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    DO_STMT, ELSE_KW, FOR_IN_STMT, FOR_OF_STMT, FOR_STMT, IF_STMT, SOURCE_FILE, SWITCH_STMT, TRY_STMT,
    WHILE_STMT,
};

use super::{info, shape};

/// Code nested many levels deep has to be read with every enclosing condition and loop in
/// mind. Returning early, or moving the inner part into a function of its own, flattens it.
///
/// The depth counts the `if`, `for`, `while`, `do`, `switch` and `try` statements around a
/// statement, in the same function: a nested function starts again at zero, and the
/// top-level code of a file is measured like a function. An `else if` continues its chain
/// rather than nesting. The statement that first goes past the limit is reported, and the
/// ones inside it are not, so one deep spot gives one finding. The limit is the parameter
/// `max` (4 by default).
pub(crate) struct NestingDepth(RuleInfo);

impl NestingDepth {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "nesting-depth",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "control statements are nested deeper than the configured maximum",
        );
        info.params =
            vec![shape::integer_param("max", 4, "the most control statements that may enclose one another")];
        Self(info)
    }
}

impl Default for NestingDepth {
    fn default() -> Self {
        Self::new()
    }
}

const CONTROL: [tx0_syntax::SyntaxKind; 8] =
    [IF_STMT, FOR_STMT, FOR_IN_STMT, FOR_OF_STMT, WHILE_STMT, DO_STMT, SWITCH_STMT, TRY_STMT];

impl Rule for NestingDepth {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = shape::limit(cx, "max");
        let mut roots: Vec<SyntaxNode<'_>> = shape::functions(cx).filter_map(shape::body).collect();
        roots.extend(cx.nodes_of(SOURCE_FILE));
        let mut found = Vec::new();
        for root in roots {
            deep(root, 0, max, &mut found);
        }
        for statement in found {
            let Some(keyword) = statement.first_token() else { continue };
            let message = format!(
                "this `{}` is nested inside {max} other control statements",
                String::from_utf8_lossy(keyword.text())
            );
            cx.report_span(shape::span_of(keyword), crate::symbol(statement), message).emit();
        }
    }
}

/// Collects the control statements below `node` that are inside more than `max` others,
/// `depth` being the number around `node`.
fn deep<'a>(node: SyntaxNode<'a>, depth: usize, max: usize, found: &mut Vec<SyntaxNode<'a>>) {
    let mut stack = vec![(node, depth)];
    while let Some((node, depth)) = stack.pop() {
        for child in node.children() {
            if shape::is_function(child) {
                continue;
            }
            let control = CONTROL.contains(&child.kind()) && !is_else_if(child);
            if control && depth == max {
                found.push(child);
                continue;
            }
            stack.push((child, depth + usize::from(control)));
        }
    }
}

/// Whether an `if` statement is the `else` branch of another.
fn is_else_if(statement: SyntaxNode<'_>) -> bool {
    statement.kind() == IF_STMT
        && statement.parent().is_some_and(|p| {
            p.kind() == IF_STMT
                && p.child_token(ELSE_KW).is_some_and(|e| e.text_range().start < statement.text_range().start)
        })
}
