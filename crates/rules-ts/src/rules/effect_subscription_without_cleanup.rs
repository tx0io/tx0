use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARROW_FUNCTION, BLOCK, CALL_EXPR, DECLARATOR, EXPR_STMT, FUNCTION_EXPR, NAME_REF, OBJECT_EXPR,
    RETURN_STMT, TRUE_KW, VAR_DECL,
};

use super::{calls, info, react};
use crate::syntax::{arguments, callee, member, own_descendants, statements, unparen};

/// `useEffect(() => { window.addEventListener("resize", onResize); }, [])`: an effect that
/// starts an interval or adds a listener to `window` or `document` and returns no cleanup
/// keeps it running after the component is gone. Each new run of the effect adds another
/// one, so handlers fire twice and more, and they call into a component that no longer
/// exists. The function the effect returns is where React stops them: `clearInterval` or
/// `removeEventListener` with the same handler.
///
/// Reported are calls of `setInterval` and of `addEventListener` on `window`, `document`,
/// `document.body`, `document.documentElement` or `globalThis` that are statements directly
/// in the body of an effect callback, or initialize a constant there, when the callback has
/// no `return` of its own and does not mention `clearInterval`, `removeEventListener` or an
/// `AbortController`. Listeners added with `once: true` or a `signal` are left alone.
pub(crate) struct EffectSubscriptionWithoutCleanup(RuleInfo);

impl EffectSubscriptionWithoutCleanup {
    pub(crate) fn new() -> Self {
        Self(info(
            "effect-subscription-without-cleanup",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an effect starts an interval or adds a global listener and returns no cleanup to stop it",
        ))
    }
}

impl Default for EffectSubscriptionWithoutCleanup {
    fn default() -> Self {
        Self::new()
    }
}

const GLOBAL_TARGETS: &[&[&str]] =
    &[&["window"], &["document"], &["document", "body"], &["document", "documentElement"], &["globalThis"]];

impl Rule for EffectSubscriptionWithoutCleanup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).tokens(&["useEffect", "useLayoutEffect"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("setInterval") && !cx.text_has("addEventListener") {
            return;
        }
        let mut found = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(react::hook(call).as_deref(), Some("useEffect" | "useLayoutEffect")) {
                continue;
            }
            let Some(callback) = arguments(call).first().map(|a| unparen(*a)) else { continue };
            if callback.kind() != ARROW_FUNCTION && callback.kind() != FUNCTION_EXPR {
                continue;
            }
            let Some(body) = callback.child(BLOCK) else { continue };
            let own = own_descendants(body);
            if own.iter().any(|n| n.kind() == RETURN_STMT) || mentions_cleanup(callback) {
                continue;
            }
            for statement in statements(body) {
                let Some(started) = started_call(statement) else { continue };
                if let Some(what) = subscription(started) {
                    found.push((started, what));
                }
            }
        }
        for (call, what) in found {
            let message = match what {
                Subscription::Interval => {
                    "this effect starts an interval and returns no cleanup to stop it".to_owned()
                }
                Subscription::Listener(target) => {
                    format!("this effect adds a listener to `{target}` and returns no cleanup to remove it")
                }
            };
            let note = match what {
                Subscription::Interval => "return `() => clearInterval(id)` from the effect",
                Subscription::Listener(_) => {
                    "return a function from the effect that calls `removeEventListener` with the same handler"
                }
            };
            cx.report(call, message).note(note).emit();
        }
    }
}

#[derive(Clone, Copy)]
enum Subscription {
    Interval,
    Listener(&'static str),
}

/// The call a statement makes on its own or uses to initialize a variable.
fn started_call(statement: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let expr = if statement.kind() == EXPR_STMT {
        statement.first_child().map(unparen)?
    } else if statement.kind() == VAR_DECL {
        let declarator = statement.child(DECLARATOR)?;
        declarator.children().nth(1).map(unparen)?
    } else {
        return None;
    };
    (expr.kind() == CALL_EXPR).then_some(expr)
}

/// What a call starts that needs a cleanup, if anything.
fn subscription(call: SyntaxNode<'_>) -> Option<Subscription> {
    let target = callee(call)?;
    if target.kind() == NAME_REF {
        return (target.text() == b"setInterval").then_some(Subscription::Interval);
    }
    let (object, name) = member(target)?;
    let path = calls::path(unparen(object))?;
    if name == "setInterval" {
        return (path == [b"window".as_slice()]).then_some(Subscription::Interval);
    }
    if name != "addEventListener" {
        return None;
    }
    let target = GLOBAL_TARGETS
        .iter()
        .find(|g| g.len() == path.len() && g.iter().zip(&path).all(|(a, b)| a.as_bytes() == *b))?;
    let args = arguments(call);
    if args.iter().skip(2).any(|a| self_removing(*a)) {
        return None;
    }
    Some(Subscription::Listener(match target.len() {
        1 => target[0],
        _ if target[1] == "body" => "document.body",
        _ => "document.documentElement",
    }))
}

/// Whether listener options remove the listener on their own: `once: true` or a `signal`.
fn self_removing(options: SyntaxNode<'_>) -> bool {
    let options = unparen(options);
    if options.kind() != OBJECT_EXPR {
        return false;
    }
    let once = calls::property(options, "once")
        .is_some_and(|v| unparen(v).first_token().is_some_and(|t| t.kind() == TRUE_KW));
    once || calls::property(options, "signal").is_some()
}

/// Whether the callback mentions a way of stopping what it starts, anywhere inside.
fn mentions_cleanup(callback: SyntaxNode<'_>) -> bool {
    callback
        .tokens()
        .any(|t| matches!(t.text(), b"clearInterval" | b"removeEventListener" | b"AbortController"))
}
