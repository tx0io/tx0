use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_TYPE, DECLARATOR, ENUM_DECL, TYPE_ARGS};
use tx0_syntax::SyntaxNode;

use super::support::news_of;

/// `EnumSet` and `EnumMap` index enum constants by their ordinal: no hashing, no boxes,
/// iteration in declaration order. A `HashSet` or `HashMap` of them costs more and orders
/// them arbitrarily.
///
/// Reported is `new HashSet` or `new HashMap` whose element or key type, written in the
/// creation or in the declaration of the variable it initializes, is an enum of this file.
pub(crate) struct HashedEnumCollection(RuleInfo);

impl HashedEnumCollection {
    pub(crate) fn new() -> Self {
        Self(info(
            "hashed-enum-collection",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a hash set or map holds the constants of an enum of this file, where `EnumSet` or `EnumMap` stores them as bits or an array",
        ))
    }
}

impl Default for HashedEnumCollection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HashedEnumCollection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in news_of(cx, &["HashSet", "HashMap"]) {
            if expr.child(tx0_java::kind::CLASS_BODY).is_some() {
                continue;
            }
            let Some(created) = expr.child(CLASS_TYPE) else { continue };
            let element = first_arg(created).or_else(|| {
                let declarator = expr.parent().filter(|p| p.kind() == DECLARATOR)?;
                crate::scope::type_child(declarator.parent()?)
                    .filter(|t| t.kind() == CLASS_TYPE)
                    .and_then(first_arg)
            });
            let Some(name) = element.and_then(crate::decl::simple_name) else { continue };
            if super::local_types::declared(cx, name).is_some_and(|d| d.kind() == ENUM_DECL) {
                found.push(expr);
            }
        }
        for expr in found {
            cx.report(expr, "an EnumSet or EnumMap would store these enum constants more cheaply").emit();
        }
    }
}

/// The first type argument of a class type, if it is a class type.
fn first_arg(ty: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    ty.children().filter(|c| c.kind() == TYPE_ARGS).last()?.first_child().filter(|a| a.kind() == CLASS_TYPE)
}
