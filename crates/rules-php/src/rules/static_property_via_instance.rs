use tx0_php::kind::*;
use tx0_rule::Context;

use crate::classes::classes;
use crate::syntax::variable_name;

rule! {
    /// `$this->count` where `count` is declared `static`: a static property belongs to the
    /// class, so `$this->count` names a different, undeclared property, and PHP notices
    /// the misuse. `self::$count` or `static::$count` reaches the static one.
    StaticPropertyViaInstance,
    "static-property-via-instance",
    Default,
    Error,
    ["bug"],
    "a static property is accessed through `$this->`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("static") || !cx.text().contains("$this->") {
        return;
    }
    let classes = classes(cx);
    let mut found = Vec::new();
    for fetch in cx.nodes_of(PROPERTY_FETCH) {
        if fetch.first_child().and_then(variable_name) != Some("this") {
            continue;
        }
        let Some(member) = fetch.child_tokens().filter(|t| t.kind() == IDENT).last() else { continue };
        let name = String::from_utf8_lossy(member.text()).into_owned();
        if crate::classes::rebindable(fetch) {
            continue;
        }
        let Some(class) = classes.around(fetch) else { continue };
        if class.property(&name).is_some_and(|p| p.is_static) {
            found.push((fetch, name));
        }
    }
    for (fetch, name) in found {
        cx.report(fetch, format!("`{name}` is static; `$this->{name}` is another property"))
            .note(format!("write `self::${name}` or `static::${name}`"))
            .emit();
    }
}
