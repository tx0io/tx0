use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::{ClassRef, Lookup};
use tx0_project::summary::{MemberKind, flag};

use crate::typed::{has_extends, is_nested, plain_class};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// A method meant to override one of a superclass silently declares a new method when it does
/// not match, and calls through the superclass keep running the old one. Two mistakes are
/// reported, across files:
///
/// - the parameter types have the same simple names as the inherited method's but are other
///   types, as `java.sql.Date` for `java.util.Date` or a class of the same name in another
///   package;
/// - the inherited method is package-private and declared in another package, so it cannot be
///   overridden from here even though the signature matches.
///
/// Methods annotated with `@Override` cannot have these mistakes and compile; static and
/// private methods are left alone, as are the hooks that serialization finds by name. Types
/// nested in other types are not taken for an import mistake: `Builder` of one class and of
/// another are usually overloads on purpose. The rule is in the recommended tier because a
/// package-private method of the same name is sometimes shadowed on purpose.
pub(crate) struct NearMissOverride(RuleInfo);

impl NearMissOverride {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "method-misses-override",
                Tier::Recommended,
                Level::Warning,
                &["bug"],
                "a method has the name and arity of an inherited method but does not override it",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for NearMissOverride {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NearMissOverride {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for NearMissOverride {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let package = summary.str(summary.module).to_owned();
        let mut j = cx.java();
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if !plain_class(summary, decl) || !has_extends(summary, decl) {
                continue;
            }
            let t = j.cx().own_type(decl);
            let own = j.own(t);
            let Some(parent) = j.superclass(&own) else { continue };
            for (index, m) in (ty.members.0..).zip(summary.members_of(ty)) {
                if m.kind != MemberKind::Method
                    || m.flags & (flag::STATIC | flag::PRIVATE | flag::OVERRIDE) != 0
                {
                    continue;
                }
                let name = summary.str(m.name);
                if HOOKS.contains(&name) {
                    continue;
                }
                let Lookup::Found(inherited) = j.methods(&parent, name) else { continue };
                let Lookup::Found(mine) = j.methods(&own, name) else { continue };
                let Some(me) = mine.iter().find(|x| x.member == Some((t, index))) else { continue };
                if me.params.iter().any(|p| !p.is_known()) {
                    continue;
                }
                let arity = me.params.len();
                let candidates: Vec<_> = inherited
                    .iter()
                    .filter(|x| x.params.len() == arity && x.flags & (flag::STATIC | flag::PRIVATE) == 0)
                    .cloned()
                    .collect();
                // The same parameter types: an override, unless the method cannot be seen.
                if let Some(same) = candidates.iter().find(|x| x.params == me.params) {
                    let hidden = same.flags & (flag::PUBLIC | flag::PROTECTED) == 0;
                    if let (true, ClassRef::Project(owner)) = (hidden, &same.owner) {
                        let (os, od) = j.cx().decl(*owner);
                        let interface = matches!(od.kind, tx0_project::summary::TypeKind::Interface);
                        let other = os.str(os.module);
                        if !interface && other != package {
                            let owner_name = os.nested_name(owner.decl);
                            j.cx()
                                .report(m.anchor, format!("`{name}` does not override `{owner_name}.{name}`, which is package-private in `{other}`"))
                                .note("calls through the superclass keep running its own method")
                                .emit();
                        }
                    }
                    continue;
                }
                if candidates.len() != 1 {
                    continue;
                }
                let theirs = &candidates[0];
                let mut mismatch = None;
                let mut all_named_alike = true;
                for (a, b) in me.params.iter().zip(&theirs.params) {
                    if a == b {
                        continue;
                    }
                    match (a.class(), b.class()) {
                        (Some(ca), Some(cb)) => {
                            let (sa, sb) = (j.simple_name(ca), j.simple_name(cb));
                            if sa == sb
                                && j.qualified(ca) != j.qualified(cb)
                                && !is_nested(&mut j, ca)
                                && !is_nested(&mut j, cb)
                            {
                                mismatch.get_or_insert((j.qualified(ca), j.qualified(cb)));
                            } else {
                                all_named_alike = false;
                            }
                        }
                        _ => all_named_alike = false,
                    }
                }
                let (Some((mine_q, theirs_q)), true) = (mismatch, all_named_alike) else { continue };
                let owner_name = j.qualified(&theirs.owner);
                j.cx()
                    .report(m.anchor, format!("`{name}` takes a `{mine_q}` where `{owner_name}.{name}` takes a `{theirs_q}`, so it does not override it"))
                    .note("the two parameter types share a simple name; check the import")
                    .emit();
            }
        }
    }
}

/// Methods that serialization calls by name, whatever they override.
const HOOKS: [&str; 5] = ["readObject", "writeObject", "readResolve", "writeReplace", "readObjectNoData"];
