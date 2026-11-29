use tx0_c::kind::{
    DO_KW, DO_STMT, ELSE_KW, FOR_KW, FOR_STMT, FUNCTION_DEF, IF_KW, IF_STMT, SWITCH_KW, SWITCH_STMT,
    WHILE_KW, WHILE_STMT,
};
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info_with;

/// Each `if`, `for`, `while`, `do` and `switch` inside another adds a level that a reader
/// has to keep in mind. An `else if` continues its chain and does not add a level. The
/// first statement deeper than the parameter `max`, 5 by default, is reported, once per
/// function.
pub(crate) struct NestingDepth(RuleInfo);

impl NestingDepth {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "nesting-depth",
            Tier::Strict,
            &["maintainability"],
            "control statements are nested deeper than the configured maximum",
            &[("max", 5, "the deepest nesting of control statements allowed in a function")],
        ))
    }
}

impl Default for NestingDepth {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestingDepth {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(body) = def.children().last() else { continue };
            // Each control statement starts with its own keyword, so nesting deeper than
            // `max` takes more than `max` of them.
            let tokens = body.tree().tokens();
            let keywords =
                body.token_ids().filter(|&i| CONTROL_KEYWORDS.contains(&tokens[i as usize].kind)).count();
            if i64::try_from(keywords).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let Some(deep) = deepest(body, max) else { continue };
            let Some(keyword) = deep.first_token() else { continue };
            let range = keyword.text_range();
            let symbol = crate::symbol(deep);
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                symbol,
                format!("control statements are nested more than {max} deep here"),
            )
            .note("move the inner part into a function, or return early to flatten it")
            .emit();
        }
    }
}

const CONTROL_KEYWORDS: [tx0_syntax::SyntaxKind; 5] = [IF_KW, FOR_KW, WHILE_KW, DO_KW, SWITCH_KW];

fn control(kind: tx0_syntax::SyntaxKind) -> bool {
    [IF_STMT, FOR_STMT, WHILE_STMT, DO_STMT, SWITCH_STMT].contains(&kind)
}

/// The first control statement in text order nested deeper than `max`, walking the body
/// once with the depth of each node.
fn deepest(body: SyntaxNode<'_>, max: i64) -> Option<SyntaxNode<'_>> {
    let mut stack: Vec<(SyntaxNode<'_>, i64)> = vec![(body, 0)];
    while let Some((node, depth)) = stack.pop() {
        if node.kind() == FUNCTION_DEF {
            continue;
        }
        let here = if control(node.kind()) {
            let else_if = node.kind() == IF_STMT
                && node.parent().is_some_and(|p| {
                    p.kind() == IF_STMT
                        && p.child_token(ELSE_KW).is_some()
                        && p.children().last() == Some(node)
                });
            if else_if { depth } else { depth + 1 }
        } else {
            depth
        };
        if here > max && control(node.kind()) {
            return Some(node);
        }
        let at = stack.len();
        stack.extend(node.children().map(|c| (c, here)));
        stack[at..].reverse();
    }
    None
}
