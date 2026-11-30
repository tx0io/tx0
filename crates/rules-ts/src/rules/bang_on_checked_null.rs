use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    BANG, BINARY_EXPR, CALL_EXPR, CONDITIONAL_EXPR, IF_STMT, INDEX_EXPR, MEMBER_EXPR, NAME_REF,
    NON_NULL_EXPR, NULL_KW, PREFIX_EXPR,
};

use super::info;
use crate::scope::{Scopes, Target, Variable};
use crate::syntax::{FUNCTIONS, enclosing_function, operation, unparen};

/// `if (user == null) { log(user!.id); }`: the `!` tells the compiler that `user` is set
/// right where the check before it found that it is not, so the line fails at run time
/// with a `TypeError` whenever it runs. Usually the branches are swapped, or the check
/// meant the opposite.
///
/// Reported are non-null assertions on a variable in the branch of an `if` statement or
/// a `?:` where its condition says the variable is `null` or `undefined`: the branch taken
/// when `x == null`, `x === null`, `x === undefined` or `!x` holds, also as one operand of
/// `&&`, and the `else` branch of `x != null`, `x !== null`, `x !== undefined` or `x`,
/// also as one operand of `||`. After `!x` or `x`, which also hold for `0` and `""`, only
/// assertions followed by a member access, index or call count. Assertions in nested
/// functions, after the variable is assigned in the branch, or on a variable that another
/// function assigns, are left alone.
pub(crate) struct BangOnCheckedNull(RuleInfo);

impl BangOnCheckedNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "bang-on-checked-null",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a non-null assertion is made in the branch where a check found the value null or undefined",
        ))
    }
}

impl Default for BangOnCheckedNull {
    fn default() -> Self {
        Self::new()
    }
}

/// What a condition says about a variable when it holds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Says {
    /// `x == null` and the like: the variable is null or undefined.
    Nullish,
    /// `!x`: the variable is falsy.
    Falsy,
    /// `x != null` and the like: the variable is neither.
    Set,
    /// `x`: the variable is truthy.
    Truthy,
}

impl Rule for BangOnCheckedNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NON_NULL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let mut found = Vec::new();
        for assertion in cx.nodes_of(NON_NULL_EXPR) {
            let Some(operand) = assertion.first_child().map(unparen).filter(|o| o.kind() == NAME_REF) else {
                continue;
            };
            let used = assertion.parent().is_some_and(|p| {
                [MEMBER_EXPR, INDEX_EXPR, CALL_EXPR].contains(&p.kind()) && p.first_child() == Some(assertion)
            });
            // The branches around the assertion, innermost first, up to its function.
            let mut child = assertion;
            for ancestor in assertion.ancestors() {
                if FUNCTIONS.contains(&ancestor.kind()) {
                    break;
                }
                let branch = child;
                child = ancestor;
                let Some((condition, nullish_branch)) = null_branch(ancestor, branch) else { continue };
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                let Target::Variable(var) = scopes.resolve(operand) else { break };
                let Some(says) = says_about(scopes, condition, var, nullish_branch) else { continue };
                let certain = matches!(says, Says::Nullish | Says::Set) || used;
                if certain
                    && !assigned_between(scopes, var, condition, assertion)
                    && !set_elsewhere(scopes, var, assertion)
                {
                    found.push((assertion, String::from_utf8_lossy(operand.text()).into_owned()));
                }
                break;
            }
        }
        for (assertion, name) in found {
            cx.report(
                assertion,
                format!("`{name}` is asserted to be set where the check above found it is not"),
            )
            .note("swap the branches, or handle the missing value here")
            .emit();
        }
    }
}

/// The condition of an `if` or `?:` and which branch `branch` is: `true` for the one taken
/// when the condition holds, `false` for the other. `None` if `branch` is the condition.
fn null_branch<'a>(node: SyntaxNode<'a>, branch: SyntaxNode<'a>) -> Option<(SyntaxNode<'a>, bool)> {
    if node.kind() != IF_STMT && node.kind() != CONDITIONAL_EXPR {
        return None;
    }
    let mut parts = node.children();
    let condition = parts.next()?;
    let then = parts.next()?;
    if branch == then {
        return Some((condition, true));
    }
    (parts.next() == Some(branch)).then_some((condition, false))
}

/// What a condition says about a variable in the branch taken when it holds (`holds`) or
/// when it fails, as far as it makes the variable null, undefined or falsy there.
fn says_about(
    scopes: &Scopes<'_>,
    condition: SyntaxNode<'_>,
    var: Variable<'_>,
    holds: bool,
) -> Option<Says> {
    let condition = unparen(condition);
    if let Some(op) = operation(condition).filter(|_| condition.kind() == BINARY_EXPR) {
        // `a && b` holds only if both hold; `a || b` fails only if both fail.
        if (op.operator == "&&" && holds) || (op.operator == "||" && !holds) {
            return says_about(scopes, op.left, var, holds)
                .or_else(|| says_about(scopes, op.right, var, holds));
        }
    }
    let says = test_of(scopes, condition, var)?;
    match (says, holds) {
        (Says::Nullish | Says::Falsy, true) => Some(says),
        (Says::Set, false) => Some(Says::Nullish),
        (Says::Truthy, false) => Some(Says::Falsy),
        _ => None,
    }
}

/// What a single test says about a variable when it holds.
fn test_of(scopes: &Scopes<'_>, test: SyntaxNode<'_>, var: Variable<'_>) -> Option<Says> {
    let test = unparen(test);
    let is_var = |n: SyntaxNode<'_>| {
        let n = unparen(n);
        n.kind() == NAME_REF && scopes.resolve(n) == Target::Variable(var)
    };
    if is_var(test) {
        return Some(Says::Truthy);
    }
    if test.kind() == PREFIX_EXPR && test.first_token().is_some_and(|t| t.kind() == BANG) {
        return test.first_child().filter(|o| is_var(*o)).map(|_| Says::Falsy);
    }
    let op = operation(test).filter(|_| test.kind() == BINARY_EXPR)?;
    let nothing = |n: SyntaxNode<'_>| {
        let n = unparen(n);
        n.first_token().is_some_and(|t| t.kind() == NULL_KW) && n.first_token() == n.last_token()
            || (n.kind() == NAME_REF && scopes.global(n) == Some("undefined"))
    };
    let compared = (is_var(op.left) && nothing(op.right)) || (is_var(op.right) && nothing(op.left));
    if !compared {
        return None;
    }
    match op.operator {
        "==" | "===" => Some(Says::Nullish),
        "!=" | "!==" => Some(Says::Set),
        _ => None,
    }
}

/// Whether a function other than the one around the assertion assigns the variable, as
/// an `init()` called inside the branch may.
fn set_elsewhere(scopes: &Scopes<'_>, var: Variable<'_>, assertion: SyntaxNode<'_>) -> bool {
    let here = enclosing_function(assertion);
    scopes.references(var).any(|r| r.access.writes() && enclosing_function(r.token.parent()) != here)
}

/// Whether the variable is assigned anywhere between the end of the condition and the
/// assertion.
fn assigned_between(
    scopes: &Scopes<'_>,
    var: Variable<'_>,
    condition: SyntaxNode<'_>,
    assertion: SyntaxNode<'_>,
) -> bool {
    let (from, to) = (condition.text_range().end, assertion.text_range().start);
    scopes.references(var).any(|r| {
        let at = r.token.text_range().start;
        r.access.writes() && at >= from && at < to
    })
}
