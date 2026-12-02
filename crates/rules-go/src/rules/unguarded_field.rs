use std::collections::{BTreeMap, BTreeSet};

use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    ASSIGN_STMT, BLOCK, CASE_CLAUSE, COMM_CLAUSE, DEFER_STMT, EXPR_LIST, EXPR_STMT, FIELD_DECL, FUNC_DECL,
    FUNC_LIT, GO_STMT, IDENT, INC_DEC_STMT, INDEX_EXPR, NAME, PARAM_DECL, RECEIVER, SELECTOR_EXPR,
    STRUCT_TYPE, TYPE_SPEC,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::{NodeId, SyntaxNode};

use super::info;
use crate::syntax::{arguments, method_call, statement_call, unparen};

/// ```go
/// func (c *Cache) Put(k string, v []byte) {
///     c.mu.Lock()
///     c.items[k] = v
///     c.mu.Unlock()
/// }
///
/// func (c *Cache) Len() int {
///     return len(c.items) // read without c.mu
/// }
/// ```
/// A field that one method writes while holding the struct's mutex is shared between
/// goroutines; reading or writing it elsewhere without the mutex is a data race, which the
/// race detector reports only when a test happens to run both at once.
///
/// Per struct of the file with a `sync.Mutex` or `sync.RWMutex` field (named or embedded),
/// the accesses of its methods to the other fields are recorded with the mutexes held:
/// after `Lock` or `RLock` on the receiver's mutex, up to `Unlock` or `RUnlock` in the same
/// block, or to the end of the method after a deferred unlock. Reported is an access
/// without any of the struct's mutexes to a field that some method writes with one held,
/// in a method that is responsible for its own locking: an exported method whose comment
/// does not say that the caller holds a lock, or an unexported one that the file calls
/// without the mutex. Unexported methods that the file never calls, or calls only with the
/// mutex held, and methods named `...Locked` are assumed to run with it held, in the style of `RacerD` (Blackshear et al. 2018),
/// which reports only on classes that show by their own locking that they are shared.
/// Only a write after `Lock` in the writing method itself counts as one made with the mutex
/// held. Methods named `init...`, `setup...` or `reset`, which set an object up or reset it
/// for reuse before it is shared, are left out. Fields of `sync/atomic` types, channels and
/// mutexes are left out, and so are function literals, which may run on another goroutine
/// with locks of their own. An access that comes after a call on the receiver of a method
/// that locks the mutex, as a read of a field after `c.Start()`, is ordered after that
/// method's writes and is left alone.
pub(crate) struct UnguardedField(RuleInfo);

impl UnguardedField {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "unguarded-field",
            Tier::All,
            Level::Warning,
            &["bug", "concurrency"],
            "a struct field that is written under the struct's mutex is accessed elsewhere without it",
        );
        info.version = 2;
        Self(info)
    }
}

/// A struct of the file: its mutex fields (`""` for an embedded one) and its other fields.
#[derive(Default, Debug)]
struct Shape {
    mutexes: BTreeSet<String>,
    fields: BTreeSet<String>,
}

/// One access of a method to a field of its receiver.
#[derive(Debug)]
struct Access {
    field: String,
    method: String,
    node: NodeId,
    guarded: bool,
    write: bool,
    /// Where the access starts in the text.
    start: u32,
}

fn text(node: SyntaxNode<'_>) -> String {
    String::from_utf8_lossy(node.text()).replace(char::is_whitespace, "")
}

fn shapes(cx: &Context<'_>) -> BTreeMap<String, Shape> {
    let mut out = BTreeMap::new();
    for spec in cx.nodes_of(TYPE_SPEC) {
        let Some(st) = spec.children().find(|c| c.kind() == STRUCT_TYPE) else { continue };
        let Some(name) = spec.child_token(IDENT) else { continue };
        let mut shape = Shape::default();
        for field in st.children().filter(|f| f.kind() == FIELD_DECL) {
            let names: Vec<String> = field
                .child_tokens()
                .filter(|t| t.kind() == IDENT)
                .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                .collect();
            let ty = field.children().last().map(text).unwrap_or_default();
            let ty = ty.trim_start_matches('*');
            let mutex = ty == "sync.Mutex" || ty == "sync.RWMutex";
            if names.is_empty() {
                if mutex {
                    shape.mutexes.insert(String::new());
                }
                continue;
            }
            let exempt = mutex
                || ty.starts_with("atomic.")
                || ty.starts_with("sync.")
                || ty.starts_with("chan")
                || ty.starts_with("<-chan");
            for n in names {
                if mutex {
                    shape.mutexes.insert(n);
                } else if !exempt {
                    shape.fields.insert(n);
                }
            }
        }
        if !shape.mutexes.is_empty() {
            out.insert(String::from_utf8_lossy(name.text()).into_owned(), shape);
        }
    }
    out
}

/// The mutex a statement locks or unlocks on the receiver: `(name, true)` for `Lock` and
/// `RLock`, `(name, false)` for `Unlock` and `RUnlock`.
fn lock_op(stmt: SyntaxNode<'_>, receiver: &str, shape: &Shape) -> Option<(String, bool)> {
    let call = statement_call(stmt)?;
    let (target, method) = method_call(call)?;
    if !arguments(call).is_empty() {
        return None;
    }
    let target = unparen(target);
    let name = if target.kind() == NAME && text(target) == receiver {
        String::new()
    } else if target.kind() == SELECTOR_EXPR
        && target.first_child().is_some_and(|b| b.kind() == NAME && text(b) == receiver)
    {
        String::from_utf8_lossy(target.child_token(IDENT)?.text()).into_owned()
    } else {
        return None;
    };
    if !shape.mutexes.contains(&name) {
        return None;
    }
    match method {
        b"Lock" | b"RLock" => Some((name, true)),
        b"Unlock" | b"RUnlock" => Some((name, false)),
        _ => None,
    }
}

struct Walk<'s> {
    receiver: String,
    method: String,
    shape: &'s Shape,
    accesses: Vec<Access>,
    /// Calls of methods on the receiver: the method, whether a mutex is held, and where the
    /// call starts in the text.
    calls: Vec<(String, bool, u32)>,
    /// Whether the method locks one of the struct's mutexes.
    locks: bool,
}

impl Walk<'_> {
    fn block(&mut self, block: SyntaxNode<'_>, held: &BTreeSet<String>) {
        let mut held = held.clone();
        for stmt in block.children() {
            if stmt.kind() == DEFER_STMT {
                // A deferred unlock keeps the mutex held to the end.
                continue;
            }
            if let Some((name, lock)) = lock_op(stmt, &self.receiver, self.shape) {
                if stmt.kind() == EXPR_STMT {
                    if lock {
                        self.locks = true;
                        held.insert(name);
                    } else {
                        held.remove(&name);
                    }
                }
                continue;
            }
            self.node(stmt, &held);
        }
    }

    fn node(&mut self, node: SyntaxNode<'_>, held: &BTreeSet<String>) {
        let kind = node.kind();
        if kind == FUNC_LIT || kind == GO_STMT {
            return;
        }
        // The statements of a `case` of a `switch` or a `select` are a block of their own.
        if kind == BLOCK || kind == CASE_CLAUSE || kind == COMM_CLAUSE {
            self.block(node, held);
            return;
        }
        if kind == SELECTOR_EXPR
            && let Some(base) = node.first_child()
            && base.kind() == NAME
            && text(base) == self.receiver
            && let Some(field) = node.child_token(IDENT)
        {
            let field = String::from_utf8_lossy(field.text()).into_owned();
            if self.shape.fields.contains(&field) {
                self.accesses.push(Access {
                    field,
                    method: self.method.clone(),
                    node: node.id(),
                    guarded: !held.is_empty(),
                    write: written(node),
                    start: node.text_range().start,
                });
            }
        }
        if let Some((target, method)) = method_call(node)
            && unparen(target).kind() == NAME
            && text(unparen(target)) == self.receiver
        {
            self.calls.push((
                String::from_utf8_lossy(method).into_owned(),
                !held.is_empty(),
                node.text_range().start,
            ));
        }
        for child in node.children() {
            self.node(child, held);
        }
    }
}

/// Whether a selector is written: assigned, incremented, or indexed on the left of an
/// assignment, as `s.m[k] = v` writes the map.
fn written(selector: SyntaxNode<'_>) -> bool {
    let mut node = selector;
    while let Some(parent) = node.parent() {
        if parent.kind() == INDEX_EXPR && parent.first_child() == Some(node) {
            node = parent;
            continue;
        }
        if parent.kind() == INC_DEC_STMT {
            return true;
        }
        if parent.kind() == EXPR_LIST
            && let Some(assign) = parent.parent()
            && assign.kind() == ASSIGN_STMT
        {
            return assign.first_child() == Some(parent);
        }
        return false;
    }
    false
}

impl Rule for UnguardedField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("sync.") {
            return;
        }
        let shapes = shapes(cx);
        if shapes.is_empty() {
            return;
        }
        let mut accesses: BTreeMap<String, Vec<Access>> = BTreeMap::new();
        // Methods whose comment says that the caller holds a lock.
        let mut assumes_lock: BTreeSet<String> = BTreeSet::new();
        let mut calls: BTreeMap<String, Vec<(String, bool)>> = BTreeMap::new();
        // Per type: methods that lock a mutex, and the calls each method makes on its
        // receiver, with where they start.
        let mut locking: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut calls_in: BTreeMap<(String, String), Vec<(String, u32)>> = BTreeMap::new();
        for func in cx.nodes_of(FUNC_DECL) {
            let Some(receiver) =
                func.child(RECEIVER).and_then(|r| r.descendants().find(|d| d.kind() == PARAM_DECL))
            else {
                continue;
            };
            let Some(rname) = receiver.child_token(IDENT) else { continue };
            let Some(ty) = receiver_type(receiver) else { continue };
            let Some(shape) = shapes.get(&ty) else { continue };
            let Some(body) = func.child(BLOCK) else { continue };
            let method = func
                .child_token(IDENT)
                .map(|t| String::from_utf8_lossy(t.text()).into_owned())
                .unwrap_or_default();
            if doc_assumes_lock(func) {
                assumes_lock.insert(format!("{ty}.{method}"));
            }
            let mut w = Walk {
                receiver: String::from_utf8_lossy(rname.text()).into_owned(),
                method,
                shape,
                accesses: Vec::new(),
                calls: Vec::new(),
                locks: false,
            };
            w.block(body, &BTreeSet::new());
            if w.locks {
                locking.entry(ty.clone()).or_default().insert(w.method.clone());
            }
            calls_in
                .entry((ty.clone(), w.method.clone()))
                .or_default()
                .extend(w.calls.iter().map(|(m, _, at)| (m.clone(), *at)));
            accesses.entry(ty.clone()).or_default().extend(w.accesses);
            calls.entry(ty).or_default().extend(w.calls.into_iter().map(|(m, held, _)| (m, held)));
        }
        let tree = cx.tree();
        let mut found = Vec::new();
        for (ty, list) in &accesses {
            // Methods assumed to run with the mutex held: unexported ones that the file calls
            // only with it held or not at all, those named so, and those whose comment says so.
            let sites = calls.get(ty).map(Vec::as_slice).unwrap_or_default();
            let locked: BTreeSet<&str> = list
                .iter()
                .map(|a| a.method.as_str())
                .filter(|m| {
                    let exported = m.starts_with(|c: char| c.is_ascii_uppercase());
                    let mine: Vec<bool> = sites.iter().filter(|(c, _)| c == m).map(|(_, g)| *g).collect();
                    (!exported && mine.iter().all(|g| *g))
                        || m.ends_with("Locked")
                        || m.ends_with("locked")
                        || assumes_lock.contains(&format!("{ty}.{m}"))
                })
                .collect();
            // Methods that set an object up or reset it for reuse run before it is shared.
            let setup = |m: &str| {
                let m = m.to_ascii_lowercase();
                m.starts_with("init") || m.starts_with("setup") || m == "reset"
            };
            // An access after a call of a method that takes the mutex, such as `Start`, sees what
            // that method wrote: the lock and unlock order the two.
            let guarded = |a: &Access| {
                a.guarded
                    || locked.contains(a.method.as_str())
                    || setup(&a.method)
                    || after_locking_call(&calls_in, locking.get(ty), ty, a)
            };
            let mut seen = BTreeSet::new();
            for a in list {
                if guarded(a) || !seen.insert((a.field.clone(), a.method.clone())) {
                    continue;
                }
                // Only a write after a `Lock` in the method itself shows that the field is shared.
                let Some(writer) = list.iter().find(|w| w.field == a.field && w.write && w.guarded) else {
                    continue;
                };
                found.push((a.node, writer.node, a.field.clone(), a.write, writer.method.clone()));
            }
        }
        found.sort_by_key(|f| tree.node(f.0).text_range().start);
        for (node, writer, field, write, method) in found {
            let what = if write { "written" } else { "read" };
            cx.report(
                tree.node(node),
                format!(
                    "`{field}` is {what} here without the mutex, but `{method}` writes it while holding it"
                ),
            )
            .label(tree.node(writer), "written with the mutex held")
            .note("an access without the mutex races with the locked write on another goroutine")
            .emit();
        }
    }
}

/// The type name of a receiver declaration, as `Cache` in `(c *Cache)` or `(c *Cache[K])`.
fn receiver_type(param: SyntaxNode<'_>) -> Option<String> {
    let ty = param.children().last()?;
    let t = ty.tokens().find(|t| t.kind() == IDENT)?;
    Some(String::from_utf8_lossy(t.text()).into_owned())
}

/// Whether the comment of a method says that the caller holds a lock.
fn doc_assumes_lock(func: SyntaxNode<'_>) -> bool {
    let doc: String = func
        .first_token()
        .into_iter()
        .flat_map(tx0_syntax::SyntaxToken::leading_trivia)
        .map(|p| String::from_utf8_lossy(p.text()).to_ascii_lowercase())
        .collect();
    ["lock", "held", "hold", "mutex"].iter().any(|w| doc.contains(w))
}

/// Whether an access comes after a call, in the same method, of a method of the type that
/// locks one of its mutexes.
fn after_locking_call(
    calls_in: &BTreeMap<(String, String), Vec<(String, u32)>>,
    locking: Option<&BTreeSet<String>>,
    ty: &str,
    access: &Access,
) -> bool {
    let Some(locking) = locking else { return false };
    calls_in
        .get(&(ty.to_owned(), access.method.clone()))
        .is_some_and(|list| list.iter().any(|(m, at)| *at < access.start && locking.contains(m)))
}
