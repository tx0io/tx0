use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{AND_KW, BINARY_EXPR, CALL_EXPR, KEYWORD_ARG, OR_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::{arguments, builtin_callee};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `isinstance(value, list or tuple)` evaluates `list or tuple` first, which is `list`, so
/// a tuple fails the check. `and` gives the last class instead. A tuple of classes,
/// `isinstance(value, (list, tuple))`, or a union, `list | tuple`, checks against each.
///
/// Reported is a second argument of the builtins `isinstance` and `issubclass` that is an
/// `or` or `and` of two expressions.
pub(crate) struct IsinstanceJoinedTypes(RuleInfo);

impl IsinstanceJoinedTypes {
    pub(crate) fn new() -> Self {
        Self(info(
            "isinstance-joined-types",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "the classes given to `isinstance` or `issubclass` are joined with `or` or `and`, so one class is checked",
        ))
    }
}

impl Default for IsinstanceJoinedTypes {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IsinstanceJoinedTypes {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["instance(", "subclass("])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let args = arguments(call);
            let [_, classes] = args.as_slice() else { continue };
            if classes.kind() == KEYWORD_ARG {
                continue;
            }
            let classes = unparen(*classes);
            if classes.kind() != BINARY_EXPR {
                continue;
            }
            let operator = if classes.child_token(OR_KW).is_some() {
                "or"
            } else if classes.child_token(AND_KW).is_some() {
                "and"
            } else {
                continue;
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(function) =
                builtin_callee(scopes, call).filter(|f| ["isinstance", "issubclass"].contains(f))
            else {
                continue;
            };
            let text = cx.one_line(classes);
            let which = if operator == "or" { "the first" } else { "the last" };
            cx.report(
                classes,
                format!("`{text}` is one class, {which} of them, so `{function}` checks only that one"),
            )
            .note("give the classes as a tuple or join them with `|` to check against each")
            .emit();
        }
    }
}
