use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{method_name, plain_name, variable_name};

rule! {
    /// `protected $guarded = [];` on an Eloquent model, or `Model::unguard()`: every
    /// attribute becomes mass assignable, so a `create($request->all())` anywhere lets a
    /// request set columns such as `is_admin` or `team_id`. List the assignable
    /// attributes in `$fillable` instead.
    ModelUnguarded,
    "model-unguarded",
    Recommended,
    Warning,
    ["security", "cwe-915"],
    "mass assignment protection of a model is turned off",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("guarded") && !cx.text().contains("unguard") {
        return;
    }
    let mut found = Vec::new();
    for item in cx.nodes_of(PROPERTY_ITEM) {
        if item.child(VARIABLE).and_then(variable_name) != Some("guarded") {
            continue;
        }
        let empty =
            item.children().nth(1).is_some_and(|v| v.kind() == ARRAY_EXPR && v.children().next().is_none());
        if empty {
            found.push(item);
        }
    }
    for call in cx.nodes_of(STATIC_CALL) {
        let model = call
            .first_child()
            .and_then(plain_name)
            .is_some_and(|n| n == "model" || n.ends_with("\\model") || n == "eloquent");
        if model && method_name(call).as_deref() == Some("unguard") {
            found.push(call);
        }
    }
    for node in found {
        cx.report(node, "every attribute of the model can be mass assigned")
            .note("list the assignable attributes in `$fillable`")
            .emit();
    }
}
