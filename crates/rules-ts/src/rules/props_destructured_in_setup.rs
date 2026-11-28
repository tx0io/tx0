use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, DECLARATOR, NAME, OBJECT_PATTERN, PARAM, PARAM_LIST, VAR_DECL};

use super::{info, vue};
use crate::syntax::unparen;

/// `props` in `setup` is reactive: reading `props.title` always gives the current value.
/// Destructuring copies the values once, so the variables keep the first values when the
/// parent passes new ones. `toRefs(props)` destructures and keeps them reactive.
///
/// Reported are `setup` functions whose first parameter is an object pattern, and
/// declarations that destructure the first parameter of `setup` directly in its body.
pub(crate) struct PropsDestructuredInSetup(RuleInfo);

impl PropsDestructuredInSetup {
    pub(crate) fn new() -> Self {
        Self(info(
            "props-destructured-in-setup",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the props of a Vue component are destructured in `setup`, so the variables stop following the props",
        ))
    }
}

impl Default for PropsDestructuredInSetup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PropsDestructuredInSetup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for options in vue::components(cx) {
            let Some(setup) = vue::member(options, "setup").and_then(vue::value) else { continue };
            let Some(param) = setup.child(PARAM_LIST).and_then(|l| l.children().find(|p| p.kind() == PARAM))
            else {
                continue;
            };
            if let Some(pattern) = param.child(OBJECT_PATTERN) {
                cx.report(pattern, "destructuring props here loses their reactivity").emit();
                continue;
            }
            let Some(name) = param.child(NAME).map(|n| n.text().to_vec()) else { continue };
            let Some(body) = setup.child(BLOCK) else { continue };
            for decl in body.children().filter(|s| s.kind() == VAR_DECL) {
                for declarator in decl.children().filter(|d| d.kind() == DECLARATOR) {
                    let pattern = declarator.first_child().filter(|p| p.kind() == OBJECT_PATTERN);
                    let from_props =
                        declarator.children().last().map(unparen).is_some_and(|v| {
                            v.kind() == tx0_ts::kind::NAME_REF && v.text() == name.as_slice()
                        });
                    if let (Some(pattern), true) = (pattern, from_props) {
                        cx.report(pattern, "destructuring props here loses their reactivity").emit();
                    }
                }
            }
        }
    }
}
