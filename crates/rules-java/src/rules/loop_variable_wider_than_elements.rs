use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_TYPE, FOREACH_STMT, LOCAL_VAR_DECL, TYPE_ARGS};

use crate::scope::Scopes;
use crate::syntax::unparen;

/// `for (Object item : names)` over a `List<String>` throws away the element type, so the
/// body needs casts or loses the methods of `String`.
///
/// Reported is a loop variable of type `Object` over a variable declared with one type
/// argument other than `Object` and wildcards.
pub(crate) struct LoopVariableWiderThanElements(RuleInfo);

impl LoopVariableWiderThanElements {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-variable-wider-than-elements",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `for` loop declares its variable as `Object` though the collection it walks has a more specific element type",
        ))
    }
}

impl Default for LoopVariableWiderThanElements {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopVariableWiderThanElements {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOREACH_STMT) {
            let Some(local) = stmt.child(LOCAL_VAR_DECL) else { continue };
            let Some(ty) = local.child(CLASS_TYPE).filter(|t| t.text() == b"Object") else { continue };
            let Some(iterable) = stmt.children().nth(1).map(unparen) else { continue };
            let Some(declared) =
                scopes.variable_of(iterable).and_then(|v| v.ty).filter(|t| t.kind() == CLASS_TYPE)
            else {
                continue;
            };
            let Some(args) = declared.children().filter(|c| c.kind() == TYPE_ARGS).last() else { continue };
            let mut items = args.children();
            if let (Some(element), None) = (items.next(), items.next())
                && element.kind() == CLASS_TYPE
                && element.text() != b"Object"
            {
                found.push(ty);
            }
        }
        for ty in found {
            cx.report(ty, "the elements have a more specific type than `Object`").emit();
        }
    }
}
