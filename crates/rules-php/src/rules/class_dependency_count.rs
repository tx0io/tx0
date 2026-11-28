use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{CLASSES, declared_name, plain_name};

rule! {
    /// A class that uses more other classes than the maximum, 20 by default: in `new`,
    /// static calls, `instanceof`, `catch` and type declarations. A class that depends on
    /// that many others changes whenever one of them does and is hard to test on its own.
    /// The maximum is the parameter `max`.
    ClassDependencyCount,
    "class-dependency-count",
    Strict,
    ["maintainability"],
    "a class depends on more classes than the configured maximum",
    params: [("max", 20, "the most other classes a class may use")],
}

const BUILT_IN: [&str; 16] = [
    "self", "static", "parent", "array", "callable", "int", "float", "string", "bool", "void", "mixed",
    "null", "false", "true", "iterable", "object",
];

fn check(cx: &mut Context<'_>) {
    let max = cx.integer("max");
    let mut found = Vec::new();
    for kind in CLASSES {
        for class in cx.nodes_of(kind) {
            let mut names: Vec<String> = class
                .descendants()
                .filter_map(|d| match d.kind() {
                    NAMED_TYPE => {
                        Some(String::from_utf8_lossy(d.text()).trim_start_matches('\\').to_ascii_lowercase())
                    }
                    NAME_EXPR => {
                        let parent = d.parent()?;
                        let used_as_class = matches!(
                            parent.kind(),
                            NEW_EXPR | STATIC_CALL | CLASS_CONST | STATIC_PROPERTY | INSTANCEOF_EXPR
                        ) && parent.first_child() == Some(d)
                            || parent.kind() == INSTANCEOF_EXPR;
                        used_as_class.then(|| plain_name(d)).flatten()
                    }
                    _ => None,
                })
                .filter(|n| !BUILT_IN.contains(&n.as_str()))
                .collect();
            names.sort_unstable();
            names.dedup();
            if i64::try_from(names.len()).unwrap_or(i64::MAX) > max {
                found.push((declared_name(class).unwrap_or(class), names.len()));
            }
        }
    }
    for (at, count) in found {
        cx.report(at, format!("this class uses {count} other classes, more than {max}"))
            .note("split it, or hide groups of dependencies behind one object")
            .emit();
    }
}
