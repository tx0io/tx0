use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    ARG_LIST, CALL_EXPR, CLASS_SPEC, DECLARATION, FIELD_EXPR, FUNCTION_DEF, INIT_DECLARATOR,
    INITIALIZER_LIST, LAMBDA_EXPR, NAME_REF, QUALIFIED_NAME, SPECIFIERS, THIS_KW,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::cxx::{arguments, body, class_name, declarator_name, function_declarator, last_name, std_type};
use crate::syntax::unparen;

/// `std::lock_guard<std::mutex> lock(m_); ... refresh();` where `refresh` takes the same
/// lock: a `std::mutex` that the calling thread already holds must not be locked again.
/// The behaviour is undefined and in practice the thread waits for itself forever.
///
/// ```cpp
/// void Cache::put(Key k, Value v) {
///     std::lock_guard<std::mutex> lock(mutex_);
///     map_[k] = v;
///     trim();          // trim() also locks mutex_
/// }
/// ```
///
/// The rule looks at member functions that hold a lock of `std::lock_guard`,
/// `std::unique_lock` or `std::scoped_lock` on a mutex the file declares as `std::mutex`,
/// `std::timed_mutex` or `std::shared_mutex`, and reports, later in the block of the lock,
/// a second lock of the same mutex or a call of a member function of the same class whose
/// definition in the file locks it. Functions that unlock or that defer or adopt the lock
/// are left alone, and so are calls inside lambdas, which may run later.
pub(crate) struct MutexLockedTwice(RuleInfo);

impl MutexLockedTwice {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutex-locked-twice",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency", "cwe-667"],
            "a mutex that is not recursive is locked again by the thread that holds it",
        ))
    }
}

impl Default for MutexLockedTwice {
    fn default() -> Self {
        Self::new()
    }
}

/// A lock that a function takes: the mutex's name and the declaration of the lock.
struct Lock<'a> {
    mutex: Vec<u8>,
    node: SyntaxNode<'a>,
}

/// A member function: its class, its name, its definition and the locks it takes.
type Function<'a> = (&'a [u8], &'a [u8], SyntaxNode<'a>, Vec<Lock<'a>>);

impl Rule for MutexLockedTwice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("mutex") || !cx.text_has("lock") {
            return;
        }
        let mutexes = mutexes(cx);
        if mutexes.is_empty() {
            return;
        }
        // The member functions of the file with the class they belong to and their locks.
        let mut functions: Vec<Function<'_>> = Vec::new();
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some((class, name)) = member_of(def) else { continue };
            let Some(block) = body(def) else { continue };
            if block
                .tokens()
                .any(|t| matches!(t.text(), b"unlock" | b"defer_lock" | b"adopt_lock" | b"try_to_lock"))
            {
                continue;
            }
            let locks = locks(cx, block, &mutexes);
            functions.push((class, name, def, locks));
        }
        let scopes = crate::scope::Scopes::of(cx);
        let mut found: Vec<(SyntaxNode<'_>, String, Option<String>)> = Vec::new();
        for (class, _, def, locks) in &functions {
            for lock in locks {
                let Some(scope) = lock.node.parent() else { continue };
                let start = lock.node.text_range().end;
                for node in scope.descendants().filter(|n| n.text_range().start >= start) {
                    if node.ancestors().take_while(|a| a != &scope).any(|a| a.kind() == LAMBDA_EXPR) {
                        continue;
                    }
                    if node.kind() == DECLARATION
                        && lock_of(cx, node, &mutexes).as_deref() == Some(&lock.mutex[..])
                    {
                        found.push((node, String::from_utf8_lossy(&lock.mutex).into_owned(), None));
                        continue;
                    }
                    let Some(callee) = called_member(node) else { continue };
                    let locking = functions.iter().find(|(c, n, d, l)| {
                        c == class && *n == callee && d != def && l.iter().any(|o| o.mutex == lock.mutex)
                    });
                    // An overload of the name that does not lock may be the one called.
                    let overloads =
                        functions.iter().filter(|(c, n, _, _)| c == class && *n == callee).count();
                    if locking.is_some() && overloads == 1 {
                        found.push((
                            node,
                            String::from_utf8_lossy(&lock.mutex).into_owned(),
                            Some(String::from_utf8_lossy(callee).into_owned()),
                        ));
                    }
                }
            }
        }
        found.retain(|(n, _, _)| as_written(&scopes, *n));
        found.sort_by_key(|(n, _, _)| n.text_range().start);
        found.dedup_by_key(|(n, _, _)| n.text_range().start);
        for (node, mutex, callee) in found {
            let message = match callee {
                Some(f) => format!("`{f}` locks `{mutex}`, which is already locked here"),
                None => format!("`{mutex}` is locked again while this function holds it"),
            };
            cx.report(node, message)
                .note("locking a mutex that is not recursive twice in one thread is undefined; it usually never returns")
                .emit();
        }
    }
}

/// The names of the variables and members the file declares as a mutex that is not
/// recursive.
fn mutexes<'a>(cx: &Context<'a>) -> Vec<&'a [u8]> {
    let mut out = Vec::new();
    for declaration in cx.nodes_of(DECLARATION) {
        if std_type(
            cx,
            declaration.child(SPECIFIERS),
            &["mutex", "timed_mutex", "shared_mutex", "shared_timed_mutex"],
        )
        .is_none()
        {
            continue;
        }
        for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
            if let Some(name) = init.first_child().filter(|d| d.kind() == tx0_cpp::kind::NAME) {
                out.push(name.text());
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    // A name declared also as something else may be another variable.
    out
}

/// The class and name of a member function definition: in the body of a class, or
/// defined outside it as `Class::name`.
fn member_of(def: SyntaxNode<'_>) -> Option<(&[u8], &[u8])> {
    let name = declarator_name(function_declarator(def)?)?;
    if name.kind() == QUALIFIED_NAME {
        let segments: Vec<_> = name.children().filter(|c| c.kind() != tx0_cpp::kind::COLON2).collect();
        let [.., class, _] = segments.as_slice() else { return None };
        return Some((last_name(*class)?.0, last_name(name)?.0));
    }
    let class = def
        .ancestors()
        .find(|a| a.kind() == CLASS_SPEC || a.kind() == FUNCTION_DEF || a.kind() == LAMBDA_EXPR)?;
    (class.kind() == CLASS_SPEC).then_some(())?;
    Some((class_name(class)?, last_name(name)?.0))
}

/// The locks of mutexes among `mutexes` that a function body declares.
fn locks<'a>(cx: &Context<'_>, block: SyntaxNode<'a>, mutexes: &[&[u8]]) -> Vec<Lock<'a>> {
    block
        .descendants()
        .filter(|n| n.kind() == DECLARATION)
        .filter(|n| !n.ancestors().take_while(|a| a != &block).any(|a| a.kind() == LAMBDA_EXPR))
        .filter_map(|n| lock_of(cx, n, mutexes).map(|mutex| Lock { mutex, node: n }))
        .collect()
}

/// The mutex a declaration locks: `std::lock_guard<std::mutex> lock(m)` with `m` or
/// `this->m` one of `mutexes`, and a lock of one mutex only.
fn lock_of(cx: &Context<'_>, declaration: SyntaxNode<'_>, mutexes: &[&[u8]]) -> Option<Vec<u8>> {
    std_type(cx, declaration.child(SPECIFIERS), &["lock_guard", "unique_lock", "scoped_lock"])?;
    let init = declaration.child(INIT_DECLARATOR)?;
    let list = init.children().find(|c| c.kind() == ARG_LIST || c.kind() == INITIALIZER_LIST)?;
    let values = arguments(list)?;
    let [value] = values.as_slice() else { return None };
    let value = unparen(*value);
    let name = match value.kind() {
        k if k == NAME_REF => value,
        k if k == FIELD_EXPR && value.first_child()?.first_token()?.kind() == THIS_KW => {
            value.children().nth(1)?
        }
        _ => return None,
    };
    let text = name.text();
    mutexes.binary_search(&text).is_ok().then(|| text.to_vec())
}

/// The name of the member function a call calls on the same object: `f()` or `this->f()`.
fn called_member(node: SyntaxNode<'_>) -> Option<&[u8]> {
    if node.kind() != CALL_EXPR {
        return None;
    }
    let callee = node.first_child()?;
    let name = match callee.kind() {
        k if k == NAME_REF => callee,
        k if k == FIELD_EXPR && callee.first_child()?.first_token()?.kind() == THIS_KW => {
            callee.children().nth(1)?
        }
        _ => return None,
    };
    Some(name.first_token()?.text())
}
