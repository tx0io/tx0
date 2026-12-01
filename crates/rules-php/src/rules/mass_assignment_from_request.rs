use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, call_args, method_calls, method_name, unparen, variable_name};

rule! {
    /// `User::create($request->all())`, `$user->forceFill($request->except('_token'))` or
    /// `$post->update($_POST)`: every field the request sends is written to the model, including ones the form never had, such as
    /// `is_admin` or `user_id`. Pass the validated or named fields, as
    /// `$request->validated()` or `$request->only([...])`.
    MassAssignmentFromRequest,
    "mass-assignment-from-request",
    Recommended,
    Warning,
    ["security", "cwe-915"],
    "all request fields are written to a model at once",
}

/// Whether `expr` is all of the request: `$request->all()`, `request()->all()`,
/// `$request->input()` without a key, `$request->except(...)`, which leaves out only the
/// fields it names, or `$_POST` and `$_REQUEST` themselves.
fn whole_request(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if variable_name(expr).is_some_and(|v| matches!(v, "_POST" | "_REQUEST" | "_GET")) {
        return true;
    }
    if expr.kind() != METHOD_CALL {
        return false;
    }
    let Some(name) = method_name(expr) else { return false };
    let whole = match name.as_str() {
        "all" | "input" | "post" => call_args(expr).next().is_none(),
        "except" => true,
        _ => false,
    };
    if !whole {
        return false;
    }
    let receiver = expr.first_child();
    receiver.and_then(variable_name).is_some_and(|v| v == "request")
        || receiver.and_then(Call::of).is_some_and(|c| c.name() == "request")
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("all()") && !cx.text_has("except(") && !cx.text_has("$_POST") && !cx.text_has("$_REQUEST")
    {
        return;
    }
    let found: Vec<_> = method_calls(cx)
        .filter(|(_, name)| {
            matches!(
                name.as_str(),
                "create"
                    | "fill"
                    | "update"
                    | "forcefill"
                    | "forcecreate"
                    | "firstorcreate"
                    | "updateorcreate"
                    | "insert"
                    | "make"
            )
        })
        .filter_map(|(call, name)| {
            let args: Vec<_> = call_args(call).collect();
            args.iter().copied().find(|a| whole_request(*a)).map(|a| (call, a, name))
        })
        .collect();
    for (call, arg, name) in found {
        cx.report(arg, format!("`{name}` receives every field of the request"))
            .label(call, "the model is written here")
            .note("pass the validated fields, as `$request->validated()` or `$request->only([...])`")
            .emit();
    }
}
