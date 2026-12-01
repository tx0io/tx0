use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, EQ, EXPR_LIST, NAME, SELECTOR_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::request::{Framework, Web};
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{declared_call, unparen};

/// `e.Debug = true` on an echo server makes its default error handler answer every
/// error with the error's own text, such as the message of a failed database query, and
/// log more than a server in use should. The details help an attacker map the system
/// (CWE-489, CWE-209).
///
/// Reported is `Debug` set to `true` on a variable declared with the value `echo.New()`
/// of echo, resolved through the imports, outside test files.
pub(crate) struct EchoDebugMode(RuleInfo);

impl EchoDebugMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "echo-debug-mode",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-489"],
            "an echo server is switched to debug mode, which sends error details to clients",
        ))
    }
}

impl Default for EchoDebugMode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EchoDebugMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT]).text(&[".Debug"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().ends_with("_test.go") {
            return;
        }
        let web = Web::of(cx.tree());
        if !web.any() {
            return;
        }
        let mut scopes = None;
        for assign in cx.nodes_of(ASSIGN_STMT) {
            if assign.child_token(EQ).is_none() {
                continue;
            }
            let lists: Vec<SyntaxNode<'_>> = assign.children().filter(|c| c.kind() == EXPR_LIST).collect();
            let [targets, values] = lists.as_slice() else { continue };
            let (Some(target), Some(value)) = (targets.first_child(), values.first_child()) else { continue };
            if targets.children().nth(1).is_some() || target.kind() != SELECTOR_EXPR {
                continue;
            }
            if target.child_token(tx0_go::kind::IDENT).is_none_or(|t| t.text() != b"Debug") {
                continue;
            }
            let Some(server) = target.first_child().map(unparen).filter(|s| s.kind() == NAME) else {
                continue;
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let value = unparen(value);
            if value.text() != b"true" || matches!(scopes.resolve(value), Target::Decl(_)) {
                continue;
            }
            let Target::Decl(decl @ Decl { kind: DeclKind::Var, .. }) = scopes.resolve(server) else {
                continue;
            };
            let made = declared_call(decl).and_then(|c| web.function(scopes, c));
            if made != Some((Framework::Echo, &b"New"[..])) {
                continue;
            }
            cx.report(assign, "the echo server runs in debug mode, which sends error details to clients")
                .note("keep debug mode to development builds")
                .emit();
        }
    }
}
