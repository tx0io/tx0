use std::collections::HashMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    CLASS_BODY, CLASS_DECL, CONSTRUCTOR_DECL, DOT3, INITIALIZER, METHOD_CALL, METHOD_DECL, PRIVATE_KW,
    STATIC_KW, THIS_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{NodeId, SyntaxNode};

use super::facts::{annotation_value, annotations_named};
use super::info;
use crate::decl;
use crate::scope::this_class;
use crate::syntax::{Call, unparen};

/// Spring applies `@Transactional`, `@Async`, the cache annotations and `@Retryable`
/// through a proxy that other beans call. A method that calls another method of its own
/// class calls the object itself, not the proxy, so the annotation of the called method
/// does nothing on that path: no transaction is started, the method runs on the calling
/// thread, the cache is neither read nor filled, and nothing is retried. The Spring
/// reference documentation on proxying describes this self-invocation.
///
/// Reported is a call without a receiver, or on `this`, of a method of the same class that
/// carries one of these annotations, when every method of that name and arity carries it.
/// A call from a method with the same annotation is left alone, since it already runs
/// inside the transaction or on the other thread, except that a transactional caller is
/// reported when the called method asks for a transaction of its own (`REQUIRES_NEW`,
/// `NOT_SUPPORTED`, `NEVER` or `NESTED`). Classes annotated at class level are left alone.
pub(crate) struct SelfCallSkipsProxy(RuleInfo);

impl SelfCallSkipsProxy {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-call-skips-proxy",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a method calls a transactional, async, cached or retried method of its own class, so the Spring proxy and its annotation are skipped",
        ))
    }
}

impl Default for SelfCallSkipsProxy {
    fn default() -> Self {
        Self::new()
    }
}

const PROXIED: [&str; 6] = ["Transactional", "Async", "Cacheable", "CachePut", "CacheEvict", "Retryable"];

/// The propagations that start or suspend a transaction instead of joining the caller's.
const OWN_TRANSACTION: [&str; 4] = ["REQUIRES_NEW", "NOT_SUPPORTED", "NEVER", "NESTED"];

impl Rule for SelfCallSkipsProxy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL]).text(&[
            "Transactional",
            "Async",
            "Cacheable",
            "CachePut",
            "CacheEvict",
            "Retryable",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        // The proxied methods of each class, by class and name.
        let mut proxied: HashMap<(NodeId, &[u8]), Vec<SyntaxNode<'_>>> = HashMap::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !annotations_named(class, &PROXIED).is_empty() {
                continue;
            }
            for method in decl::members(class).filter(|m| m.kind() == METHOD_DECL) {
                if annotations_named(method, &PROXIED).is_empty()
                    || decl::has_modifier(method, PRIVATE_KW)
                    || decl::has_modifier(method, STATIC_KW)
                {
                    continue;
                }
                if let Some(name) = decl::name(method) {
                    proxied.entry((class.id(), name)).or_default().push(method);
                }
            }
        }
        if proxied.is_empty() {
            return;
        }
        let mut found = Vec::new();
        for node in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(node) else { continue };
            let on_self =
                call.receiver.map(unparen).is_none_or(|r| r.kind() == THIS_EXPR && r.first_child().is_none());
            if !on_self {
                continue;
            }
            let Some(class) = this_class(node).filter(|c| c.kind() == CLASS_DECL) else { continue };
            let Some(candidates) = proxied.get(&(class.id(), call.name.text())) else { continue };
            let arity = call.arg_count();
            let Some(callee) = only_target(class, call.name.text(), arity, candidates) else { continue };
            let calling = enclosing_member(node, class);
            for annotation in annotations_named(callee, &PROXIED) {
                let Some(name) = super::facts::annotation_simple_name(annotation) else { continue };
                let name = String::from_utf8_lossy(name).into_owned();
                let caller_has = calling.is_some_and(|c| !annotations_named(c, &[name.as_str()]).is_empty());
                let message = match name.as_str() {
                    "Transactional" if caller_has => {
                        let own = annotation_value(annotation, "propagation").is_some_and(|v| {
                            let text = v.text();
                            OWN_TRANSACTION.iter().any(|p| text.ends_with(p.as_bytes()))
                        });
                        if !own {
                            continue;
                        }
                        "this call bypasses the proxy, so the called method joins the caller's transaction instead of the separate one its `@Transactional` asks for"
                    }
                    "Transactional" => {
                        "this call bypasses the proxy, so the `@Transactional` of the called method does not apply to it"
                    }
                    "Async" | "Retryable" if caller_has => continue,
                    "Async" => {
                        "this call bypasses the proxy, so the `@Async` method runs synchronously on the calling thread"
                    }
                    "Retryable" => {
                        "this call bypasses the proxy, so a failure of the `@Retryable` method is not retried"
                    }
                    _ => {
                        "this call bypasses the proxy, so the cache annotation of the called method does not apply to it"
                    }
                };
                found.push((node, annotation, message));
                break;
            }
        }
        for (node, annotation, message) in found {
            cx.report(node, message)
                .label(annotation, "applied by a proxy only to calls from other beans")
                .note("call the method through the bean itself, or move it to another bean")
                .emit();
        }
    }
}

/// The method a call of `name` with `arity` arguments selects, when every method of that
/// name and arity is proxied and none of them takes variable arguments.
fn only_target<'a>(
    class: SyntaxNode<'a>,
    name: &[u8],
    arity: usize,
    candidates: &[SyntaxNode<'a>],
) -> Option<SyntaxNode<'a>> {
    let mut same = decl::members(class).filter(|m| m.kind() == METHOD_DECL && decl::name(*m) == Some(name));
    let mut target = None;
    let all_fit = same.all(|m| {
        let params = decl::parameters(m);
        if params.iter().any(|p| p.child_token(DOT3).is_some()) {
            return false;
        }
        if params.len() != arity {
            return true;
        }
        if candidates.contains(&m) {
            target.get_or_insert(m);
            true
        } else {
            false
        }
    });
    target.filter(|_| all_fit)
}

/// The method, constructor or initializer of `class` that contains `node`.
fn enclosing_member<'a>(node: SyntaxNode<'a>, class: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    node.ancestors().take_while(|a| *a != class).find(|a| {
        [METHOD_DECL, CONSTRUCTOR_DECL, INITIALIZER].contains(&a.kind())
            && a.parent().is_some_and(|p| p.kind() == CLASS_BODY)
    })
}
