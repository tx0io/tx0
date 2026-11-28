use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, FUNC_LIT, GO_STMT, IDENT, NAME, POINTER_TYPE, SELECTOR_EXPR, TYPE_NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, DeclKind, Scopes, Target};
use crate::syntax::unparen;

/// `go func() { ... t.Fatal(err) }()`: `Fatal`, `FailNow` and `Skip` end the test by
/// stopping the goroutine they run in, which must be the one running the test. Called
/// from a goroutine the test started, they stop only that goroutine, and the test goes on
/// as if the check had passed, or the runtime fails it later with a less clear message.
/// `t.Error` and a return report the failure from any goroutine.
///
/// The receiver must be a parameter of type `*testing.T`, `*testing.B`, `*testing.F` or
/// `testing.TB`, declared outside the function literal that the `go` statement runs, and
/// the call must be in that literal itself rather than in a function nested in it.
pub(crate) struct FatalInGoroutine(RuleInfo);

impl FatalInGoroutine {
    pub(crate) fn new() -> Self {
        Self(info(
            "fatal-in-goroutine",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "a test is stopped with `Fatal`, `FailNow` or `Skip` from a goroutine it started",
        ))
    }
}

impl Default for FatalInGoroutine {
    fn default() -> Self {
        Self::new()
    }
}

/// The methods that stop the calling goroutine.
const STOPPING: [&[u8]; 6] = [b"Fatal", b"Fatalf", b"FailNow", b"Skip", b"Skipf", b"SkipNow"];

impl Rule for FatalInGoroutine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[GO_STMT]).imports(&["testing"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"testing") {
            return;
        }
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(GO_STMT) {
            let Some(literal) = stmt.child(CALL_EXPR).and_then(SyntaxNode::first_child).map(unparen) else {
                continue;
            };
            if literal.kind() != FUNC_LIT {
                continue;
            }
            for call in literal.descendants().filter(|n| n.kind() == CALL_EXPR) {
                if call.ancestors().find(|a| a.kind() == FUNC_LIT) != Some(literal) {
                    continue;
                }
                let Some(selector) = call.first_child().filter(|n| n.kind() == SELECTOR_EXPR) else {
                    continue;
                };
                let Some(method) = selector.child_token(IDENT).filter(|m| STOPPING.contains(&m.text()))
                else {
                    continue;
                };
                let Some(receiver) = selector.first_child().filter(|n| n.kind() == NAME) else { continue };
                let Target::Decl(decl) = scopes.resolve(receiver) else { continue };
                let outside = !decl.node.ancestors().any(|a| a == literal);
                if decl.kind != DeclKind::Param
                    || !outside
                    || !decl.ty.is_some_and(|t| is_test_state(&scopes, t))
                {
                    continue;
                }
                let name = format!("{}.{}", cx.text_of(receiver), String::from_utf8_lossy(method.text()));
                cx.report(call, format!("`{name}` stops only this goroutine, not the test"))
                    .note("report with `Error` and return, or check the result in the test's goroutine")
                    .emit();
            }
        }
    }
}

/// `*testing.T`, `*testing.B`, `*testing.F` or `testing.TB`.
fn is_test_state(scopes: &Scopes<'_>, ty: SyntaxNode<'_>) -> bool {
    let (named, pointer) =
        if ty.kind() == POINTER_TYPE { (ty.first_child(), true) } else { (Some(ty), false) };
    let Some(named) = named.filter(|n| n.kind() == TYPE_NAME) else { return false };
    match scopes.imported(named) {
        Some((b"testing", b"T" | b"B" | b"F")) => pointer,
        Some((b"testing", b"TB")) => !pointer,
        _ => false,
    }
}
