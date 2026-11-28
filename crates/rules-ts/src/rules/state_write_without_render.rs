use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{ASSIGN_EXPR, CLASS_BODY, CONSTRUCTOR, EXTENDS_CLAUSE, THIS_EXPR};

use super::info;
use crate::syntax::{member, recovered, unparen};

/// `this.state.count = 1` in a React class component: changing the state object directly
/// does not schedule a render, so the screen shows the old value, and a later `setState`
/// may overwrite the change. `this.setState({ count: 1 })` updates and renders.
///
/// Reported are assignments to `this.state` or to a member of it, outside the constructor,
/// in classes whose base class has `Component` in its name, as `Component`,
/// `PureComponent` and `React.Component` do.
pub(crate) struct StateWriteWithoutRender(RuleInfo);

impl StateWriteWithoutRender {
    pub(crate) fn new() -> Self {
        Self(info(
            "state-write-without-render",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a class component writes `this.state` outside the constructor, which does not render",
        ))
    }
}

impl Default for StateWriteWithoutRender {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether an expression is `this.state` or reads a member of it.
fn state_target(expr: SyntaxNode<'_>) -> bool {
    let mut node = unparen(expr);
    loop {
        match member(node) {
            Some((object, "state")) if unparen(object).kind() == THIS_EXPR => return true,
            Some((object, _)) => node = unparen(object),
            None if node.kind() == tx0_ts::kind::INDEX_EXPR => match node.first_child() {
                Some(object) => node = unparen(object),
                None => return false,
            },
            None => return false,
        }
    }
}

impl Rule for StateWriteWithoutRender {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR]).text(&["this.state"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("this.state") {
            return;
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(target) = assign.first_child() else { continue };
            if !state_target(target) {
                continue;
            }
            let Some(class_body) = crate::syntax::this_class_body(assign) else { continue };
            let derived = class_body.parent().and_then(|c| c.child(EXTENDS_CLAUSE)).is_some_and(|e| {
                let text = String::from_utf8_lossy(e.text());
                text.contains("Component")
            });
            let method = assign.ancestors().find(|a| a.parent() == Some(class_body));
            let in_constructor = method.is_some_and(|m| m.kind() == CONSTRUCTOR);
            if !derived || in_constructor || class_body.kind() != CLASS_BODY || recovered(assign) {
                continue;
            }
            cx.report(assign, "assigning to `this.state` does not render; use `this.setState`").emit();
        }
    }
}
