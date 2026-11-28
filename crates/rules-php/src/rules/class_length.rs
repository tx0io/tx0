use tx0_rule::Context;

use super::metrics::code_lines;
use crate::syntax::{CLASSES, declared_name};

rule! {
    /// A class with more lines of code than the maximum, 500 by default: long classes
    /// usually mix several responsibilities and are hard to understand as a whole. Lines
    /// that hold only comments or are blank are not counted. The maximum is the parameter
    /// `max`.
    ClassLength,
    "class-length",
    Strict,
    ["maintainability"],
    "a class has more lines of code than the configured maximum",
    params: [("max", 500, "the most lines of code a class may have")],
}

fn check(cx: &mut Context<'_>) {
    let max = cx.integer("max");
    let mut found = Vec::new();
    for kind in CLASSES {
        for class in cx.nodes_of(kind) {
            let lines = code_lines(cx, class);
            if i64::try_from(lines).unwrap_or(i64::MAX) > max {
                found.push((declared_name(class).unwrap_or(class), lines));
            }
        }
    }
    for (at, lines) in found {
        cx.report(at, format!("this class has {lines} lines of code, more than {max}"))
            .note("split it by responsibility")
            .emit();
    }
}
