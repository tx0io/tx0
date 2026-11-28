use tx0_php::kind::*;
use tx0_rule::Context;

use crate::classes::classes;
use crate::syntax::{method_name, plain_name, variable_name};

rule! {
    /// `$this->save()` or `self::save()` in a class that has no method `save`: the call
    /// fails with an `Error` when it runs, and is usually a typo or a method that was
    /// renamed. Only classes whose members are all in the file are checked: no parent
    /// class, no traits, no `__call`, not abstract, not a trait, and not extended by
    /// another class in the file. A class that lacks three or more of the methods it
    /// calls is taken for a base class whose subclasses provide them.
    UndefinedMethodOnThis,
    "undefined-method-on-this",
    Default,
    Error,
    ["bug"],
    "a method is called on the own class that it does not declare",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("$this->") && !cx.text().contains("self::") && !cx.text().contains("static::") {
        return;
    }
    let classes = classes(cx);
    if classes.all.is_empty() {
        return;
    }
    let mut found = Vec::new();
    for call in cx.nodes_of(METHOD_CALL).chain(cx.nodes_of(STATIC_CALL)) {
        let Some(receiver) = call.first_child() else { continue };
        let own = if call.kind() == METHOD_CALL {
            variable_name(receiver) == Some("this")
        } else {
            plain_name(receiver).is_some_and(|n| n == "self" || n == "static")
        };
        if !own {
            continue;
        }
        let Some(name) = method_name(call) else { continue };
        if crate::classes::rebindable(call) {
            continue;
        }
        let Some(class) = classes.around(call) else { continue };
        if !matches!(class.kind, CLASS_DECL | ENUM_DECL | ANON_CLASS) || class.is_abstract || !class.closed()
        {
            continue;
        }
        if !class.implements.is_empty() && class.kind == ENUM_DECL {
            continue;
        }
        // Enums have `cases`, `from` and `tryFrom` without declaring them.
        if class.kind == ENUM_DECL && matches!(name.as_str(), "cases" | "from" | "tryfrom") {
            continue;
        }
        if class.method(&name).is_none() {
            found.push((call, name, class.node));
        }
    }
    // A class that calls several methods it lacks is a base class whose subclasses,
    // elsewhere, provide them.
    let missing = |class| {
        let mut names: Vec<&String> =
            found.iter().filter(|(_, _, c)| *c == class).map(|(_, n, _)| n).collect();
        names.sort_unstable();
        names.dedup();
        names.len()
    };
    let found: Vec<_> = found
        .iter()
        .filter(|(_, _, c)| missing(*c) <= 2)
        .map(|(call, name, _)| (*call, name.clone()))
        .collect();
    for (call, name) in found {
        cx.report(call, format!("the class has no method `{name}`")).emit();
    }
}
