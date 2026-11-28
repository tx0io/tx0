use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `object : Runnable { override fun run() { work() } }` is what `Runnable { work() }` says.
/// Reported for the common single-method interfaces of the JDK and Android, when the object
/// has nothing but that one function.
pub(crate) struct ObjectForFunInterface(RuleInfo);

impl ObjectForFunInterface {
    pub(crate) fn new() -> Self {
        Self(info(
            "object-instead-of-lambda",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an object expression implements a single-method Java interface that a lambda could implement",
        ))
    }
}

impl Default for ObjectForFunInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ObjectForFunInterface {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(OBJECT_LITERAL) {
            let Some(supertypes) = node.child(SUPERTYPE_LIST) else { continue };
            let types: Vec<_> = supertypes.children().collect();
            let [only] = types[..] else { continue };
            if only.kind() != SUPERTYPE {
                continue;
            }
            let Some(name) = only.first_child().and_then(type_name) else { continue };
            if !matches!(
                name,
                "Runnable"
                    | "Callable"
                    | "Comparator"
                    | "OnClickListener"
                    | "ThreadFactory"
                    | "FileFilter"
                    | "Executor"
            ) {
                continue;
            }
            let Some(body) = node.child(CLASS_BODY) else { continue };
            let members: Vec<_> = body.children().collect();
            if members.len() != 1 || members[0].kind() != FUN_DECL {
                continue;
            }
            cx.report(only, format!("this `{name}` can be a lambda")).emit();
        }
    }
}
