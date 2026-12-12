use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARRAY_PATTERN, ARROW_FUNCTION, ASSIGN_EXPR, CALL_EXPR, DECLARATOR, FOR_IN_STMT, FOR_OF_STMT,
    FUNCTION_DECL, FUNCTION_EXPR, INDEX_EXPR, METHOD, NAME, NAME_REF, PARAM, VAR_DECL,
};

use super::{calls, info};
use crate::syntax::{operation, same_tokens, unparen};

/// ```text
/// function merge(target, source) {
///   for (const key in source) {
///     if (isObject(source[key])) merge(target[key], source[key]);
///     else target[key] = source[key];
///   }
/// }
/// ```
///
/// `JSON.parse('{"__proto__": {"isAdmin": true}}')` gives an object with an own key
/// `__proto__`. A deep merge that copies it reads `target["__proto__"]`, which is
/// `Object.prototype`, and writes `isAdmin` there, so every object of the program now has
/// it (CWE-1321). Skipping the keys `__proto__`, `constructor` and `prototype`, or merging
/// into objects made with `Object.create(null)`, prevents it.
///
/// Reported are functions that loop over the keys of an object, with `for-in`, or `for-of`
/// or `forEach` over `Object.keys` or `Object.entries`, and in that loop assign to an
/// element of an object at the key and call themselves with the element of the same object
/// at the key, which for `__proto__` is the prototype. A copy into a fresh object that
/// recurses into the source only is not affected, and neither is a loop that rewrites the
/// values of the object whose keys it goes through. Left alone are files
/// that mention `__proto__` anywhere, functions that mention the strings `"constructor"`
/// or `"prototype"`, `Object.create(null)`, `defineProperty`, a `Map`, a safe or unsafe key
/// or pollution, and test files.
pub(crate) struct MergeWithoutPrototypeGuard(RuleInfo);

impl MergeWithoutPrototypeGuard {
    pub(crate) fn new() -> Self {
        Self(info(
            "merge-without-prototype-guard",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-1321"],
            "a recursive merge copies every key, `__proto__` included, so input can change `Object.prototype`",
        ))
    }
}

impl Default for MergeWithoutPrototypeGuard {
    fn default() -> Self {
        Self::new()
    }
}

/// Words whose presence in the function shows that it deals with prototype keys.
const GUARDS: &[&str] = &[
    "\"constructor\"",
    "'constructor'",
    "\"prototype\"",
    "'prototype'",
    "Object.create(null)",
    "defineProperty",
    "Map(",
    "afeKey",
    "ollut",
];

/// The name a function is called by: its own, that of the variable or property it
/// initializes, or the method's.
fn function_name(function: SyntaxNode<'_>) -> Option<&[u8]> {
    let kind = function.kind();
    if kind == FUNCTION_DECL || kind == FUNCTION_EXPR || kind == METHOD {
        if let Some(name) = function.children().find(|c| c.kind() == NAME) {
            return Some(name.text());
        }
        if kind == METHOD {
            return crate::syntax::member_name_token(function).map(tx0_syntax::SyntaxToken::text);
        }
    }
    let parent = function.parent()?;
    if parent.kind() == DECLARATOR {
        return parent.first_child().filter(|n| n.kind() == NAME).map(SyntaxNode::text);
    }
    None
}

/// Whether a call lists the keys of an object: `Object.keys(o)` or `Object.entries(o)`.
fn lists_keys(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == CALL_EXPR
        && calls::callee(expr)
            .and_then(calls::path)
            .is_some_and(|p| p == [&b"Object"[..], b"keys"] || p == [&b"Object"[..], b"entries"])
}

/// The name of a key binding: a plain name, or the first element of an array pattern.
fn key_name(binding: SyntaxNode<'_>) -> Option<&[u8]> {
    if binding.kind() == NAME {
        return Some(binding.text());
    }
    if binding.kind() == ARRAY_PATTERN {
        return binding.descendants().find(|n| n.kind() == NAME).map(SyntaxNode::text);
    }
    None
}

/// The object whose keys a call of `Object.keys` or `Object.entries` lists.
fn listed(call: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    calls::args(unparen(call)).first().map(|a| unparen(*a))
}

/// The loops over keys of a function: the body of each, the name of its key and the object
/// whose keys it goes through.
fn key_loops(function: SyntaxNode<'_>) -> Vec<(SyntaxNode<'_>, &[u8], Option<SyntaxNode<'_>>)> {
    let mut out = Vec::new();
    for node in function.descendants() {
        let kind = node.kind();
        if kind == FOR_IN_STMT || kind == FOR_OF_STMT {
            let parts: Vec<_> = node.children().collect();
            let [head, iterated, body] = parts.as_slice() else { continue };
            if kind == FOR_OF_STMT && !lists_keys(*iterated) {
                continue;
            }
            let binding = if head.kind() == VAR_DECL {
                head.child(DECLARATOR).and_then(SyntaxNode::first_child)
            } else {
                None
            };
            let object = if kind == FOR_OF_STMT { listed(*iterated) } else { Some(unparen(*iterated)) };
            if let Some(name) = binding.and_then(key_name) {
                out.push((*body, name, object));
            }
        } else if kind == CALL_EXPR
            && calls::name(node) == Some(b"forEach")
            && calls::receiver(node).is_some_and(lists_keys)
            && let Some(callback) = calls::args(node).first().map(|a| unparen(*a))
            && (callback.kind() == ARROW_FUNCTION || callback.kind() == FUNCTION_EXPR)
        {
            let param = callback.descendants().find(|n| n.kind() == PARAM).and_then(SyntaxNode::first_child);
            let param = param.or_else(|| callback.first_child().filter(|c| c.kind() == NAME));
            if let (Some(name), Some(body)) = (param.and_then(key_name), callback.children().last()) {
                out.push((body, name, calls::receiver(node).and_then(listed)));
            }
        }
    }
    out
}

/// Whether an expression is an element at the key: `target[key]`.
fn at_key(expr: SyntaxNode<'_>, key: &[u8]) -> bool {
    let expr = unparen(expr);
    expr.kind() == INDEX_EXPR
        && expr.children().nth(1).map(unparen).is_some_and(|i| i.kind() == NAME_REF && i.text() == key)
}

impl Rule for MergeWithoutPrototypeGuard {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_IN_STMT, FOR_OF_STMT, CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // A file that names `__proto__` handles it, possibly in a list of keys declared apart.
        if cx.in_test_file() || tx0_rule::in_test_directory(cx.path()) || cx.text_has("__proto__") {
            return;
        }
        let mut found = Vec::new();
        let mut seen = std::collections::HashSet::new();
        // The names of the file's functions, so that only calls that may be recursive walk up
        // to their function: a chain of n calls is n levels deep.
        let names: std::collections::HashSet<&[u8]> = crate::syntax::FUNCTIONS
            .iter()
            .flat_map(|kind| cx.nodes_of(*kind))
            .filter_map(function_name)
            .collect();
        for call in cx.nodes_of(CALL_EXPR) {
            // The function the call is in, by name, possibly around callbacks.
            let Some(called) = calls::name(call).filter(|c| names.contains(c)) else { continue };
            let Some(function) = call
                .ancestors()
                .filter(|a| crate::syntax::FUNCTIONS.contains(&a.kind()))
                .find(|f| function_name(*f) == Some(called))
            else {
                continue;
            };
            if seen.contains(&function.id()) {
                continue;
            }
            let text = cx.text_of(function);
            if GUARDS.iter().any(|g| text.contains(g)) {
                seen.insert(function.id());
                continue;
            }
            for (body, key, object) in key_loops(function) {
                if !call.ancestors().any(|a| a == body) {
                    continue;
                }
                // The objects the loop writes elements of at the key.
                let targets: Vec<_> = body
                    .descendants()
                    .filter(|n| n.kind() == ASSIGN_EXPR)
                    .filter_map(operation)
                    .filter(|o| o.operator == "=" && at_key(o.left, key))
                    .filter_map(|o| unparen(o.left).first_child())
                    // An object whose own keys the loop goes through holds `__proto__` as an
                    // own key, if at all, and reading it gives that value.
                    .filter(|t| object.is_none_or(|o| !same_tokens(unparen(*t), o)))
                    .collect();
                // The call goes into an element of such an object: for `__proto__`, into
                // `Object.prototype`.
                let into_target = calls::args(call).iter().any(|a| {
                    std::iter::once(*a).chain(a.descendants()).any(|n| {
                        at_key(n, key)
                            && n.first_child()
                                .is_some_and(|o| targets.iter().any(|t| same_tokens(unparen(o), unparen(*t))))
                    })
                });
                if into_target {
                    seen.insert(function.id());
                    found.push(call);
                    break;
                }
            }
        }
        for call in found {
            cx.report(call, "this merge copies every key into the target, so a `__proto__` key in the source reaches `Object.prototype`")
                .note("skip the keys `__proto__`, `constructor` and `prototype`, or merge into `Object.create(null)`")
                .emit();
        }
    }
}
