use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, CONSTRUCTOR_DECL, FIELD_DECL, METHOD_DECL, STATIC_KW};

use crate::decl;

/// Readers look for the fields at the top of a class, then the constructors, then the
/// methods. A field declared between methods is easily missed.
///
/// Reported is the first member of a class that comes after a member of a later group,
/// with the groups static fields, instance fields, constructors and methods. Nested types
/// and initializers may stand anywhere.
pub(crate) struct MemberOrder(RuleInfo);

impl MemberOrder {
    pub(crate) fn new() -> Self {
        Self(info(
            "member-order",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the members of a class are not in the usual order of static fields, instance fields, constructors and methods",
        ))
    }
}

impl Default for MemberOrder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MemberOrder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let mut highest = 0;
            for member in decl::members(class) {
                let group = match member.kind() {
                    k if k == FIELD_DECL && decl::has_modifier(member, STATIC_KW) => 0,
                    k if k == FIELD_DECL => 1,
                    k if k == CONSTRUCTOR_DECL => 2,
                    k if k == METHOD_DECL => 3,
                    _ => continue,
                };
                if group < highest {
                    found.push(member);
                    break;
                }
                highest = group;
            }
        }
        for member in found {
            cx.report(member, "this member comes after members that usually follow it").emit();
        }
    }
}
