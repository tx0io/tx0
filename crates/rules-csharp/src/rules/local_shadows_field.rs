use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{FIELD_DECL, LOCAL_DECL, NAME, STATIC_KW, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};

use crate::syntax::{enclosing_body, enclosing_type, has_modifier, members};

use super::info;

/// Inside the scope of a local variable named like a field, the bare name means the local;
/// the field is reachable only through `this.`. Code that meant the field then silently
/// reads or writes the local. Parameters are left alone, since constructors and setters name
/// them after fields on purpose.
pub(crate) struct LocalShadowsField(RuleInfo);

impl LocalShadowsField {
    pub(crate) fn new() -> Self {
        Self(info(
            "local-shadows-field",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a local variable has the same name as a field of its type, which it hides",
        ))
    }
}

impl Default for LocalShadowsField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LocalShadowsField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(LOCAL_DECL) {
            let Some(ty) = enclosing_type(decl) else { continue };
            let static_member = enclosing_body(decl).is_some_and(|b| has_modifier(b, STATIC_KW));
            for declarator in decl.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                let Some(name) = declarator.child(NAME) else { continue };
                let shadows = members(ty)
                    .filter(|m| m.kind() == FIELD_DECL && (!static_member || has_modifier(*m, STATIC_KW)))
                    .any(|f| {
                        f.children()
                            .filter(|d| d.kind() == VAR_DECLARATOR)
                            .any(|d| d.child(NAME).is_some_and(|n| n.text() == name.text()))
                    });
                if shadows {
                    let shown = String::from_utf8_lossy(name.text()).into_owned();
                    cx.report(name, format!("the local `{shown}` hides the field of the same name")).emit();
                }
            }
        }
    }
}
