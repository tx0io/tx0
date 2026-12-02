use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, ProjectFile, Rule, Triggers, replace};
use tx0_ts::kind::{COLON, IDENT, NAME_REF, PROPERTY};

use super::info;
use crate::syntax::member_name_token;

/// `{ name: name }` repeats a name where the shorthand `{ name }` says the same: a
/// property that takes its value from the variable of the same name.
///
/// The property `__proto__` is left alone, since `{ __proto__: x }` sets the prototype and
/// the shorthand creates an ordinary property. The fix, which is safe, writes the
/// shorthand.
///
/// Not reported in a JavaScript file whose `package.json` names an older Node in
/// `engines.node`: shorthand properties came with Node 6.
pub(crate) struct ObjectShorthand(RuleInfo);

impl ObjectShorthand {
    pub(crate) fn new() -> Self {
        Self(info(
            "object-shorthand",
            Tier::All,
            Level::Warning,
            &["style"],
            "an object property repeats the name of the variable that gives its value",
        ))
    }
}

impl Default for ObjectShorthand {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ObjectShorthand {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PACKAGE)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PROPERTY])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::syntax_before(cx, (6, 0)) {
            return;
        }
        for property in cx.nodes_of(PROPERTY) {
            let Some(key) = member_name_token(property).filter(|k| k.kind() == IDENT) else { continue };
            if property.child_token(COLON).is_none() || key.text() == b"__proto__" {
                continue;
            }
            let Some(value) = property.children().last().filter(|v| v.kind() == NAME_REF) else { continue };
            if value.text() != key.text() {
                continue;
            }
            let name = String::from_utf8_lossy(key.text()).into_owned();
            cx.report(property, format!("`{name}: {name}` can be written `{name}`"))
                .fix(Applicability::Safe, format!("write `{name}`"), vec![replace(property, name.clone())])
                .emit();
        }
    }
}
