use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ANONYMOUS_METHOD, BINARY_EXPR, CONDITIONAL_EXPR, DOT, ELEMENT_ACCESS, IF_STMT, IS_EXPR, LAMBDA_EXPR,
    LOCAL_FUNCTION, MEMBER_ACCESS, NAME_REF, QUESTION, WHILE_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, is_local, is_null, mentions, operation, unparen, writes};

use super::info;

/// In `if (x == null) { x.Close(); }` the branch runs only when `x` is null, so the member
/// access throws `NullReferenceException` every time. Usually the test is inverted, or the
/// branch was meant to use another variable. The rule follows the branch in order and stops
/// at the first assignment to the variable; it reports a member or element access on it
/// before that. Accesses inside lambdas and `nameof` are left alone.
pub(crate) struct NullDereferencedWhenNull(RuleInfo);

impl NullDereferencedWhenNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-dereferenced-when-null",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a variable is dereferenced in the branch where it was just tested to be null",
        ))
    }
}

impl Default for NullDereferencedWhenNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullDereferencedWhenNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["null"]) {
            return;
        }
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(cond) = stmt.first_child().map(unparen) else { continue };
            let mut branches = stmt.children().skip(1);
            let (then, otherwise) = (branches.next(), branches.next());
            let (name, branch) = match null_test(cond) {
                Some((name, true)) => (name, then),
                Some((name, false)) => (name, otherwise),
                None => continue,
            };
            let Some(branch) = branch else { continue };
            if !is_local(name) {
                continue;
            }
            if let Some(access) = first_dereference(branch, name.text()) {
                let shown = String::from_utf8_lossy(name.text()).into_owned();
                cx.report(access, format!("`{shown}` is null here, so this access throws"))
                    .label(cond, "tested here")
                    .emit();
            }
        }
    }
}

/// The name tested by `x == null`, `null == x`, `x is null` (true) or `x != null` (false).
fn null_test(cond: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, bool)> {
    if cond.kind() == IS_EXPR {
        let value = cond.first_child()?;
        let pattern = cond.children().nth(1)?;
        let null = pattern.first_child().is_some_and(is_null) && pattern.text().ends_with(b"null");
        let negated = pattern.text().starts_with(b"not");
        return (value.kind() == NAME_REF && null && !negated).then_some((value, true));
    }
    let op = operation(cond)?;
    let equal = match op.operator {
        "==" => true,
        "!=" => false,
        _ => return None,
    };
    let name = if is_null(op.right) {
        op.left
    } else if is_null(op.left) {
        op.right
    } else {
        return None;
    };
    (name.kind() == NAME_REF).then_some((name, equal))
}

/// Whether a node is on the guarded side of a test that mentions `name` between it and
/// `branch`: the right of `&&` or `||`, a branch of a conditional or of an `if`.
fn guarded(node: SyntaxNode<'_>, branch: SyntaxNode<'_>, name: &[u8]) -> bool {
    let mut child = node;
    for ancestor in node.ancestors().take_while(|a| a.id() != branch.id()) {
        let test = match ancestor.kind() {
            k if k == CONDITIONAL_EXPR || k == IF_STMT || k == WHILE_STMT => ancestor.first_child(),
            k if k == BINARY_EXPR => {
                operation(ancestor).filter(|o| o.operator == "&&" || o.operator == "||").map(|o| o.left)
            }
            _ => None,
        };
        if test.is_some_and(|t| t.id() != child.id() && mentions(t, name)) {
            return true;
        }
        child = ancestor;
    }
    false
}

/// The first member or element access on `name` in `branch`, before any write to it.
fn first_dereference<'a>(branch: SyntaxNode<'a>, name: &[u8]) -> Option<SyntaxNode<'a>> {
    for node in branch.descendants() {
        if node.kind() != NAME_REF || node.text() != name {
            continue;
        }
        if node.ancestors().take_while(|a| a.id() != branch.id()).any(|a| {
            [LAMBDA_EXPR, ANONYMOUS_METHOD, LOCAL_FUNCTION].contains(&a.kind())
                || Call::of(a).is_some_and(|c| c.named("nameof") && c.receiver.is_none())
        }) {
            continue;
        }
        if guarded(node, branch, name) {
            continue;
        }
        let parent = node.parent()?;
        if writes(parent, name) {
            return None;
        }
        let first = parent.first_child().is_some_and(|c| c.id() == node.id());
        let dotted =
            parent.kind() == MEMBER_ACCESS && parent.child_tokens().next().is_some_and(|t| t.kind() == DOT);
        let indexed = parent.kind() == ELEMENT_ACCESS && !parent.child_tokens().any(|t| t.kind() == QUESTION);
        if first && (dotted || indexed) {
            let member = parent.child_tokens().last().map(|t| t.text().to_vec()).unwrap_or_default();
            if member == b"HasValue" || member == b"GetValueOrDefault" {
                continue;
            }
            return Some(parent);
        }
    }
    None
}
