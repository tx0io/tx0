use tx0_php::kind::*;
use tx0_rule::Context;

use crate::classes::classes;
use crate::syntax::variable_name;

rule! {
    /// `$this->total = 0` in a class that declares no property `total`: the assignment
    /// creates a property on the fly. That is often a typo of a declared name, and PHP 8.2
    /// deprecates it for classes without `#[AllowDynamicProperties]`. Only classes whose
    /// members are all in the file are checked: no parent class, no traits, no `__set`.
    DynamicPropertyCreation,
    "dynamic-property-creation",
    Recommended,
    Warning,
    ["bug"],
    "a property that the class does not declare is assigned on `$this`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("$this->") {
        return;
    }
    let classes = classes(cx);
    let mut seen: Vec<(tx0_syntax::NodeId, String)> = Vec::new();
    let mut found = Vec::new();
    for assign in cx.nodes_of(ASSIGN_EXPR) {
        let Some(target) = assign.first_child().filter(|t| t.kind() == PROPERTY_FETCH) else { continue };
        if target.first_child().and_then(variable_name) != Some("this") {
            continue;
        }
        let Some(member) = target.child_tokens().filter(|t| t.kind() == IDENT).last() else { continue };
        let name = String::from_utf8_lossy(member.text()).into_owned();
        if crate::classes::rebindable(assign) {
            continue;
        }
        let Some(class) = classes.around(assign) else { continue };
        if !matches!(class.kind, CLASS_DECL | ANON_CLASS)
            || !class.closed()
            || class.property(&name).is_some()
        {
            continue;
        }
        let class_node = cx.tree().node(class.node);
        let allows = class_node
            .children()
            .filter(|c| c.kind() == ATTRIBUTE_LIST)
            .any(|a| String::from_utf8_lossy(a.text()).contains("AllowDynamicProperties"));
        if allows || seen.contains(&(class.node, name.clone())) {
            continue;
        }
        seen.push((class.node, name.clone()));
        found.push((target, name));
    }
    for (target, name) in found {
        cx.report(target, format!("the class declares no property `{name}`"))
            .note("declare the property; creating properties on the fly is deprecated since PHP 8.2")
            .emit();
    }
}
