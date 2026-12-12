use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ARG_LIST, ATTRIBUTE_EXPR, CALL_EXPR, DECORATOR, DICT_COMP, DICT_EXPR, EQ, IDENT, LIST_COMP, LIST_EXPR,
    PARAM, SET_COMP, SET_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use crate::api::imports_from;
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `def add(item, items=[])`: a default value is made once, when the function is defined,
/// and every call that leaves the parameter out gets the same object. Changes one call
/// makes to a list, dict or set default are seen by all later calls.
///
/// Reported are list, dict and set displays and comprehensions, and calls of the builtins
/// `list`, `dict`, `set` and `bytearray`. This rule is in the recommended tier because a
/// shared default is sometimes used on purpose, as a cache. Stubs are not checked, since
/// their defaults only document those of the code they describe, and neither are the
/// parameters of `FastAPI` endpoints, as `@app.get(...)` or `@router.post(...)`: `FastAPI` makes
/// a copy of each default for every request.
pub(crate) struct MutableDefaultArgument(RuleInfo);

impl MutableDefaultArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutable-default-argument",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a parameter's default is a list, dict or set shared by all calls",
        ))
    }
}

impl Default for MutableDefaultArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MutableDefaultArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PARAM])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().rsplit_once('.').is_some_and(|(_, extension)| extension == "pyi") {
            return;
        }
        let mut scopes = None;
        let mut fastapi = None;
        for param in cx.nodes_of(PARAM) {
            let mut after_eq =
                param.elements().skip_while(|e| !matches!(e, Element::Token(t) if t.kind() == EQ)).skip(1);
            let Some(default) = after_eq.next().and_then(Element::into_node) else { continue };
            let value = unparen(default);
            let kind = value.kind();
            let mutable = [LIST_EXPR, DICT_EXPR, SET_EXPR, LIST_COMP, DICT_COMP, SET_COMP].contains(&kind)
                || (kind == CALL_EXPR
                    // Only a callee spelled like one of the builtins can name it.
                    && value
                        .first_child()
                        .is_some_and(|c| matches!(c.text(), b"list" | b"dict" | b"set" | b"bytearray"))
                    && {
                    let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                    builtin_call(scopes, value)
                });
            if !mutable {
                continue;
            }
            if *fastapi.get_or_insert_with(|| imports_from(cx, "fastapi")) && endpoint(param) {
                continue;
            }
            let name = param
                .child_token(IDENT)
                .map_or(String::new(), |t| String::from_utf8_lossy(t.text()).into_owned());
            let text = cx.one_line(default);
            cx.report(
                default,
                format!(
                    "the default `{text}` is made once and shared by every call that leaves out `{name}`"
                ),
            )
            .note("use `None` as the default and make a new value in the function")
            .emit();
        }
    }
}

/// Whether a call makes a new list, dict, set or bytearray from the builtin of that name.
fn builtin_call(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> bool {
    let Some(callee) = call.first_child() else { return false };
    call.child(ARG_LIST).is_some()
        && matches!(scopes.builtin(callee), Some("list" | "dict" | "set" | "bytearray"))
}

/// Whether a parameter belongs to a function decorated as a route, as `@app.get("/")` or
/// `@router.api_route(...)`.
fn endpoint(param: SyntaxNode<'_>) -> bool {
    let Some(function) = param.parent().and_then(SyntaxNode::parent) else { return false };
    function.children().filter(|d| d.kind() == DECORATOR).any(|decorator| {
        decorator
            .first_child()
            .filter(|c| c.kind() == CALL_EXPR)
            .and_then(SyntaxNode::first_child)
            .filter(|c| c.kind() == ATTRIBUTE_EXPR)
            .and_then(|c| c.child_token(IDENT))
            .is_some_and(|m| {
                matches!(
                    m.text(),
                    b"get"
                        | b"post"
                        | b"put"
                        | b"patch"
                        | b"delete"
                        | b"head"
                        | b"options"
                        | b"trace"
                        | b"api_route"
                        | b"websocket"
                )
            })
    })
}
