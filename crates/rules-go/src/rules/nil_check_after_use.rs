use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    BANG_EQ, BINARY_EXPR, BLOCK, CALL_EXPR, CASE_CLAUSE, EQ_EQ, FOR_STMT, FUNC_LIT, IF_STMT, NAME,
    SELECT_STMT, SELECTOR_EXPR, SWITCH_STMT, TYPE_SWITCH_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{If, is_nil, may_change, operator, statements, unparen};

/// ```go
/// name := cfg.Name
/// if cfg == nil {
///     return errNoConfig
/// }
/// ```
/// If `cfg` can be nil, which the check says it can, the first line already panicked
/// before the check could help. The check belongs before the first use.
///
/// Both statements must be in the same block, the use first: a field selection `p.f`
/// through the variable that is not a method call, in a statement that is not itself a
/// branch. The later statement must be an `if` whose condition compares the variable with
/// `nil`, and its init statement must not assign the variable. No statement in between may assign the variable, and none may be a branch,
/// whose own checks could guard the use; and no earlier `if` of the block, or `if` around
/// it, may compare the variable with `nil` already.
pub(crate) struct NilCheckAfterUse(RuleInfo);

impl NilCheckAfterUse {
    pub(crate) fn new() -> Self {
        Self(info(
            "nil-check-after-use",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a pointer is compared with nil after a field was already read or written through it",
        ))
    }
}

impl Default for NilCheckAfterUse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NilCheckAfterUse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for kind in [BLOCK, CASE_CLAUSE] {
            for list in cx.nodes_of(kind) {
                // Only an `if` among the statements can check for nil.
                if !list.children().any(|c| c.kind() == IF_STMT) {
                    continue;
                }
                let stmts = statements(list);
                for (i, stmt) in stmts.iter().enumerate() {
                    let Some(parts) = If::of(*stmt).filter(|_| stmt.kind() == IF_STMT) else { continue };
                    let Some(variable) = nil_compared(&scopes, parts.condition) else { continue };
                    let target = scopes.resolve(variable);
                    // `if p = next(); p == nil` checks a new value.
                    if !matches!(target, Target::Decl(_))
                        || parts.init.is_some_and(|i| may_change(i, variable.text()))
                    {
                        continue;
                    }
                    // A check before, in this block or around it, already guards the use.
                    let checked_before = stmts[..i].iter().any(|s| {
                        If::of(*s)
                            .filter(|_| s.kind() == IF_STMT)
                            .and_then(|p| nil_compared(&scopes, p.condition))
                            .is_some_and(|v| scopes.resolve(v) == target)
                    }) || list.ancestors().filter(|a| a.kind() == IF_STMT).any(|a| {
                        If::of(a)
                            .and_then(|p| nil_compared(&scopes, p.condition))
                            .is_some_and(|v| scopes.resolve(v) == target)
                    });
                    if checked_before {
                        continue;
                    }
                    for earlier in stmts[..i].iter().rev() {
                        if BRANCHES.contains(&earlier.kind()) || may_change(*earlier, variable.text()) {
                            break;
                        }
                        let Some(use_) = field_use(&scopes, *earlier, target) else { continue };
                        let name = String::from_utf8_lossy(variable.text()).into_owned();
                        cx.report(use_, format!("`{name}` is used here before it is checked for nil"))
                            .label(parts.condition, "checked here")
                            .note("check for nil before the first use")
                            .emit();
                        break;
                    }
                }
            }
        }
    }
}

const BRANCHES: [tx0_syntax::SyntaxKind; 5] = [IF_STMT, FOR_STMT, SWITCH_STMT, TYPE_SWITCH_STMT, SELECT_STMT];

/// The variable of a condition `v == nil` or `v != nil`.
fn nil_compared<'a>(scopes: &Scopes<'_>, condition: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    let condition = unparen(condition);
    if condition.kind() != BINARY_EXPR
        || !matches!(operator(condition), Some(k) if k == EQ_EQ || k == BANG_EQ)
    {
        return None;
    }
    let mut operands = condition.children().map(unparen);
    let (left, right) = (operands.next()?, operands.next()?);
    let variable = if is_nil(scopes, right) {
        left
    } else if is_nil(scopes, left) {
        right
    } else {
        return None;
    };
    (variable.kind() == NAME).then_some(variable)
}

/// A field selection through the variable in a statement, outside function literals and
/// not as the callee of a call.
fn field_use<'a>(scopes: &Scopes<'_>, stmt: SyntaxNode<'a>, target: Target<'_>) -> Option<SyntaxNode<'a>> {
    stmt.descendants().find(|n| {
        if n.kind() != SELECTOR_EXPR || n.ancestors().take_while(|a| *a != stmt).any(|a| a.kind() == FUNC_LIT)
        {
            return false;
        }
        let operand = n.first_child().filter(|o| o.kind() == NAME);
        let callee = n.parent().is_some_and(|p| p.kind() == CALL_EXPR && p.first_child() == Some(*n));
        !callee && operand.is_some_and(|o| scopes.resolve(o) == target)
    })
}
