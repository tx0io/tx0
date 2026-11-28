//! What rules about web frameworks share: the functions that Flask and `FastAPI` register as
//! routes, found by their decorators in files that import the framework.

use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR, DECORATOR, FUNCTION_DEF, IDENT};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::api::imports_from;

/// The web framework a route belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Framework {
    Flask,
    FastApi,
}

/// A function registered as a route by a decorator such as `@app.route("/x")` or
/// `@router.get("/x")`.
pub(crate) struct Route<'a> {
    pub(crate) def: SyntaxNode<'a>,
    /// The call of the decorator, such as `app.get("/x", status_code=204)`.
    pub(crate) call: SyntaxNode<'a>,
    /// The method of the decorator: `route`, `get`, `post` and so on.
    pub(crate) method: &'a [u8],
    pub(crate) framework: Framework,
}

/// The decorator methods that register a route.
fn registers(framework: Framework, method: &[u8]) -> bool {
    match framework {
        Framework::Flask => matches!(method, b"route" | b"get" | b"post" | b"put" | b"delete" | b"patch"),
        Framework::FastApi => matches!(
            method,
            b"get" | b"post" | b"put" | b"delete" | b"patch" | b"options" | b"head" | b"api_route" | b"route"
        ),
    }
}

/// The frameworks a file imports.
pub(crate) fn frameworks(cx: &Context<'_>) -> Vec<Framework> {
    let mut found = Vec::new();
    if imports_from(cx, "flask") {
        found.push(Framework::Flask);
    }
    if imports_from(cx, "fastapi") {
        found.push(Framework::FastApi);
    }
    found
}

/// The route registrations of a file, for the frameworks it imports.
pub(crate) fn routes<'a>(cx: &Context<'a>) -> Vec<Route<'a>> {
    let frameworks = frameworks(cx);
    let mut found = Vec::new();
    if frameworks.is_empty() {
        return found;
    }
    for def in cx.nodes_of(FUNCTION_DEF) {
        for decorator in def.children().filter(|c| c.kind() == DECORATOR) {
            let Some((call, method)) = route_call(decorator) else { continue };
            if let Some(&framework) = frameworks.iter().find(|f| registers(**f, method)) {
                found.push(Route { def, call, method, framework });
            }
        }
    }
    found
}

/// The call and method name of a decorator of the form `@receiver.method(...)`.
pub(crate) fn route_call(decorator: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, &[u8])> {
    let call = decorator.first_child().filter(|c| c.kind() == CALL_EXPR)?;
    let callee = call.first_child().filter(|c| c.kind() == ATTRIBUTE_EXPR)?;
    Some((call, callee.child_token(IDENT)?.text()))
}

/// Whether a decorator registers a route for one of the frameworks.
pub(crate) fn is_route(decorator: SyntaxNode<'_>, frameworks: &[Framework]) -> bool {
    route_call(decorator).is_some_and(|(_, method)| frameworks.iter().any(|f| registers(*f, method)))
}
