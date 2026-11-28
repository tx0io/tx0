use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{AMP, ASSIGN_STMT, CALL_EXPR, EXPR_LIST, FOR_STMT, NAME, RANGE_CLAUSE, UNARY_EXPR};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{is_builtin_call, unparen};
use crate::version::{GO_MOD, before};

/// ```go
/// for _, item := range items {
///     ptrs = append(ptrs, &item)
/// }
/// ```
/// Before Go 1.22, the variables a `range` clause declares are shared by all iterations,
/// so `&item` is the same pointer every time, and after the loop every element of `ptrs`
/// points to the last item. Taking the address of the element, `&items[i]`, or copying
/// the variable first gives distinct pointers. Since Go 1.22 each iteration has its own
/// variables.
///
/// The rule applies to files whose nearest `go.mod` names a version before 1.22. Reported
/// is `&v` of a variable that a `range` clause declares with `:=`, when the pointer is
/// appended to a slice or stored by an assignment whose target is not a plain variable
/// declared in the loop, such as an element, a field or a variable declared before it.
/// An assignment followed by `break` or `return` is left alone, since the loop ends
/// while the variable still holds the value.
pub(crate) struct LoopVariableAddress(RuleInfo);

impl LoopVariableAddress {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-variable-address",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the address of a range variable is kept beyond its iteration, before Go 1.22, so all copies point to one variable",
        ))
    }
}

impl Default for LoopVariableAddress {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopVariableAddress {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(GO_MOD)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !before(cx, 22) {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(range) = stmt.child(RANGE_CLAUSE) else { continue };
            if range.child_token(tx0_go::kind::COLON_EQ).is_none() {
                continue;
            }
            let variables: Vec<Target<'_>> = range
                .child(EXPR_LIST)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|n| n.kind() == NAME && n.text() != b"_")
                .map(|n| scopes.resolve(n))
                .collect();
            for address in
                stmt.descendants().filter(|n| n.kind() == UNARY_EXPR && n.child_token(AMP).is_some())
            {
                let Some(operand) = address.first_child().map(unparen).filter(|o| o.kind() == NAME) else {
                    continue;
                };
                if !variables.contains(&scopes.resolve(operand)) {
                    continue;
                }
                if kept(&scopes, stmt, address) {
                    found.push((address, String::from_utf8_lossy(operand.text()).into_owned()));
                }
            }
        }
        for (address, name) in found {
            cx.report(address, format!("`&{name}` is the same pointer in every iteration"))
                .note("take the address of the element, or copy the variable inside the loop first")
                .emit();
        }
    }
}

/// Whether a pointer is appended to a slice, or assigned to something other than a plain
/// variable declared inside the loop.
fn kept(scopes: &Scopes<'_>, loop_: SyntaxNode<'_>, address: SyntaxNode<'_>) -> bool {
    let Some(parent) = address.parent() else { return false };
    if parent.kind() == tx0_go::kind::ARG_LIST {
        let call = parent.parent().filter(|c| c.kind() == CALL_EXPR);
        let appended = call.is_some_and(|c| is_builtin_call(scopes, c, "append"));
        return appended && parent.children().next() != Some(address);
    }
    if parent.kind() != EXPR_LIST {
        return false;
    }
    let Some(assign) = parent.parent().filter(|a| a.kind() == ASSIGN_STMT) else { return false };
    // A loop left right after the assignment keeps the variable at that value.
    let leaves = assign
        .next_sibling()
        .is_some_and(|n| n.kind() == tx0_go::kind::BREAK_STMT || n.kind() == tx0_go::kind::RETURN_STMT);
    if leaves {
        return false;
    }
    let lists: Vec<_> = assign.children().filter(|n| n.kind() == EXPR_LIST).collect();
    let [targets, values] = lists.as_slice() else { return false };
    if *values != parent {
        return false;
    }
    let position = values.children().position(|v| v == address);
    let Some(target) = position.and_then(|p| targets.children().nth(p)).map(unparen) else { return false };
    if target.kind() != NAME {
        return true;
    }
    match scopes.resolve(target) {
        Target::Decl(decl) => !crate::syntax::inside(decl.node, loop_),
        _ => true,
    }
}
