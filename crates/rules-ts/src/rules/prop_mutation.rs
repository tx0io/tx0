use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ASSIGN_EXPR, NAME, PARAM, PARAM_LIST, THIS_EXPR};

use super::{info, vue};
use crate::syntax::{member, operation, unparen};

/// Props flow from parent to child. A child that assigns to a prop changes only its local
/// copy, which Vue replaces with the parent's value on the next render, and Vue warns
/// about it. Local state initialized from the prop, or an event to the parent, does what
/// was meant.
///
/// Reported are assignments to `this.name` in the options of a component that declares
/// the prop `name`, and assignments to a property of the first parameter of `setup`.
pub(crate) struct PropMutation(RuleInfo);

impl PropMutation {
    pub(crate) fn new() -> Self {
        Self(info(
            "prop-mutation",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a Vue component assigns to one of its own props, which the parent overwrites on its next render",
        ))
    }
}

impl Default for PropMutation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PropMutation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for options in vue::components(cx) {
            let props = vue::prop_names(options);
            let setup_param = vue::member(options, "setup")
                .and_then(vue::value)
                .and_then(|f| f.child(PARAM_LIST))
                .and_then(|l| l.children().find(|p| p.kind() == PARAM))
                .and_then(|p| p.child(NAME))
                .map(|n| n.text().to_vec());
            for assign in options.descendants().filter(|n| n.kind() == ASSIGN_EXPR) {
                let Some(op) = operation(assign) else { continue };
                let Some((object, name)) = member(op.left) else { continue };
                let object = unparen(object);
                let this_prop = object.kind() == THIS_EXPR && props.iter().any(|p| p == name);
                let setup_prop = setup_param
                    .as_deref()
                    .is_some_and(|p| object.kind() == tx0_ts::kind::NAME_REF && object.text() == p);
                if this_prop || setup_prop {
                    cx.report(
                        op.left,
                        format!("the prop `{name}` is assigned in the child, which the parent overwrites"),
                    )
                    .emit();
                }
            }
        }
    }
}
