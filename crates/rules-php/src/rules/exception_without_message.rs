use tx0_php::kind::{ARG_LIST, NEW_EXPR, THROW_EXPR};
use tx0_rule::Context;

use crate::syntax::plain_name;

rule! {
    /// `throw new RuntimeException()`: without a message, the log says which class failed
    /// but not what went wrong or with which value. Exceptions of the application whose
    /// class name says it all are left alone; the classes of PHP and its SPL are checked.
    ExceptionWithoutMessage,
    "exception-without-message",
    Strict,
    Note,
    ["smell"],
    "a built-in exception is thrown without a message",
}

const BUILT_IN: [&str; 14] = [
    "exception",
    "error",
    "runtimeexception",
    "logicexception",
    "invalidargumentexception",
    "domainexception",
    "lengthexception",
    "outofrangeexception",
    "outofboundsexception",
    "rangeexception",
    "overflowexception",
    "underflowexception",
    "unexpectedvalueexception",
    "badmethodcallexception",
];

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("throw new") {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(THROW_EXPR)
        .filter_map(|t| t.first_child().filter(|n| n.kind() == NEW_EXPR))
        .filter(|n| n.first_child().and_then(plain_name).is_some_and(|c| BUILT_IN.contains(&c.as_str())))
        .filter(|n| n.child(ARG_LIST).is_none_or(|a| a.children().next().is_none()))
        .collect();
    for new in found {
        cx.report(new, "this exception has no message")
            .note("say what went wrong and with which value")
            .emit();
    }
}
