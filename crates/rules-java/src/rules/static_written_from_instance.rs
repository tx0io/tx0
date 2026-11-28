use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CONSTRUCTOR_DECL, FINAL_KW, LAMBDA_EXPR, METHOD_DECL, STATIC_KW};

use super::facts::changed_by;
use crate::scope::{Scopes, VarKind};

/// A static field is shared by every instance. When an instance method or constructor
/// assigns it, the last object to run wins, and instances on different threads race on
/// it, as the Java memory model allows. It is usually an instance field declared `static`
/// by mistake, or a cache that needs synchronization.
///
/// Reported is an assignment, increment or decrement of a static, non-final field of the
/// class inside an instance method or a constructor.
pub(crate) struct StaticWrittenFromInstance(RuleInfo);

impl StaticWrittenFromInstance {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-written-from-instance",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an instance method or constructor assigns a static field, which all instances share",
        ))
    }
}

impl Default for StaticWrittenFromInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaticWrittenFromInstance {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for var in scopes.variables() {
            if var.kind != VarKind::Field || !var.has_modifier(STATIC_KW) || var.has_modifier(FINAL_KW) {
                continue;
            }
            for reference in scopes.references(var) {
                let name = reference.parent();
                let Some(assigner) = name.parent() else { continue };
                if changed_by(assigner) != Some(name) {
                    continue;
                }
                let owner = assigner.ancestors().find(|a| {
                    [
                        METHOD_DECL,
                        CONSTRUCTOR_DECL,
                        LAMBDA_EXPR,
                        tx0_java::kind::INITIALIZER,
                        tx0_java::kind::CLASS_BODY,
                    ]
                    .contains(&a.kind())
                });
                let instance = owner.is_some_and(|o| {
                    o.kind() == CONSTRUCTOR_DECL
                        || (o.kind() == METHOD_DECL
                            && !crate::decl::has_modifier(o, STATIC_KW)
                            && !crate::decl::has_modifier(o, tx0_java::kind::SYNCHRONIZED_KW))
                });
                if instance {
                    let field = String::from_utf8_lossy(var.name.text()).into_owned();
                    found.push((
                        assigner,
                        format!("the static field `{field}` is assigned from instance code"),
                    ));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
