use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::has_modifier;

rule! {
    /// A magic method that PHP cannot call as declared: `__get` and the other member
    /// hooks must be public and not static, `__callStatic` must be static, `__construct`
    /// cannot be static, `__destruct` and `__clone` take no parameters, and `__get`,
    /// `__set`, `__isset`, `__unset`, `__call` and `__callStatic` take a fixed number of
    /// them. PHP stops with a compile error or warns, and the method does not work as a
    /// hook.
    MagicMethodSignature,
    "magic-method-signature",
    Default,
    Error,
    ["bug"],
    "a magic method is declared with a signature PHP does not accept",
}

/// What is wrong with a magic method, if anything.
fn problem(name: &str, is_static: bool, public: bool, params: usize) -> Option<String> {
    let hooks = ["__get", "__set", "__isset", "__unset", "__call", "__tostring", "__invoke", "__debuginfo"];
    let arity = match name {
        "__get" | "__isset" | "__unset" => Some(1),
        "__set" | "__call" | "__callstatic" => Some(2),
        "__destruct" | "__clone" | "__tostring" | "__debuginfo" | "__serialize" | "__sleep" | "__wakeup" => {
            Some(0)
        }
        _ => None,
    };
    if hooks.contains(&name) && is_static {
        return Some(format!("`{name}` cannot be static"));
    }
    if (hooks.contains(&name) || name == "__callstatic") && !public {
        return Some(format!("`{name}` must be public"));
    }
    if name == "__callstatic" && !is_static {
        return Some("`__callStatic` must be static".to_owned());
    }
    if matches!(name, "__construct" | "__destruct" | "__clone") && is_static {
        return Some(format!("`{name}` cannot be static"));
    }
    if let Some(n) = arity
        && n != params
    {
        let plural = if n == 1 { "" } else { "s" };
        return Some(format!("`{name}` takes {n} parameter{plural}, not {params}"));
    }
    None
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("function __") {
        return;
    }
    let mut found = Vec::new();
    for method in cx.nodes_of(METHOD_DECL) {
        let Some(name) = method.child(NAME) else { continue };
        let lower = String::from_utf8_lossy(name.text()).to_ascii_lowercase();
        if !lower.starts_with("__") {
            continue;
        }
        let params =
            method.child(PARAM_LIST).map_or(0, |l| l.children().filter(|p| p.kind() == PARAM).count());
        let public = !has_modifier(method, PRIVATE_KW) && !has_modifier(method, PROTECTED_KW);
        if let Some(problem) = problem(&lower, has_modifier(method, STATIC_KW), public, params) {
            found.push((name, problem));
        }
    }
    for (name, problem) in found {
        cx.report(name, problem).emit();
    }
}
