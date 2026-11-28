use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ABSTRACT_KW, BLOCK, CLASS_BODY, CLASS_DECL, EXTENDS_CLAUSE, METHOD_CALL, METHOD_DECL, MODIFIERS, NAME,
    PARAM, PARAM_LIST, SUPER_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, type_child};
use crate::types::{Type, declared_type};

/// A class that overrides `equals(Object)` but not `hashCode()` breaks the contract that
/// equal objects have equal hash codes: two equal objects land in different buckets of a
/// `HashMap` or `HashSet`, which then holds both or finds neither.
///
/// Only classes that extend nothing are reported: a subclass usually adds to the `equals`
/// of a superclass whose `hashCode` stays consistent with it. Abstract classes are left
/// alone, since their subclasses may define `hashCode`, and so are `equals` methods that
/// call `super.equals`, which compares identity like the inherited `hashCode`. Records
/// derive `hashCode` from their components.
pub(crate) struct EqualsWithoutHashcode(RuleInfo);

impl EqualsWithoutHashcode {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-without-hashcode",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a class overrides `equals` but not `hashCode`",
        ))
    }
}

impl Default for EqualsWithoutHashcode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsWithoutHashcode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for class in cx.nodes_of(CLASS_DECL) {
            let abstract_ = class.child(MODIFIERS).is_some_and(|m| m.child_token(ABSTRACT_KW).is_some());
            let Some(body) = class.child(CLASS_BODY) else { continue };
            if abstract_ || class.child(EXTENDS_CLAUSE).is_some() {
                continue;
            }
            let methods: Vec<SyntaxNode<'_>> = body.children().filter(|m| m.kind() == METHOD_DECL).collect();
            let equals = methods.iter().find(|m| {
                let params = parameters(**m);
                named(**m, b"equals")
                    && m.child(BLOCK).is_some_and(|b| !calls_super_equals(b))
                    && params.len() == 1
                    && type_child(params[0]).and_then(|t| declared_type(&scopes, t))
                        == Some(Type::Class("java.lang.Object"))
            });
            let hash = methods.iter().any(|m| named(*m, b"hashCode") && parameters(*m).is_empty());
            let (Some(equals), false) = (equals, hash) else { continue };
            let Some(name) = equals.child(NAME) else { continue };
            let class_name =
                class.child(NAME).map_or(String::new(), |n| String::from_utf8_lossy(n.text()).into_owned());
            cx.report(name, format!("`{class_name}` overrides `equals` but not `hashCode`"))
                .note("equal objects must have equal hash codes, or hash-based collections lose them")
                .emit();
        }
    }
}

fn named(method: SyntaxNode<'_>, name: &[u8]) -> bool {
    method.child(NAME).is_some_and(|n| n.text() == name)
}

fn parameters(method: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    method.child(PARAM_LIST).map(|l| l.children().filter(|p| p.kind() == PARAM).collect()).unwrap_or_default()
}

/// Whether a block calls `super.equals`.
fn calls_super_equals(block: SyntaxNode<'_>) -> bool {
    block
        .descendants()
        .filter(|n| n.kind() == METHOD_CALL)
        .filter_map(crate::syntax::Call::of)
        .any(|c| c.named("equals") && c.receiver.is_some_and(|r| r.kind() == SUPER_EXPR))
}
