use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::ecma::{TsLookup, TsType};

use crate::summary::uses;
use tx0_project::summary::TypeKind;
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// `` `user: ${user}` `` or `"user " + user` with a `user` declared as an interface or class
/// that does not define `toString` produces `user: [object Object]`. Usually a property was
/// meant, or the object should be formatted with `JSON.stringify`.
///
/// The declared type is resolved across modules; reported when every part of it is an
/// interface or class of the project and neither it nor a type it extends declares `toString`.
pub(crate) struct ObjectStringified(RuleInfo);

impl ObjectStringified {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "object-stringified-without-to-string",
                Tier::Recommended,
                Level::Warning,
                &["bug"],
                "an object whose declared type has no `toString` is turned into a string",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for ObjectStringified {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ObjectStringified {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for ObjectStringified {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut ts = cx.ecma();
        for u in summary.uses.iter().filter(|u| u.kind == uses::STRINGIFY) {
            let [e] = summary.use_args(u) else { continue };
            let ty = ts.expr(*e).non_null();
            let parts = ty.parts().into_iter().cloned().collect::<Vec<_>>();
            if parts.is_empty() || parts.iter().any(|p| !matches!(p, TsType::Decl(..))) {
                continue;
            }
            let mut plain = true;
            let mut name = String::new();
            for p in &parts {
                let TsType::Decl(id, _) = p else { continue };
                let (s, d) = ts.cx().decl(*id);
                if !matches!(d.kind, TypeKind::Interface | TypeKind::Class) {
                    plain = false;
                    break;
                }
                if name.is_empty() {
                    s.str(d.name).clone_into(&mut name);
                }
                if !matches!(ts.member(p, "toString"), TsLookup::Absent) {
                    plain = false;
                }
            }
            if !plain {
                continue;
            }
            ts.cx()
                .report(u.anchor, format!("this `{name}` turns into `[object Object]` as a string"))
                .note("format a property or the result of `JSON.stringify` instead")
                .emit();
        }
    }
}
