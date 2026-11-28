use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ARG_LIST, CLASS_DECL, CONSTRUCTOR_DECL, DECLARATOR, FIELD_DECL, FINAL_KW, METHOD_CALL, NAME_REF,
    NAME_TOKENS, STATIC_KW, TRANSIENT_KW,
};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::initializer;
use crate::decl;
use crate::scope::type_child;
use crate::syntax::Call;

/// A copy constructor, `Point(Point other)`, promises an object equal to `other`. One that
/// leaves out a field gives a copy with that field at its default value, which shows up
/// only when the field is read. It usually happens when a field is added to the class
/// later.
///
/// Reported is a field of the class that a constructor with a single parameter of the
/// class's own type does not mention, when that constructor reads at least two fields of
/// its parameter, which makes it a copy rather than a link to a parent. Static and transient
/// fields, final fields with an initializer, and constructors that hand the parameter to
/// another method or constructor, or call a method of their own, which may copy the rest,
/// are left alone.
pub(crate) struct IncompleteCopyConstructor(RuleInfo);

impl IncompleteCopyConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "incomplete-copy-constructor",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a copy constructor leaves out a field of its class",
        ))
    }
}

impl Default for IncompleteCopyConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IncompleteCopyConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CONSTRUCTOR_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for ctor in cx.nodes_of(CONSTRUCTOR_DECL) {
            let Some(class) = decl::owner_type(ctor).filter(|c| c.kind() == CLASS_DECL) else { continue };
            let params = decl::parameters(ctor);
            let [param] = params.as_slice() else { continue };
            let own = type_child(*param).and_then(decl::simple_name) == decl::name(class);
            if !own || decl::name(class).is_none() {
                continue;
            }
            let Some(body) = decl::body(ctor) else { continue };
            let Some(param_name) = decl::name(*param) else { continue };
            let delegates = body.descendants().any(|n| {
                (n.kind() == NAME_REF
                    && n.text() == param_name
                    && n.parent().is_some_and(|p| p.kind() == ARG_LIST))
                    || (n.kind() == METHOD_CALL
                        && Call::of(n).is_some_and(|c| {
                            c.receiver.is_none_or(|r| r.kind() == tx0_java::kind::THIS_EXPR)
                        }))
            });
            let copied = body
                .descendants()
                .filter(|n| {
                    n.kind() == tx0_java::kind::FIELD_ACCESS
                        && n.first_child().is_some_and(|r| r.kind() == NAME_REF && r.text() == param_name)
                })
                .count();
            if delegates || copied < 2 {
                continue;
            }
            let words: Vec<&[u8]> = body
                .tokens()
                .filter(|t| NAME_TOKENS.contains(t.kind()))
                .map(tx0_syntax::SyntaxToken::text)
                .collect();
            let mut missing = Vec::new();
            for field in decl::members(class).filter(|m| m.kind() == FIELD_DECL) {
                if decl::has_modifier(field, STATIC_KW) || decl::has_modifier(field, TRANSIENT_KW) {
                    continue;
                }
                let final_field = decl::has_modifier(field, FINAL_KW);
                for declarator in field.children().filter(|c| c.kind() == DECLARATOR) {
                    if final_field && initializer(declarator).is_some() {
                        continue;
                    }
                    let Some(name) = decl::name(declarator) else { continue };
                    if !words.contains(&name) {
                        missing.push(format!("`{}`", String::from_utf8_lossy(name)));
                    }
                }
            }
            if !missing.is_empty() {
                found.push((ctor, missing));
            }
        }
        for (ctor, missing) in found {
            let target = ctor.child(tx0_java::kind::NAME).unwrap_or(ctor);
            cx.report(target, format!("this copy constructor does not copy {}", missing.join(", "))).emit();
        }
    }
}
