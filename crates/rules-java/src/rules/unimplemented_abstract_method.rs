use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::summary::{TypeKind, flag};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;
use crate::hierarchy::{OBJECT_METHODS, hierarchy, implicit_method, implicit_supers, methods, signature};

/// A class that is not abstract must implement every abstract method it inherits, from an
/// abstract superclass or an interface (JLS 8.1.1.1). A class that lacks one does not
/// compile; code being written, by hand or by a tool, often reaches this state when an
/// interface gains a method in another file.
///
/// The rule needs the whole hierarchy: every supertype must be declared in the project, or
/// be `Object`, and none may have members that Lombok or a similar tool adds. A method
/// counts as implemented when a method of the same name and number of parameters that is
/// not abstract exists anywhere in the hierarchy, so a generic parameter type never causes
/// a finding. Enums whose constants have bodies are left alone, since each constant may
/// implement the method.
pub(crate) struct UnimplementedAbstractMethod(RuleInfo);

impl UnimplementedAbstractMethod {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "unimplemented-abstract-method",
                Tier::Default,
                Level::Error,
                &["bug"],
                "a concrete class lacks a method that one of its supertypes leaves abstract",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for UnimplementedAbstractMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnimplementedAbstractMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for UnimplementedAbstractMethod {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        for (decl, ty) in (0u32..).zip(&summary.types) {
            let concrete = matches!(ty.kind, TypeKind::Class | TypeKind::Enum | TypeKind::Record)
                && ty.flags & (flag::ABSTRACT | flag::CONSTANT_BODIES | flag::GENERATED_MEMBERS) == 0;
            if !concrete || summary.has(flag::INCOMPLETE) {
                continue;
            }
            let t = cx.own_type(decl);
            let Some(types) = hierarchy(cx, t) else { continue };
            let all = methods(cx, &types);
            let implicit = implicit_supers(cx, &types);
            let mut missing: Vec<(String, String)> = Vec::new();
            for (owner, s, m) in &all {
                if m.flags & flag::ABSTRACT == 0 || m.flags & flag::STATIC != 0 {
                    continue;
                }
                let name = s.str(m.name);
                let arity = s.params_of(m).len();
                if OBJECT_METHODS.contains(&(name, arity)) && name != "clone" && name != "finalize" {
                    continue;
                }
                if !OBJECT_METHODS.contains(&(name, arity)) && implicit_method(name, arity, implicit) {
                    continue;
                }
                let implemented = all.iter().any(|(_, s2, m2)| {
                    m2.flags & flag::ABSTRACT == 0
                        && s2.str(m2.name) == name
                        && s2.params_of(m2).len() == arity
                });
                if !implemented {
                    let owner_name = cx.decl(*owner).0.nested_name(owner.decl);
                    let entry = (signature(s, m), owner_name);
                    if !missing.contains(&entry) {
                        missing.push(entry);
                    }
                }
            }
            if missing.is_empty() {
                continue;
            }
            missing.sort();
            let class = summary.nested_name(decl);
            let (method, owner) = &missing[0];
            let mut report =
                cx.report(ty.anchor, format!("`{class}` does not implement `{method}` of `{owner}`"));
            if missing.len() > 1 {
                report =
                    report.note(format!("{} more abstract methods are not implemented", missing.len() - 1));
            }
            report.emit();
        }
    }
}
