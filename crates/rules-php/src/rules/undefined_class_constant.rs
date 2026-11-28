use tx0_php::kind::*;
use tx0_rule::Context;

use crate::classes::classes;
use crate::syntax::plain_name;

rule! {
    /// `self::LIMIT` in a class that declares no constant `LIMIT`: the access fails with
    /// an `Error` when it runs. Only classes without a parent class, interfaces and
    /// traits are checked, since those can provide constants too, and `static::` only in
    /// final classes, since a subclass can declare the constant.
    UndefinedClassConstant,
    "undefined-class-constant",
    Default,
    Error,
    ["bug"],
    "a constant of the own class is used that the class does not declare",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("self::") && !cx.text().contains("static::") {
        return;
    }
    let classes = classes(cx);
    let mut found = Vec::new();
    for access in cx.nodes_of(CLASS_CONST) {
        let Some(scope) = access.first_child().and_then(plain_name) else { continue };
        if scope != "self" && scope != "static" {
            continue;
        }
        let Some(token) = access.child_tokens().last() else { continue };
        if token.kind() == CLASS_KW {
            continue;
        }
        let name = String::from_utf8_lossy(token.text()).into_owned();
        let Some(class) = classes.around(access) else { continue };
        // `static::` can name a constant that a subclass declares.
        if scope == "static"
            && !crate::syntax::has_modifier(cx.tree().node(class.node), FINAL_KW)
            && class.kind == CLASS_DECL
        {
            continue;
        }
        if class.extends || class.uses_traits || !class.implements.is_empty() || class.kind == TRAIT_DECL {
            continue;
        }
        if !class.constants.iter().any(|c| *c == name) {
            found.push((access, name));
        }
    }
    for (access, name) in found {
        cx.report(access, format!("the class has no constant `{name}`")).emit();
    }
}
