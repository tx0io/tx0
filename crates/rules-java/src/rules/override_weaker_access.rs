use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::summary::{Member, MemberKind, TypeKind, flag};
use tx0_project::{ProjectContext, ProjectRule, Resolved, Summary, TypeId};
use tx0_rule::{Context, Rule};

use super::info;
use crate::hierarchy::{access_rank, access_word, methods};

/// An overriding method must be at least as visible as the method it overrides (JLS
/// 8.4.8.3), so that every caller of the supertype's method can call it. A method that
/// narrows the access does not compile; it often appears when an interface method is
/// implemented without `public`.
///
/// A method overrides another when the names and the parameter types as written are the
/// same and neither is static or private; the supertype must be declared in the project.
/// Methods of interfaces are public without saying so.
pub(crate) struct OverrideWeakerAccess(RuleInfo);

impl OverrideWeakerAccess {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "override-weaker-access",
                Tier::Default,
                Level::Error,
                &["bug"],
                "an overriding method is less visible than the method it overrides",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for OverrideWeakerAccess {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverrideWeakerAccess {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for OverrideWeakerAccess {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        if summary.has(flag::INCOMPLETE) {
            return;
        }
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if !matches!(ty.kind, TypeKind::Class | TypeKind::Enum | TypeKind::Record) {
                continue;
            }
            let own: Vec<_> = summary
                .members_of(ty)
                .iter()
                .filter(|m| m.kind == MemberKind::Method && m.flags & (flag::STATIC | flag::PRIVATE) == 0)
                .collect();
            if own.is_empty() {
                continue;
            }
            let t = cx.own_type(decl);
            // Only the supertypes the project declares: a partial view can miss an
            // override, but every one it finds is real.
            let above = project_ancestors(cx, t);
            if above.is_empty() {
                continue;
            }
            let inherited = methods(cx, &above);
            for m in own {
                let rank = access_rank(m.flags);
                let stronger = inherited.iter().copied().find(|(owner, s, a)| {
                    a.flags & (flag::STATIC | flag::PRIVATE) == 0
                        && access_rank(a.flags) > rank
                        && s.str(a.name) == summary.str(m.name)
                        && same_params(cx, (t, summary, m), (*owner, s, a))
                });
                if let Some((owner, s, a)) = stronger {
                    let base = s.nested_name(owner.decl);
                    let name = summary.str(m.name);
                    cx.report(
                        m.anchor,
                        format!(
                            "`{name}` is {} but overrides a {} method of `{base}`",
                            access_word(rank),
                            access_word(access_rank(a.flags))
                        ),
                    )
                    .note("an override cannot be less visible than the method it overrides")
                    .emit();
                }
            }
        }
    }
}

/// Every type of the project above `t`, however much of its hierarchy is known.
fn project_ancestors(cx: &mut ProjectContext<'_>, t: TypeId) -> Vec<TypeId> {
    let mut out: Vec<TypeId> = Vec::new();
    let mut queue = vec![t];
    while let Some(at) = queue.pop() {
        for s in cx.supertypes(at) {
            if let Some(st) = s.project()
                && st != t
                && !out.contains(&st)
                && out.len() < 256
            {
                out.push(st);
                queue.push(st);
            }
        }
    }
    out
}

type Method<'a> = (TypeId, &'a Summary, &'a Member);

/// Whether two methods have the same parameter types: written alike, and each either a
/// primitive type or resolving to the same type in the file of its method.
fn same_params(cx: &mut ProjectContext<'_>, (t1, s1, m1): Method<'_>, (t2, s2, m2): Method<'_>) -> bool {
    let (p1, p2) = (s1.params_of(m1), s2.params_of(m2));
    if p1.len() != p2.len() {
        return false;
    }
    for (a, b) in p1.iter().zip(p2) {
        let (a, b) = (s1.str(*a), s2.str(*b));
        if a != b || a.starts_with('\'') {
            return false;
        }
        let base = a.trim_end_matches("[]");
        if PRIMITIVES.contains(&base) {
            continue;
        }
        let ra = cx.resolve_in(t1.file, t1.decl, base);
        let rb = cx.resolve_in(t2.file, t2.decl, base);
        if ra == Resolved::Unknown || ra != rb {
            return false;
        }
    }
    true
}

const PRIMITIVES: [&str; 8] = ["boolean", "byte", "short", "char", "int", "long", "float", "double"];
