use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{EXPR_STMT, METHOD_CALL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, unparen};

/// `names.stream().filter(n -> n.isEmpty()).map(String::trim);` as a statement does
/// nothing: stream operations such as `filter`, `map` and `peek` only describe a pipeline,
/// and nothing runs until a terminal operation such as `forEach`, `collect` or `count`
/// consumes it. Here no terminal operation follows, so the lambdas never run.
///
/// Reported are expression statements that end in an intermediate operation of a chain
/// that starts with `stream()`, `parallelStream()`, `Arrays.stream`, or `range`,
/// `rangeClosed` or `iterate` of `IntStream`, `LongStream` or `Stream`.
pub(crate) struct UnusedStream(RuleInfo);

impl UnusedStream {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-stream",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a stream pipeline ends without a terminal operation, so none of its steps run",
        ))
    }
}

impl Default for UnusedStream {
    fn default() -> Self {
        Self::new()
    }
}

const INTERMEDIATE: [&str; 17] = [
    "filter",
    "map",
    "mapToInt",
    "mapToLong",
    "mapToDouble",
    "mapToObj",
    "flatMap",
    "peek",
    "sorted",
    "distinct",
    "limit",
    "skip",
    "boxed",
    "takeWhile",
    "dropWhile",
    "parallel",
    "sequential",
];

/// Whether a call creates a stream.
fn is_source(call: Call<'_>) -> bool {
    if call.named("stream") || call.named("parallelStream") {
        return true;
    }
    let factory = call.named("range") || call.named("rangeClosed") || call.named("iterate");
    factory
        && call.receiver.is_some_and(|r| {
            r.kind() == tx0_java::kind::NAME_REF
                && matches!(r.text(), b"IntStream" | b"LongStream" | b"Stream")
        })
}

impl Rule for UnusedStream {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(expr) = stmt.first_child().filter(|e| e.kind() == METHOD_CALL) else { continue };
            let Some(call) = Call::of(expr) else { continue };
            if !INTERMEDIATE.iter().any(|m| call.named(m)) || !from_stream(expr) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(expr, format!("the stream ends in `{name}`, so nothing runs"))
                .note(
                    "streams run only when a terminal operation such as `forEach` or `collect` consumes them",
                )
                .emit();
        }
    }
}

/// Whether a chain of calls goes back, through intermediate operations only, to a call
/// that creates a stream.
fn from_stream(expr: SyntaxNode<'_>) -> bool {
    let mut node = expr;
    for _ in 0..64 {
        let Some(call) = Call::of(unparen(node)) else { return false };
        if node != expr && is_source(call) {
            return true;
        }
        if !INTERMEDIATE.iter().any(|m| call.named(m)) {
            return false;
        }
        let Some(receiver) = call.receiver else { return false };
        node = receiver;
    }
    false
}
