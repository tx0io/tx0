use tx0_php::kind::*;
use tx0_rule::Context;

use crate::classes::classes;
use crate::syntax::{has_modifier, method_name, plain_name};

rule! {
    /// `self::render()` in a static method, where `render` is a method of the same class
    /// that is not static: there is no object to call it on, and PHP 8 throws an `Error`.
    /// Calls from methods that are not static are fine, since they pass `$this` on.
    InstanceMethodCalledStatically,
    "instance-method-called-statically",
    Default,
    Error,
    ["bug"],
    "a method that is not static is called statically from a static method",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("::") {
        return;
    }
    let classes = classes(cx);
    let mut found = Vec::new();
    for call in cx.nodes_of(STATIC_CALL) {
        let Some(scope) = call.first_child().and_then(plain_name) else { continue };
        let Some(method) = call.ancestors().find(|a| {
            matches!(a.kind(), METHOD_DECL | CLOSURE | ARROW_FN) || crate::syntax::CLASSES.contains(&a.kind())
        }) else {
            continue;
        };
        if method.kind() != METHOD_DECL || !has_modifier(method, STATIC_KW) {
            continue;
        }
        let Some(class) = classes.around(method) else { continue };
        let own = scope == "self"
            || scope == "static"
            || class.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(&scope));
        if !own {
            continue;
        }
        let Some(name) = method_name(call) else { continue };
        let Some(target) = class.method(&name) else { continue };
        if target.is_static {
            continue;
        }
        found.push((call, name));
    }
    for (call, name) in found {
        cx.report(call, format!("`{name}` is not static but is called from a static method"))
            .note("there is no object here; make the method static or call it on an object")
            .emit();
    }
}
