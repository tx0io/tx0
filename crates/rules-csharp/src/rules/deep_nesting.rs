use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_csharp::kind::{
    DO_STMT, FOR_STMT, FOREACH_STMT, IF_STMT, LOCK_STMT, SWITCH_STMT, TRY_STMT, USING_STMT, WHILE_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxKind, SyntaxNode};

use super::info;
use crate::syntax::{BODIES, report_token};

/// Each nested `if`, loop, `switch`, `try`, `lock` or `using` adds a condition the reader has
/// to keep in mind; deep nesting is where cases get forgotten. Early returns and helper
/// methods flatten it. The depth counts control statements within one member; `else if`
/// does not add a level. The maximum is the parameter `max_depth`, 4 by default.
pub(crate) struct DeepNesting(RuleInfo);

impl DeepNesting {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "deep-nesting",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "statements are nested deeper than the configured maximum",
        );
        info.params = vec![Param::new(
            "max_depth",
            ParamValue::Integer(4),
            "the deepest nesting of control statements allowed",
        )];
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
        const NESTING: [SyntaxKind; 9] = [
            IF_STMT,
            WHILE_STMT,
            DO_STMT,
            FOR_STMT,
            FOREACH_STMT,
            SWITCH_STMT,
            TRY_STMT,
            LOCK_STMT,
            USING_STMT,
        ];
        let max = usize::try_from(cx.integer("max_depth")).unwrap_or(usize::MAX);
        // For every node, the statements of NESTING above it within its body, counted in one
        // pass: a walk up from each statement would take time in the square of an `else if`
        // chain.
        let mut above: Option<Vec<usize>> = None;
        for kind in NESTING {
            for stmt in cx.nodes_of(kind) {
                let tree = cx.tree();
                let above = above.get_or_insert_with(|| {
                    tx0_syntax::shape::inherited(tree, 0, |node, &count| match node.parent() {
                        Some(parent) if BODIES.contains(&parent.kind()) => 0,
                        Some(parent) => count + usize::from(NESTING.contains(&parent.kind())),
                        None => 0,
                    })
                });
                let else_if = stmt.kind() == IF_STMT
                    && stmt.parent().is_some_and(|p| p.kind() == IF_STMT && is_else_if(p, stmt));
                let depth = 1 + above[stmt.id().0 as usize] - usize::from(else_if);
                if depth == max + 1 {
                    let keyword = stmt
                        .first_token()
                        .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                        .unwrap_or_default();
                    let Some(token) = stmt.first_token() else { continue };
                    report_token(
                        cx,
                        token,
                        stmt,
                        format!("this `{keyword}` is nested {depth} levels deep, more than {max}"),
                    )
                    .emit();
                }
            }
        }
    }
}

/// Whether `inner` is the `else if` of `outer`.
fn is_else_if(outer: SyntaxNode<'_>, inner: SyntaxNode<'_>) -> bool {
    inner.parent().is_some_and(|p| p.id() == outer.id())
}
