use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{ARG_LIST, CLASS_BODY, CLASS_TYPE, NEW_EXPR, TYPE_ARGS};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::recovered;
use crate::types::{Type, declared_type};

/// `new Integer(42)` and the other constructors of the boxes are deprecated for removal:
/// they make a new object every time, where `Integer.valueOf(42)` can return a shared one.
///
/// The fix calls `valueOf` instead. Code that compares the results by reference, or locks
/// on them, could notice the shared objects, so the fix is offered as unsafe.
pub(crate) struct BoxingConstructor(RuleInfo);

impl BoxingConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "boxing-constructor",
            Tier::Recommended,
            Level::Warning,
            &["deprecated", "performance"],
            "a box is created with its deprecated constructor",
        ))
    }
}

impl Default for BoxingConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoxingConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(NEW_EXPR) {
            if expr.child(CLASS_BODY).is_some()
                || expr.child(TYPE_ARGS).is_some()
                || expr.first_child().is_some_and(|c| c.kind() != CLASS_TYPE)
            {
                continue;
            }
            let Some(ty) = expr.child(CLASS_TYPE) else { continue };
            let Some(Type::Class(qualified)) = declared_type(&scopes, ty).filter(|t| t.is_boxed()) else {
                continue;
            };
            let Some(args) = expr.child(ARG_LIST) else { continue };
            if args.children().count() != 1 || recovered(expr) {
                continue;
            }
            let simple = qualified.rsplit('.').next().unwrap_or(qualified);
            let written = cx.text_of(ty).to_owned();
            let start = expr.text_range().start;
            let edit = Edit {
                span: Span::new(start, args.text_range().start),
                replacement: format!("{written}.valueOf"),
            };
            cx.report(expr, format!("`new {simple}` is deprecated for removal"))
                .note(format!("`{simple}.valueOf` returns a cached object where it can"))
                .fix(Applicability::Unsafe, format!("call `{simple}.valueOf`"), vec![edit])
                .emit();
        }
    }
}
