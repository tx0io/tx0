use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::DECLARATOR;

use crate::scope::{Scopes, VarKind, this_class};

/// A local variable named like a field hides it for the rest of its block: later code that
/// means the field gets the local, and readers have to check which one each name is.
/// Parameters of constructors and setters, which conventionally repeat the field names,
/// are not local variables here.
///
/// Reported is a local variable, not a parameter, with the name of a field declared in the
/// class around it.
pub(crate) struct LocalHidesField(RuleInfo);

impl LocalHidesField {
    pub(crate) fn new() -> Self {
        Self(info(
            "local-hides-field",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a local variable has the name of a field of its class, which it hides",
        ))
    }
}

impl Default for LocalHidesField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LocalHidesField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for var in scopes.variables() {
            if var.kind != VarKind::Local || var.node.kind() != DECLARATOR {
                continue;
            }
            let Some(class) = this_class(var.node) else { continue };
            if scopes.member(class, var.name.text()).is_some_and(|f| f.kind == VarKind::Field) {
                let name = String::from_utf8_lossy(var.name.text()).into_owned();
                found.push((
                    var.node,
                    format!("the local variable `{name}` hides the field of the same name"),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
