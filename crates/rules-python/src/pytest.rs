//! What rules about tests share: which functions are tests or fixtures, and the blocks that
//! expect an exception or a warning.

use tx0_python::kind::{BLOCK, CALL_EXPR, WITH_ITEM, WITH_STMT};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::api::{callee, functions_decorated, method_call};
use crate::scope::Scopes;

/// Whether a function is collected as a test by its name: `test` at its start.
pub(crate) fn is_test(def: SyntaxNode<'_>) -> bool {
    crate::defs::name(def).is_some_and(|n| n.starts_with(b"test"))
}

/// The functions of a file declared as pytest fixtures.
pub(crate) fn fixtures<'a>(cx: &Context<'a>, scopes: &mut Option<Scopes<'a>>) -> Vec<SyntaxNode<'a>> {
    if !cx.text().contains("fixture") {
        return Vec::new();
    }
    functions_decorated(cx, scopes, &["pytest.fixture", "pytest.yield_fixture"])
}

/// A `with` block that expects an exception or a warning: `pytest.raises`, `pytest.warns`
/// or one of the `assertRaises` family of `unittest`.
pub(crate) struct Expecting<'a> {
    pub(crate) call: SyntaxNode<'a>,
    pub(crate) block: SyntaxNode<'a>,
    /// Whether it expects a warning rather than an exception.
    pub(crate) warning: bool,
}

/// The `with` blocks of a file that expect an exception or a warning.
pub(crate) fn expecting<'a>(cx: &Context<'a>, scopes: &mut Option<Scopes<'a>>) -> Vec<Expecting<'a>> {
    let text = cx.text();
    if !text.contains("raises") && !text.contains("Raises") && !text.contains("arns") {
        return Vec::new();
    }
    let mut found = Vec::new();
    for stmt in cx.nodes_of(WITH_STMT) {
        let Some(block) = stmt.child(BLOCK) else { continue };
        for item in stmt.children().filter(|c| c.kind() == WITH_ITEM) {
            let Some(call) = item.first_child().filter(|c| c.kind() == CALL_EXPR) else { continue };
            let warning = match method_call(call) {
                Some((receiver, method)) if receiver.text() == b"self" => match method {
                    b"assertRaises" | b"assertRaisesRegex" => false,
                    b"assertWarns" | b"assertWarnsRegex" => true,
                    _ => continue,
                },
                _ => {
                    let last = crate::api::callee_last(call);
                    if !matches!(last, Some(b"raises" | b"warns")) {
                        continue;
                    }
                    let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                    match callee(scopes, call).as_deref() {
                        Some("pytest.raises") => false,
                        Some("pytest.warns") => true,
                        _ => continue,
                    }
                }
            };
            found.push(Expecting { call, block, warning });
        }
    }
    found
}

/// Whether a file holds tests: its path looks like a test module's, or it imports pytest or
/// `unittest`.
pub(crate) fn is_test_module(cx: &Context<'_>) -> bool {
    crate::naming::is_test_path(cx.path())
        || crate::api::imports_from(cx, "pytest")
        || crate::api::imports_from(cx, "unittest")
}

/// Whether a statement is an assertion: `assert`, or a call of a `self.assert...` method.
pub(crate) fn is_assertion(stmt: SyntaxNode<'_>) -> bool {
    use tx0_python::kind::{ASSERT_STMT, EXPR_STMT};
    if stmt.kind() == ASSERT_STMT {
        return true;
    }
    stmt.kind() == EXPR_STMT
        && stmt
            .first_child()
            .and_then(method_call)
            .is_some_and(|(receiver, method)| receiver.text() == b"self" && method.starts_with(b"assert"))
}
