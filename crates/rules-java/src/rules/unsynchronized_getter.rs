use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, METHOD_DECL, SYNCHRONIZED_KW};

use crate::decl;

/// A `synchronized` setter guards the write, but a getter that does not synchronize on the
/// same monitor has no happens-before edge with it: another thread may read the old value,
/// or for `long` and `double` half of the new one, as the Java memory model allows.
///
/// Reported is a getter `getX()` or `isX()` that is not synchronized, in a class whose
/// `setX` with one parameter is, unless the getter reads a `volatile` field.
pub(crate) struct UnsynchronizedGetter(RuleInfo);

impl UnsynchronizedGetter {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsynchronized-getter",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a setter is synchronized but the matching getter is not, so readers may see stale values",
        ))
    }
}

impl Default for UnsynchronizedGetter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnsynchronizedGetter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = crate::scope::Scopes::of(cx);
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let methods: Vec<_> = decl::members(class).filter(|m| m.kind() == METHOD_DECL).collect();
            for setter in &methods {
                let Some(name) = decl::name(*setter) else { continue };
                let Some(property) = name.strip_prefix(b"set").filter(|p| !p.is_empty()) else { continue };
                if decl::parameters(*setter).len() != 1 || !decl::has_modifier(*setter, SYNCHRONIZED_KW) {
                    continue;
                }
                for getter in &methods {
                    let Some(other) = decl::name(*getter) else { continue };
                    let named =
                        other.strip_prefix(b"get").or_else(|| other.strip_prefix(b"is")) == Some(property);
                    let reads_volatile = decl::body(*getter).is_some_and(|b| {
                        b.descendants()
                            .filter_map(|n| scopes.variable_of(n))
                            .any(|v| v.has_modifier(tx0_java::kind::VOLATILE_KW))
                    });
                    if named
                        && !reads_volatile
                        && decl::parameters(*getter).is_empty()
                        && decl::body(*getter).is_some()
                        && !decl::has_modifier(*getter, SYNCHRONIZED_KW)
                    {
                        let node = getter.child(tx0_java::kind::NAME).unwrap_or(*getter);
                        let setter_name = String::from_utf8_lossy(name);
                        found.push((node, format!("`{setter_name}` is synchronized but this getter is not")));
                    }
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
