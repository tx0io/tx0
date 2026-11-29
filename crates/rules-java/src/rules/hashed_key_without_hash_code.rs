use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::{ClassRef, JType};
use tx0_project::summary::flag;

use crate::summary::uses;
use crate::typed::{declared, type_arg};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// A `HashSet<Point>` or a `HashMap<Point, V>` finds an element by its hash code first and by
/// `equals` second. When `Point`, or a class above it, redefines `equals` while none defines
/// `hashCode`, equal points have different identity hash codes, so `contains` and `get` miss
/// elements that are there and duplicates are kept.
///
/// The element or key type is resolved across files; every class above it must be a class of
/// the project or `Object`.
pub(crate) struct HashedKeyWithoutHashCode(RuleInfo);

impl HashedKeyWithoutHashCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "hashed-key-without-hash-code",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a hashed collection holds a type that redefines `equals` but inherits the identity `hashCode`",
        )
        .at_depth(tx0_config::Depth::Project))
    }
}

impl Default for HashedKeyWithoutHashCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HashedKeyWithoutHashCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for HashedKeyWithoutHashCode {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut j = cx.java();
        for u in summary.uses.iter().filter(|u| u.kind == uses::NEW_COLLECTION) {
            let name = summary.str(u.name);
            let (qualified, map) = match name {
                "HashSet" => ("java.util.HashSet", false),
                "LinkedHashSet" => ("java.util.LinkedHashSet", false),
                "HashMap" => ("java.util.HashMap", true),
                "LinkedHashMap" => ("java.util.LinkedHashMap", true),
                "ConcurrentHashMap" => ("java.util.concurrent.ConcurrentHashMap", true),
                _ => continue,
            };
            let exprs = summary.use_args(u);
            let (Some(&created), Some(&source)) = (exprs.first(), exprs.get(1)) else { continue };
            let created = j.expr(created);
            if !created.class().is_some_and(|c| j.is(c, qualified)) {
                continue;
            }
            let source = j.expr(source);
            let target = if map { "java.util.Map" } else { "java.util.Collection" };
            let Some(JType::Class(ClassRef::Project(t), _)) = type_arg(&mut j, &source, target, 0) else {
                continue;
            };
            let Some(above) = j.ancestors(&ClassRef::Project(t)) else { continue };
            let mut classes = vec![t];
            let mut outside = false;
            for a in &above {
                match a {
                    ClassRef::Project(p) => classes.push(*p),
                    other => {
                        let q = j.qualified(other);
                        let (kind, _) = j.kind(other).unwrap_or((tx0_project::summary::TypeKind::Class, 0));
                        if q != "java.lang.Object" && kind != tx0_project::summary::TypeKind::Interface {
                            outside = true;
                        }
                    }
                }
            }
            if outside {
                continue;
            }
            let mut equals = false;
            let mut hash = false;
            for c in &classes {
                let (s, d) = j.cx().decl(*c);
                if d.flags & flag::GENERATED_MEMBERS != 0 {
                    hash = true;
                }
                let at = c.decl;
                equals |= declared(s, at, "equals", 1).is_some_and(|m| {
                    m.flags & flag::ABSTRACT == 0 && s.str(s.params_of(m)[0]).ends_with("Object")
                });
                hash |= declared(s, at, "hashCode", 0).is_some();
            }
            if !equals || hash {
                continue;
            }
            let shown = j.simple_name(&ClassRef::Project(t));
            let what = if map { "keys" } else { "elements" };
            j.cx().report(
                u.anchor,
                format!(
                    "`{shown}` redefines `equals` but not `hashCode`, so `{name}` loses track of equal {what}"
                ),
            )
            .note("equal objects keep different identity hash codes and land in different buckets")
            .emit();
        }
    }
}
