use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CLASS_BODY, EXPORT_ASSIGNMENT, EXPORT_DECL, IMPORT_DECL, THIS_EXPR};

use super::info;

/// In an ES module, `this` outside functions is `undefined`, unlike in scripts and
/// `CommonJS` modules, where it is the global object or `exports`. Code that reads
/// `this.something` there throws.
///
/// Reported are uses of `this` outside any function, class or object member, in files with
/// `import` or `export` declarations, unless `this?.` guards against `undefined`.
pub(crate) struct TopLevelThis(RuleInfo);

impl TopLevelThis {
    pub(crate) fn new() -> Self {
        Self(info(
            "top-level-this",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`this` is used at the top level of an ES module, where it is `undefined`",
        ))
    }
}

impl Default for TopLevelThis {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TopLevelThis {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("this") {
            return;
        }
        let module = cx.nodes_of(IMPORT_DECL).next().is_some()
            || cx.nodes_of(EXPORT_DECL).next().is_some()
            || cx.nodes_of(EXPORT_ASSIGNMENT).next().is_some()
            || cx.tree().root().children().any(|c| c.child_token(tx0_ts::kind::EXPORT_KW).is_some());
        if !module {
            return;
        }
        for this in cx.nodes_of(THIS_EXPR) {
            let guarded = this.parent().is_some_and(|p| {
                p.first_child() == Some(this) && p.child_token(tx0_ts::kind::QUESTION_DOT).is_some()
            });
            let inside = guarded
                || this.ancestors().any(|a| {
                    (crate::syntax::FUNCTIONS.contains(&a.kind()) && a.kind() != tx0_ts::kind::ARROW_FUNCTION)
                        || a.kind() == CLASS_BODY
                        || a.kind() == tx0_ts::kind::DECORATOR
                });
            if !inside && !crate::syntax::recovered(this) {
                cx.report(this, "`this` is `undefined` at the top level of a module").emit();
            }
        }
    }
}
