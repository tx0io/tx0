use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ABSTRACT_KW, CLASS_DECL, CONSTRUCTOR_DECL, FINAL_KW, NAME, PUBLIC_KW, THROW_STMT};

use crate::decl;

/// When a constructor throws, a subclass's `finalize` still runs on the object and can
/// store it, skipping the check that failed. Making the class final, declaring a final
/// `finalize`, or checking before calling the superclass constructor closes that path.
///
/// Reported is a public constructor that contains `throw`, in a public class that is
/// neither final nor abstract and declares no `finalize`.
pub(crate) struct FinalizerAttackSurface(RuleInfo);

impl FinalizerAttackSurface {
    pub(crate) fn new() -> Self {
        Self(info(
            "finalizer-attack-surface",
            Tier::Strict,
            Level::Warning,
            &["security"],
            "a public class that can be extended throws from its constructor, so a subclass's finalizer can capture the half-built object",
        ))
    }
}

impl Default for FinalizerAttackSurface {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FinalizerAttackSurface {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !decl::has_modifier(class, PUBLIC_KW)
                || decl::has_modifier(class, FINAL_KW)
                || decl::has_modifier(class, ABSTRACT_KW)
            {
                continue;
            }
            let members: Vec<_> = decl::members(class).collect();
            if members.iter().any(|m| decl::is_method(*m, "finalize", 0)) {
                continue;
            }
            for ctor in
                members.iter().filter(|m| m.kind() == CONSTRUCTOR_DECL && decl::has_modifier(**m, PUBLIC_KW))
            {
                if ctor.descendants().any(|d| {
                    d.kind() == THROW_STMT && !crate::syntax::enclosing(d).any(|a| crate::syntax::is_body(a))
                }) {
                    found.push(*ctor);
                }
            }
        }
        for ctor in found {
            cx.report(
                ctor.child(NAME).unwrap_or(ctor),
                "a subclass's finalizer can capture this object when the constructor throws",
            )
            .emit();
        }
    }
}
