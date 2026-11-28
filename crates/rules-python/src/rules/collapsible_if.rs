use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, IF_STMT, NAMED_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::If;

/// `if a:` whose whole body is `if b:`, neither with `elif` or `else`: the two conditions
/// can be one, `if a and b:`, which saves a level of nesting.
///
/// Conditions that assign with `:=` are left alone, since joining them can change what is
/// evaluated when.
pub(crate) struct CollapsibleIf(RuleInfo);

impl CollapsibleIf {
    pub(crate) fn new() -> Self {
        Self(info(
            "collapsible-if",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `if` holds only another `if`, and the two conditions can be joined",
        ))
    }
}

impl Default for CollapsibleIf {
    fn default() -> Self {
        Self::new()
    }
}

fn simple_if(stmt: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, SyntaxNode<'_>)> {
    let parts = If::of(stmt)?;
    if parts.branches.len() != 1 || parts.otherwise.is_some() {
        return None;
    }
    let (condition, body) = parts.branches[0];
    if condition.kind() == NAMED_EXPR || condition.descendants().any(|n| n.kind() == NAMED_EXPR) {
        return None;
    }
    Some((condition, body))
}

impl Rule for CollapsibleIf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            let Some((_, body)) = simple_if(stmt) else { continue };
            let statements: Vec<SyntaxNode<'_>> = body.children().collect();
            let [inner] = statements.as_slice() else { continue };
            if inner.kind() != IF_STMT || simple_if(*inner).is_none() || body.kind() != BLOCK {
                continue;
            }
            let Some(keyword) = inner.first_token() else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(*inner),
                "this `if` is the only statement of the `if` around it; the conditions can be joined with `and`",
            )
            .emit();
        }
    }
}
