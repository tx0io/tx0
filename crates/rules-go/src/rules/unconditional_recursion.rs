use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    AMP_AMP, BINARY_EXPR, BLOCK, CALL_EXPR, DEFER_STMT, FOR_STMT, FUNC_DECL, FUNC_LIT, GO_STMT, GOTO_STMT,
    IDENT, IF_STMT, LABELED_STMT, NAME, PARAM_DECL, PIPE_PIPE, RECEIVER, RETURN_STMT, SELECT_STMT,
    SELECTOR_EXPR, SWITCH_STMT, TYPE_SWITCH_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{operator, statements, unparen};

/// `func (c Celsius) Value() float64 { return c.Value() }`: the call comes before any
/// condition or return, so every call makes another one until the goroutine's stack is
/// exhausted and the program dies. Usually a field, an embedded value or a function of
/// another package with the same name was meant.
///
/// A statement of the function's body itself, before the first statement that could branch
/// or leave (`if`, `switch`, `select`, `for`, `go`, `defer`, a label, `return` of anything
/// else, `goto` or `panic`), must call the function: a plain function by its name, or a
/// method through the receiver's name, and not inside a function literal or behind `&&`
/// or `||`. Names are resolved, so a call of a shadowing
/// variable or of a package's function is not mistaken for one.
pub(crate) struct UnconditionalRecursion(RuleInfo);

impl UnconditionalRecursion {
    pub(crate) fn new() -> Self {
        Self(info(
            "unconditional-recursion",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a function calls itself before anything could stop it, so it recurses until the stack overflows",
        ))
    }
}

impl Default for UnconditionalRecursion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnconditionalRecursion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNC_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for function in cx.nodes_of(FUNC_DECL) {
            let Some(body) = function.child(BLOCK) else { continue };
            let Some(name) = function.child_token(IDENT) else { continue };
            let receiver = function
                .child(RECEIVER)
                .and_then(|r| r.descendants().find(|n| n.kind() == PARAM_DECL))
                .and_then(|p| p.child_token(IDENT));
            'statements: for stmt in statements(body) {
                if BRANCHING.contains(&stmt.kind()) {
                    break;
                }
                for call in unconditional_calls(stmt) {
                    if calls_itself(
                        &scopes,
                        call,
                        function,
                        name.text(),
                        receiver.map(tx0_syntax::SyntaxToken::text),
                    ) {
                        let shown = String::from_utf8_lossy(name.text()).into_owned();
                        cx.report(call, format!("`{shown}` calls itself before anything can stop it"))
                            .note("every call starts another one until the stack overflows")
                            .emit();
                        break 'statements;
                    }
                }
                if stmt.kind() == RETURN_STMT {
                    break;
                }
            }
        }
    }
}

/// The calls in a statement, in the order they are written, without those in function
/// literals or behind `&&` and `||`, which may not run. One walk from the top, so that a
/// long chain of calls takes linear time.
fn unconditional_calls(stmt: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let mut out = Vec::new();
    let mut stack = vec![stmt];
    while let Some(node) = stack.pop() {
        let conditional = node != stmt
            && (node.kind() == FUNC_LIT
                || (node.kind() == BINARY_EXPR
                    && matches!(operator(node), Some(k) if k == AMP_AMP || k == PIPE_PIPE)));
        if conditional {
            continue;
        }
        if node.kind() == CALL_EXPR {
            out.push(node);
        }
        let start = stack.len();
        stack.extend(node.children());
        stack[start..].reverse();
    }
    out
}

/// Statements that may branch or leave the function before the statements after them.
const BRANCHING: [tx0_syntax::SyntaxKind; 10] = [
    DEFER_STMT,
    FOR_STMT,
    GO_STMT,
    GOTO_STMT,
    IF_STMT,
    LABELED_STMT,
    SELECT_STMT,
    SWITCH_STMT,
    TYPE_SWITCH_STMT,
    FUNC_LIT,
];

/// Whether a call calls the function it is in: by its name for a function, or through
/// the receiver's name for a method.
fn calls_itself(
    scopes: &Scopes<'_>,
    call: SyntaxNode<'_>,
    function: SyntaxNode<'_>,
    name: &[u8],
    receiver: Option<&[u8]>,
) -> bool {
    let Some(callee) = call.first_child().map(unparen) else { return false };
    match receiver {
        None => {
            callee.kind() == NAME
                && callee.text() == name
                && matches!(scopes.resolve(callee), Target::Decl(Decl { kind: DeclKind::Func, node, .. }) if node == function)
        }
        Some(receiver) => {
            if callee.kind() != SELECTOR_EXPR || callee.child_token(IDENT).is_none_or(|m| m.text() != name) {
                return false;
            }
            let Some(operand) = callee.first_child().filter(|o| o.kind() == NAME && o.text() == receiver)
            else {
                return false;
            };
            matches!(scopes.resolve(operand), Target::Decl(Decl { kind: DeclKind::Receiver, .. }))
        }
    }
}
