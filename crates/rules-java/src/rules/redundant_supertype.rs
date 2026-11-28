use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, EXTENDS_CLAUSE, IMPLEMENTS_CLAUSE};

use crate::decl;

/// Every class extends `Object`, and a class has every interface of its superclass. Naming
/// them again adds nothing and suggests a difference that is not there.
///
/// Reported is `extends Object`, an interface named twice, and an interface also
/// implemented by the superclass when that superclass is declared in this file.
pub(crate) struct RedundantSupertype(RuleInfo);

impl RedundantSupertype {
    pub(crate) fn new() -> Self {
        Self(info(
            "repeated-supertype",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a class names a supertype it has anyway, such as `extends Object` or an interface its superclass in this file already implements",
        ))
    }
}

impl Default for RedundantSupertype {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantSupertype {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if let Some(extends) = class.child(EXTENDS_CLAUSE).and_then(|c| c.children().next())
                && (extends.text() == b"Object" || extends.text() == b"java.lang.Object")
            {
                found.push((extends, "every class extends Object"));
            }
            let interfaces: Vec<_> = class
                .child(IMPLEMENTS_CLAUSE)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .collect();
            for (i, ty) in interfaces.iter().enumerate() {
                if interfaces[..i].iter().any(|t| crate::syntax::same_tokens(*t, *ty)) {
                    found.push((*ty, "this interface is named twice"));
                    continue;
                }
                let parent = class
                    .child(EXTENDS_CLAUSE)
                    .and_then(|c| c.children().next())
                    .filter(|t| {
                        t.child_tokens().filter(|k| tx0_java::kind::NAME_TOKENS.contains(k.kind())).count()
                            == 1
                    })
                    .and_then(decl::simple_name)
                    .and_then(|n| super::local_types::declared(cx, n))
                    .filter(|p| *p != class);
                let inherited = parent.is_some_and(|p| {
                    p.child(IMPLEMENTS_CLAUSE)
                        .into_iter()
                        .flat_map(tx0_syntax::SyntaxNode::children)
                        .any(|t| crate::syntax::same_tokens(t, *ty))
                });
                if inherited {
                    found.push((*ty, "the superclass already implements this interface"));
                }
            }
        }
        for (ty, message) in found {
            cx.report(ty, message).emit();
        }
    }
}
