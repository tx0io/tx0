use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::METHOD_DECL;

use super::facts::annotations_named;
use crate::decl;

/// Spring calls some annotated methods itself and expects a fixed shape: a `@Scheduled`
/// method takes no arguments, an `@EventListener` takes at most the event, an
/// `@InitBinder` method returns `void`, and an `@Async` method returns `void` or a
/// `Future`, since the caller gets its result only through the future. Other shapes fail
/// when the application starts, or lose the result, as the Spring documentation of each
/// annotation says.
///
/// Reported is a `@Scheduled` method with parameters, an `@EventListener` with more than one,
/// an `@InitBinder` method that returns a value, and an `@Async` method whose return type is
/// neither `void` nor a `Future`, `CompletableFuture`, `CompletionStage` or
/// `ListenableFuture`.
pub(crate) struct SpringHandlerSignature(RuleInfo);

impl SpringHandlerSignature {
    pub(crate) fn new() -> Self {
        Self(info(
            "spring-callback-shape",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a method that Spring calls has a signature that Spring rejects or cannot use",
        ))
    }
}

impl Default for SpringHandlerSignature {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SpringHandlerSignature {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let params = decl::parameters(method).len();
            let message = if !annotations_named(method, &["Scheduled"]).is_empty() && params > 0 {
                "Spring calls a `@Scheduled` method without arguments, so it rejects one with parameters"
            } else if !annotations_named(method, &["EventListener"]).is_empty() && params > 1 {
                "an `@EventListener` method takes at most the event as its parameter"
            } else if !annotations_named(method, &["InitBinder"]).is_empty() && !decl::returns_void(method) {
                "an `@InitBinder` method must return `void`"
            } else if !annotations_named(method, &["Async"]).is_empty()
                && !decl::returns_void(method)
                && !decl::return_type(method).and_then(decl::simple_name).is_some_and(|n| {
                    [&b"Future"[..], b"CompletableFuture", b"CompletionStage", b"ListenableFuture"]
                        .contains(&n)
                })
            {
                "the result of an `@Async` method reaches the caller only through a `Future`; this one is lost"
            } else {
                continue;
            };
            found.push((method.child(tx0_java::kind::NAME).unwrap_or(method), message));
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
