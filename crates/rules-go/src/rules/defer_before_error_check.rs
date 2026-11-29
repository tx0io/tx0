use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    ASSIGN_STMT, BANG_EQ, BINARY_EXPR, CALL_EXPR, DEFER_STMT, EQ, EQ_EQ, EXPR_LIST, IDENT, IF_STMT, NAME,
    SELECTOR_EXPR, SHORT_VAR_DECL,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{If, operator, unparen};

/// `resp, err := http.Get(url)` directly followed by `defer resp.Body.Close()`, with `err`
/// checked only afterwards. When the call fails, its other results are usually nil, so
/// the deferred call panics or acts on a value that is not valid.
///
/// The assignment must have a call as its only value and at least two names on the left,
/// the last of which contains `err` and is compared with `nil` by a later `if` of the same
/// block, before any other use. The `defer` must be the very next statement and call a
/// method reached from the first name through fields only, as in `resp.Body.Close`; both
/// names are resolved, so they are the variables the assignment sets. A deferred call that
/// merely takes the first result as an argument, such as `os.RemoveAll(dir)`, is not
/// reported, since such functions usually accept a zero value.
pub(crate) struct DeferBeforeErrorCheck(RuleInfo);

impl DeferBeforeErrorCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "defer-before-error-check",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a call on a result is deferred before the error of the call is checked",
        ))
    }
}

impl Default for DeferBeforeErrorCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeferBeforeErrorCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DEFER_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for defer in cx.nodes_of(DEFER_STMT) {
            let Some(assignment) = previous_statement(defer) else { continue };
            let Some((first, err)) = call_results(assignment) else { continue };
            let Some(deferred) = defer.child(CALL_EXPR).and_then(SyntaxNode::first_child) else { continue };
            let Some(receiver) = field_path_root(deferred) else { continue };
            if receiver.text() != first.text() {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let (first_target, err_target) = (scopes.resolve(first), scopes.resolve(err));
            if !matches!(first_target, Target::Decl(_))
                || scopes.resolve(receiver) != first_target
                || !matches!(err_target, Target::Decl(_))
            {
                continue;
            }
            let Some(check) =
                first_use(scopes, defer, err_target).filter(|s| checks_nil(scopes, *s, err_target))
            else {
                continue;
            };
            let (deferred, first, err) = (cx.text_of(deferred), cx.text_of(first), cx.text_of(err));
            cx.report(defer, format!("`{deferred}` is deferred before `{err}` is checked"))
                .label(check, format!("`{err}` is checked here"))
                .note(format!(
                    "if the call fails, `{first}` is usually not valid; defer this after the check"
                ))
                .emit();
        }
    }
}

/// The statement right before `stmt` in its list.
fn previous_statement(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let parent = stmt.parent()?;
    let mut previous = None;
    for child in parent.children() {
        if child == stmt {
            return previous;
        }
        previous = Some(child);
    }
    None
}

/// The first and the last name that an assignment of a single call sets, when there are
/// at least two, the first is not `_` and the last contains `err`.
fn call_results(assignment: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, SyntaxNode<'_>)> {
    let kind = assignment.kind();
    if kind != SHORT_VAR_DECL && !(kind == ASSIGN_STMT && assignment.child_token(EQ).is_some()) {
        return None;
    }
    let mut lists = assignment.children().filter(|n| n.kind() == EXPR_LIST);
    let (left, right) = (lists.next()?, lists.next()?);
    let mut values = right.children();
    if values.next().map(unparen)?.kind() != CALL_EXPR || values.next().is_some() {
        return None;
    }
    let names: Vec<SyntaxNode<'_>> = left.children().collect();
    let [first, .., last] = names.as_slice() else { return None };
    let usable = |n: &SyntaxNode<'_>| n.kind() == NAME && n.text() != b"_";
    let error_like = last.text().to_ascii_lowercase().windows(3).any(|w| w == b"err");
    (usable(first) && usable(last) && error_like).then_some((*first, *last))
}

/// `resp` in `resp.Body.Close`: the name a method is selected from through fields only.
fn field_path_root(callee: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut node = callee;
    let mut selectors = 0;
    while node.kind() == SELECTOR_EXPR && node.child_token(IDENT).is_some() {
        node = node.first_child()?;
        selectors += 1;
    }
    (selectors > 0 && node.kind() == NAME).then_some(node)
}

/// The first statement after `stmt` in its list that uses the variable `target`.
fn first_use<'a>(scopes: &Scopes<'_>, stmt: SyntaxNode<'a>, target: Target<'_>) -> Option<SyntaxNode<'a>> {
    std::iter::successors(stmt.next_sibling(), |s| s.next_sibling())
        .find(|s| s.descendants().any(|n| n.kind() == NAME && scopes.resolve(n) == target))
}

/// Whether a statement is an `if` whose condition compares the variable `target` with
/// `nil`, and whose init statement, if any, does not use it.
fn checks_nil(scopes: &Scopes<'_>, stmt: SyntaxNode<'_>, target: Target<'_>) -> bool {
    let Some(stmt) = If::of(stmt).filter(|_| stmt.kind() == IF_STMT) else { return false };
    let is = |node: SyntaxNode<'_>, wanted: Target<'_>| node.kind() == NAME && scopes.resolve(node) == wanted;
    if stmt.init.is_some_and(|init| init.descendants().any(|n| is(n, target))) {
        return false;
    }
    std::iter::once(stmt.condition).chain(stmt.condition.descendants()).any(|expr| {
        let comparison = matches!(operator(expr), Some(op) if op == EQ_EQ || op == BANG_EQ);
        let operands: Vec<SyntaxNode<'_>> = expr.children().map(unparen).collect();
        let nil = Target::Builtin("nil");
        expr.kind() == BINARY_EXPR
            && comparison
            && matches!(*operands, [a, b] if (is(a, target) && is(b, nil)) || (is(a, nil) && is(b, target)))
    })
}
