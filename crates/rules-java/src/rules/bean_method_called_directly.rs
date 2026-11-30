use std::collections::HashSet;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, METHOD_CALL, METHOD_DECL, THIS_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::{annotation_value, annotations_named};
use super::info;
use crate::decl;
use crate::scope::this_class;
use crate::syntax::{Call, unparen};

/// In a `@Configuration` class Spring routes calls between `@Bean` methods through a
/// subclass, so that a call returns the one bean of the context. With
/// `proxyBeanMethods = false`, and in the "lite" `@Bean` methods of a `@Component`, there is
/// no such subclass: a call is a plain Java call, and every call creates another object
/// next to the bean that the context manages, with its own state, connections or caches.
///
/// Reported is a call without a receiver, or on `this`, of a singleton `@Bean` method of
/// the same class, when the class is a `@Configuration` with `proxyBeanMethods = false` or
/// a component that is not a `@Configuration`. Methods with a `@Scope` are left alone,
/// since a scope such as `prototype` asks for a new object on purpose.
pub(crate) struct BeanMethodCalledDirectly(RuleInfo);

impl BeanMethodCalledDirectly {
    pub(crate) fn new() -> Self {
        Self(info(
            "bean-method-called-directly",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a Spring `@Bean` method is called directly where no proxy returns the bean, so each call creates another object",
        ))
    }
}

impl Default for BeanMethodCalledDirectly {
    fn default() -> Self {
        Self::new()
    }
}

const COMPONENTS: [&str; 5] = ["Component", "Service", "Repository", "Controller", "RestController"];

impl Rule for BeanMethodCalledDirectly {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL]).tokens(&["Bean"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        let mut beans = HashSet::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let configuration = annotations_named(class, &["Configuration"]);
            let lite = match configuration.first() {
                Some(c) => annotation_value(*c, "proxyBeanMethods").is_some_and(|v| v.text() == b"false"),
                None => !annotations_named(class, &COMPONENTS).is_empty(),
            };
            if !lite {
                continue;
            }
            for method in decl::members(class).filter(|m| m.kind() == METHOD_DECL) {
                if !annotations_named(method, &["Bean"]).is_empty()
                    && annotations_named(method, &["Scope"]).is_empty()
                    && decl::parameters(method).is_empty()
                    && let Some(name) = decl::name(method)
                {
                    beans.insert((class.id(), name));
                }
            }
        }
        if beans.is_empty() {
            return;
        }
        let mut found = Vec::new();
        for node in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(node) else { continue };
            if call.arg_count() != 0
                || !call
                    .receiver
                    .map(unparen)
                    .is_none_or(|r| r.kind() == THIS_EXPR && r.first_child().is_none())
            {
                continue;
            }
            let Some(class) = this_class(node).filter(|c| c.kind() == CLASS_DECL) else { continue };
            if beans.contains(&(class.id(), call.name.text())) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this call creates another object instead of returning the bean, since no proxy intercepts it")
                .note("take the bean as a parameter of the `@Bean` method instead")
                .emit();
        }
    }
}
