use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, CLASS_BODY, ENUM_BODY, IF_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::metrics::{NESTING, methods};
use super::support::{info_with, limit};

/// Control statements nested deep inside each other are hard to follow: to understand the
/// innermost one, a reader has to keep every condition around it in mind. Returning early,
/// or moving the inner part into a method of its own, flattens the code.
///
/// The depth counts `if`, `for`, `while`, `do`, `switch`, `try` and `synchronized` around a
/// statement within one method; an `if` after `else` belongs to its chain and does not
/// count again. The statement that goes past the parameter `max-depth`, 4 by default, is
/// reported, and the statements inside it are not reported again.
pub(crate) struct DeepNesting(RuleInfo);

impl DeepNesting {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "deep-nesting",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "control statements are nested deeper than the limit",
            &[("max-depth", ParamValue::Integer(4), "the deepest nesting of control statements allowed")],
        ))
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
        let max = limit(cx, "max-depth");
        let mut found = Vec::new();
        for method in methods(cx) {
            if let Some(body) = method.child(BLOCK) {
                visit(body, 0, max, &mut found);
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (stmt, depth) in found {
            let keyword = stmt
                .first_token()
                .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                .unwrap_or_default();
            cx.report(stmt, format!("this `{keyword}` is nested {depth} levels deep, more than {max}"))
                .emit();
        }
    }
}

/// Collects the statements that go past `max`, keeping its own stack for deep trees.
fn visit<'a>(body: SyntaxNode<'a>, depth: usize, max: usize, found: &mut Vec<(SyntaxNode<'a>, usize)>) {
    let mut stack = vec![(body, depth)];
    while let Some((node, depth)) = stack.pop() {
        for child in node.children() {
            let kind = child.kind();
            if kind == CLASS_BODY || kind == ENUM_BODY {
                continue;
            }
            let chained = kind == IF_STMT && node.kind() == IF_STMT && node.children().nth(2) == Some(child);
            let inner = if NESTING.contains(&kind) && !chained { depth + 1 } else { depth };
            if inner > max && inner > depth {
                found.push((child, inner));
                continue;
            }
            stack.push((child, inner));
        }
    }
}
