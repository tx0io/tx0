use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, METHOD_CALL, METHOD_DECL, NEW_EXPR, SYNCHRONIZED_KW, SYNCHRONIZED_STMT};

use super::test_code::imports_from;
use crate::decl;
use crate::syntax::Call;

/// An EJB container owns the threads, the locking and the class loading of its beans.
/// A bean that creates threads, uses `synchronized` or calls `getClassLoader` works
/// against it: transactions and security do not follow, and the bean breaks when it is
/// pooled or moved.
///
/// Reported is `new Thread`, a `synchronized` block or method and `getClassLoader()` in a
/// class annotated `@Stateless`, `@Stateful`, `@MessageDriven` or `@Singleton` that imports
/// `javax.ejb` or `jakarta.ejb`.
pub(crate) struct ThreadInEnterpriseBean(RuleInfo);

impl ThreadInEnterpriseBean {
    pub(crate) fn new() -> Self {
        Self(info(
            "thread-in-enterprise-bean",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an enterprise bean starts threads, takes locks or reaches for class loaders, which its container manages for it",
        ))
    }
}

impl Default for ThreadInEnterpriseBean {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThreadInEnterpriseBean {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "javax.ejb") && !imports_from(cx, "jakarta.ejb") {
            return;
        }
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !["Stateless", "Stateful", "MessageDriven", "Singleton"]
                .iter()
                .any(|a| decl::annotated(class, a))
            {
                continue;
            }
            for node in class.descendants() {
                let kind = node.kind();
                let bad = (kind == NEW_EXPR
                    && node.child(tx0_java::kind::CLASS_TYPE).and_then(decl::simple_name) == Some(b"Thread"))
                    || kind == SYNCHRONIZED_STMT
                    || (kind == METHOD_DECL && decl::has_modifier(node, SYNCHRONIZED_KW))
                    || (kind == METHOD_CALL && Call::of(node).is_some_and(|c| c.named("getClassLoader")));
                if bad {
                    found.push(node);
                }
            }
        }
        for node in found {
            let at = if node.kind() == METHOD_DECL {
                node.child(tx0_java::kind::NAME).unwrap_or(node)
            } else {
                node
            };
            cx.report(at, "the container manages threads, locks and class loaders for this bean").emit();
        }
    }
}
