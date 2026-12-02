use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, PAREN_EXPR};

use super::{calls, info};
use crate::syntax::{operation, unparen};

/// `"Hello " + name + ", you have " + count + " messages"` alternates quotes and plus signs,
/// so spaces at the seams are easily lost. A template literal, `` `Hello ${name}, you have
/// ${count} messages` ``, shows the resulting text in one piece.
///
/// A chain of `+` is reported once, where it starts, when it joins at least one string
/// literal with at least one value that is not a literal.
///
/// Not reported in a JavaScript file whose `package.json` names an older Node in
/// `engines.node`: template literals are counted from Node 6.
pub(crate) struct ConcatInsteadOfTemplate(RuleInfo);

impl ConcatInsteadOfTemplate {
    pub(crate) fn new() -> Self {
        Self(info(
            "concat-instead-of-template",
            Tier::All,
            Level::Warning,
            &["style"],
            "strings are joined with values by `+` where a template literal would read better",
        ))
    }
}

impl Default for ConcatInsteadOfTemplate {
    fn default() -> Self {
        Self::new()
    }
}

fn is_plus(node: SyntaxNode<'_>) -> bool {
    node.kind() == BINARY_EXPR && operation(node).is_some_and(|op| op.operator == "+")
}

impl Rule for ConcatInsteadOfTemplate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PACKAGE)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::syntax_before(cx, (6, 0)) {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !is_plus(expr) || expr.ancestors().find(|a| a.kind() != PAREN_EXPR).is_some_and(is_plus) {
                continue;
            }
            let (mut strings, mut values) = (0, 0);
            let mut stack = vec![expr];
            while let Some(node) = stack.pop() {
                let node = unparen(node);
                if is_plus(node) {
                    stack.extend(node.children());
                } else if calls::string(node).is_some() {
                    strings += 1;
                } else if crate::syntax::constant(node).is_none() {
                    values += 1;
                }
            }
            if strings > 0 && values > 0 {
                cx.report(
                    expr,
                    "this joins strings and values with `+`; a template literal shows the text whole",
                )
                .emit();
            }
        }
    }
}
