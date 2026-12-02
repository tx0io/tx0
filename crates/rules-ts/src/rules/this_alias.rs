use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};
use tx0_ts::kind::{ASSIGN_EXPR, DECLARATOR, NAME, NAME_REF, THIS_EXPR};

use super::info;
use crate::syntax::{operation, recovered, unparen};

/// `const self = this;`: copying `this` into a variable was the way to reach it from a
/// nested `function`. Arrow functions keep the `this` of the code around them, so the copy
/// is no longer needed, and it hides from readers and tools what the variable stands for.
///
/// Destructuring `this`, as `const { a, b } = this`, is left alone.
///
/// Not reported in a JavaScript file whose `package.json` names an older Node in
/// `engines.node`: arrow functions are counted from Node 6.
pub(crate) struct ThisAlias(RuleInfo);

impl ThisAlias {
    pub(crate) fn new() -> Self {
        Self(info("this-alias", Tier::All, Level::Warning, &["style"], "`this` is copied into a variable"))
    }
}

impl Default for ThisAlias {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThisAlias {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PACKAGE)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECLARATOR, ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::syntax_before(cx, (6, 0)) {
            return;
        }
        for declarator in cx.nodes_of(DECLARATOR) {
            let named = declarator.first_child().is_some_and(|n| n.kind() == NAME);
            let this = declarator.children().last().map(unparen).is_some_and(|v| v.kind() == THIS_EXPR);
            if named && this && !recovered(declarator) {
                cx.report(
                    declarator,
                    "this copies `this` into a variable; an arrow function keeps `this` instead",
                )
                .emit();
            }
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|o| o.operator == "=") else { continue };
            if op.left.kind() == NAME_REF && unparen(op.right).kind() == THIS_EXPR && !recovered(assign) {
                cx.report(
                    assign,
                    "this copies `this` into a variable; an arrow function keeps `this` instead",
                )
                .emit();
            }
        }
    }
}
