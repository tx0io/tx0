use std::collections::{BTreeMap, BTreeSet};

use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    BLOCK, CLASS_BODY, CLASS_LITERAL, CONSTRUCTOR_DECL, DECLARATOR, EXPR_STMT, FIELD_ACCESS, FIELD_DECL,
    FINALLY_CLAUSE, LAMBDA_EXPR, METHOD_CALL, METHOD_DECL, NAME_REF, PARAM_LIST, PRIVATE_KW, STATIC_KW,
    SYNCHRONIZED_KW, SYNCHRONIZED_STMT, THIS_EXPR, TRY_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::{NodeId, SyntaxNode};

use super::info;
use super::support::name_of;
use crate::decl::has_modifier;
use crate::syntax::{Call, unparen};

/// `transfer` takes `lockA` then `lockB`, `refund` takes `lockB` then `lockA`: two threads,
/// one in each method, can each hold the lock the other waits for, and both wait forever.
///
/// Per class, every acquisition of a lock is recorded with the locks already held: a
/// `synchronized` block or method, or `lock()` on a field, which holds the lock for the
/// rest of its block or up to `unlock()`. Calls of methods of the same object (no receiver
/// or `this`) take the locks the callee takes, found by a fixed point over the methods of
/// the class, so the two orders may be one or more calls apart. Locks are named by what
/// they are: `this`, a field of the class, `X.class` or a static field of another class;
/// locks held in local variables or parameters, whose identity is not known, are left out.
/// A pair of opposite orders is reported unless both are taken under a third lock that
/// serialises them. Taking a lock that is already held is reentrant and orders nothing: held
/// in the method itself, or by every caller of a private method that the class calls only
/// where it can see the locks.
pub(crate) struct LockOrderInversion(RuleInfo);

impl LockOrderInversion {
    pub(crate) fn new() -> Self {
        Self(info(
            "lock-order-inversion",
            Tier::All,
            Level::Error,
            &["bug", "concurrency"],
            "two methods take the same two locks in opposite orders, so two threads can deadlock",
        ))
    }
}

/// One acquisition: the lock, the locks held at that point, and where.
#[derive(Clone, Debug)]
struct Acquire {
    lock: String,
    held: Vec<String>,
    node: NodeId,
    /// The method it is in.
    method: String,
    /// Whether the lock is already held there, by the method itself or by every caller of a
    /// private method: taking it again is reentrant and orders nothing.
    reentrant: bool,
}

/// What one method does with locks: acquisitions directly in it, and calls of methods of
/// the same object with the locks held around them.
#[derive(Default, Debug)]
struct Method {
    name: String,
    direct: Vec<(String, Vec<String>, NodeId)>,
    calls: Vec<(usize, Vec<String>, NodeId)>,
    /// The locks it calls `unlock()` on, which it may take again without holding them.
    released: BTreeSet<String>,
}

/// The name of the lock an expression denotes, or `None` when its identity is not known.
fn lock_name(expr: SyntaxNode<'_>, class: &str, fields: &BTreeSet<String>) -> Option<String> {
    let expr = unparen(expr);
    let kind = expr.kind();
    if kind == THIS_EXPR && expr.children().next().is_none() {
        return Some("this".to_owned());
    }
    if kind == CLASS_LITERAL {
        return Some(String::from_utf8_lossy(expr.text()).replace(char::is_whitespace, ""));
    }
    if kind == NAME_REF {
        let name = String::from_utf8_lossy(expr.text()).into_owned();
        return fields.contains(&name).then(|| format!("{class}.{name}"));
    }
    if kind == FIELD_ACCESS {
        let base = expr.first_child()?;
        let field = String::from_utf8_lossy(expr.last_token()?.text()).into_owned();
        if base.kind() == THIS_EXPR && base.children().next().is_none() {
            return fields.contains(&field).then(|| format!("{class}.{field}"));
        }
        // A static field of a type, written with the type's name.
        let text = String::from_utf8_lossy(base.text()).into_owned();
        if base.kind() == NAME_REF && text.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Some(format!("{text}.{field}"));
        }
    }
    None
}

struct Walker<'f> {
    class: String,
    fields: &'f BTreeSet<String>,
    method: Method,
    by_name: &'f BTreeMap<(String, usize), Option<usize>>,
}

impl Walker<'_> {
    /// Walks a statement or expression with the locks held.
    fn walk(&mut self, node: SyntaxNode<'_>, held: &mut Vec<String>) {
        let kind = node.kind();
        if kind == LAMBDA_EXPR || kind == CLASS_BODY {
            // Runs later, maybe on another thread, with none of these locks.
            return;
        }
        if kind == SYNCHRONIZED_STMT {
            let monitor = node.children().find(|c| c.kind() != BLOCK);
            let lock = monitor.and_then(|m| lock_name(m, &self.class, self.fields));
            if let Some(m) = monitor {
                self.walk(m, held);
            }
            if let Some(lock) = &lock {
                // Reported at the monitor, whose text does not change with the block.
                let at = monitor.map_or(node.id(), SyntaxNode::id);
                self.method.direct.push((lock.clone(), held.clone(), at));
                held.push(lock.clone());
            }
            if let Some(block) = node.child(BLOCK) {
                self.walk(block, held);
            }
            if lock.is_some() {
                held.pop();
            }
            return;
        }
        if kind == BLOCK {
            let depth = held.len();
            self.statements(node.children(), held, depth);
            held.truncate(depth);
            return;
        }
        if kind == METHOD_CALL
            && let Some(call) = Call::of(node)
            && call.receiver.is_none_or(|r| r.kind() == THIS_EXPR && r.children().next().is_none())
        {
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            if let Some(Some(target)) = self.by_name.get(&(name, call.arg_count())) {
                self.method.calls.push((*target, held.clone(), node.id()));
            }
        }
        for child in node.children() {
            self.walk(child, held);
        }
    }

    /// Walks the statements of a block whose locks start at `held[depth]`.
    fn statements<'a>(
        &mut self,
        stmts: impl Iterator<Item = SyntaxNode<'a>>,
        held: &mut Vec<String>,
        depth: usize,
    ) {
        for stmt in stmts {
            if let Some(lock) = self.lock_call(stmt, "lock") {
                self.method.direct.push((lock.clone(), held.clone(), stmt.id()));
                held.push(lock);
                continue;
            }
            if let Some(lock) = self.lock_call(stmt, "unlock") {
                if let Some(i) = held[depth..].iter().rposition(|h| *h == lock) {
                    held.remove(depth + i);
                }
                self.method.released.insert(lock);
                continue;
            }
            // `lock(); try { ... } finally { unlock(); signal(); }` holds the lock through the
            // `try` and up to the `unlock()` of the `finally` block, which runs in the same
            // block as the `lock()`.
            if stmt.kind() == TRY_STMT
                && let Some(fin) = stmt.child(FINALLY_CLAUSE).and_then(|f| f.child(BLOCK))
            {
                for part in stmt.children().filter(|c| c.kind() != FINALLY_CLAUSE) {
                    self.walk(part, held);
                }
                self.statements(fin.children(), held, depth);
                continue;
            }
            self.walk(stmt, held);
        }
    }

    /// The lock of a statement `x.lock()` or `x.unlock()`, for `method`.
    fn lock_call(&self, stmt: SyntaxNode<'_>, method: &str) -> Option<String> {
        if stmt.kind() != EXPR_STMT {
            return None;
        }
        let call = Call::of(stmt.first_child()?)?;
        if !call.named(method) || call.arg_count() != 0 {
            return None;
        }
        lock_name(call.receiver?, &self.class, self.fields)
    }
}

/// Whether two locks are the read and the write lock of one `ReadWriteLock`, by their
/// names: `readLock` and `writeLock`, `dbReadLock` and `dbWriteLock`. Taking one inside the
/// other is a downgrade or an upgrade of one lock, not an order of two.
fn read_write_pair(a: &str, b: &str) -> bool {
    // The owner, as `ThemeReader` in `ThemeReader.readLock`, may contain the words too.
    let split = |s: &str| {
        let (owner, field) = s.rsplit_once('.').unwrap_or(("", s));
        (owner.to_owned(), field.to_ascii_lowercase())
    };
    let ((owner_a, a), (owner_b, b)) = (split(a), split(b));
    let strip = |s: &str| s.replacen("read", "", 1).replacen("write", "", 1);
    owner_a == owner_b
        && (a.contains("read") && b.contains("write") || a.contains("write") && b.contains("read"))
        && strip(&a) == strip(&b)
}

/// The locks held on entry to each method: for a private method that the class calls only
/// in ways it can see, the locks held at every one of its calls, with those held on entry to
/// the callers; none for any other method. A greatest fixed point, so that private methods
/// that call each other keep the locks of their outside callers.
fn entry_locks(class: SyntaxNode<'_>, methods: &[SyntaxNode<'_>], infos: &[Method]) -> Vec<BTreeSet<String>> {
    let mut callers: Vec<Vec<(usize, &Vec<String>)>> = vec![Vec::new(); methods.len()];
    for (i, m) in infos.iter().enumerate() {
        for (target, held, _) in &m.calls {
            callers[*target].push((i, held));
        }
    }
    // A private method named anywhere else, as in a lambda, a method reference or a nested
    // class, may run without the locks of its visible calls.
    let mentions = |name: &str| class.tokens().filter(|t| t.text() == name.as_bytes()).count();
    let known: Vec<bool> = methods
        .iter()
        .enumerate()
        .map(|(i, m)| {
            m.kind() == METHOD_DECL
                && has_modifier(*m, PRIVATE_KW)
                && !callers[i].is_empty()
                && name_of(*m).is_some_and(|n| mentions(n) == callers[i].len() + 1)
        })
        .collect();
    let all: BTreeSet<String> =
        infos.iter().flat_map(|m| m.direct.iter().map(|(l, _, _)| l.clone())).collect();
    let mut entry: Vec<BTreeSet<String>> =
        known.iter().map(|k| if *k { all.clone() } else { BTreeSet::new() }).collect();
    loop {
        let mut changed = false;
        for t in 0..methods.len() {
            if !known[t] {
                continue;
            }
            let mut common: Option<BTreeSet<String>> = None;
            for (caller, held) in &callers[t] {
                let at: BTreeSet<String> =
                    held.iter().cloned().chain(entry[*caller].iter().cloned()).collect();
                common = Some(match common {
                    None => at,
                    Some(c) => c.intersection(&at).cloned().collect(),
                });
            }
            let common = common.unwrap_or_default();
            if common != entry[t] {
                entry[t] = common;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    entry
}

/// The acquisitions of a class, with those inside calls of its own methods.
fn acquisitions(class: SyntaxNode<'_>, class_name: &str) -> Vec<Acquire> {
    let members: Vec<SyntaxNode<'_>> = class.children().collect();
    let fields: BTreeSet<String> = members
        .iter()
        .filter(|m| m.kind() == FIELD_DECL)
        .flat_map(|f| f.children().filter(|d| d.kind() == DECLARATOR))
        .filter_map(|d| name_of(d).map(str::to_owned))
        .collect();
    let methods: Vec<SyntaxNode<'_>> =
        members.iter().copied().filter(|m| m.kind() == METHOD_DECL || m.kind() == CONSTRUCTOR_DECL).collect();
    let mut by_name: BTreeMap<(String, usize), Option<usize>> = BTreeMap::new();
    for (i, m) in methods.iter().enumerate() {
        if m.kind() != METHOD_DECL {
            continue;
        }
        let Some(name) = name_of(*m) else { continue };
        let arity = m.child(PARAM_LIST).map_or(0, |p| p.children().count());
        by_name.entry((name.to_owned(), arity)).and_modify(|e| *e = None).or_insert(Some(i));
    }
    let mut infos = Vec::new();
    for m in &methods {
        let mut w = Walker {
            class: class_name.to_owned(),
            fields: &fields,
            method: Method::default(),
            by_name: &by_name,
        };
        name_of(*m).unwrap_or("the constructor").clone_into(&mut w.method.name);
        let mut held = Vec::new();
        if m.kind() == METHOD_DECL && has_modifier(*m, SYNCHRONIZED_KW) {
            let lock =
                if has_modifier(*m, STATIC_KW) { format!("{class_name}.class") } else { "this".to_owned() };
            let at = m.child(tx0_java::kind::NAME).map_or(m.id(), SyntaxNode::id);
            w.method.direct.push((lock.clone(), Vec::new(), at));
            held.push(lock);
        }
        if let Some(body) = m.child(BLOCK) {
            w.walk(body, &mut held);
        }
        infos.push(w.method);
    }
    // The locks each method takes, directly or through calls: a fixed point.
    let mut takes: Vec<BTreeSet<String>> =
        infos.iter().map(|m| m.direct.iter().map(|(l, _, _)| l.clone()).collect()).collect();
    loop {
        let mut changed = false;
        for i in 0..infos.len() {
            let more: BTreeSet<String> =
                infos[i].calls.iter().flat_map(|(t, _, _)| takes[*t].iter().cloned()).collect();
            for l in more {
                changed |= takes[i].insert(l);
            }
        }
        if !changed {
            break;
        }
    }
    let entry = entry_locks(class, &methods, &infos);
    let mut out = Vec::new();
    for (i, m) in infos.iter().enumerate() {
        // A lock the method releases, as `unlock(); wait(); lock();` does, is not held when it
        // takes it again, whatever its callers hold.
        let held_on = |lock: &str, held: &[String]| {
            held.iter().any(|h| h == lock) || (entry[i].contains(lock) && !m.released.contains(lock))
        };
        for (lock, held, node) in &m.direct {
            out.push(Acquire {
                lock: lock.clone(),
                held: held.clone(),
                node: *node,
                method: m.name.clone(),
                reentrant: held_on(lock, held),
            });
        }
        for (target, held, node) in &m.calls {
            if held.is_empty() {
                continue;
            }
            for lock in &takes[*target] {
                out.push(Acquire {
                    lock: lock.clone(),
                    held: held.clone(),
                    node: *node,
                    method: m.name.clone(),
                    reentrant: held_on(lock, held),
                });
            }
        }
    }
    out
}

impl Rule for LockOrderInversion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("synchronized") && !text.contains(".lock()") {
            return;
        }
        let tree = cx.tree();
        let mut found: Vec<(NodeId, NodeId, String, String, String)> = Vec::new();
        for body in cx.nodes_of(CLASS_BODY) {
            let Some(class) = body.parent() else { continue };
            let class_name = name_of(class).unwrap_or("").to_owned();
            if class_name.is_empty() {
                continue;
            }
            let all = acquisitions(body, &class_name);
            let mut reported: BTreeSet<(String, String)> = BTreeSet::new();
            for a in &all {
                if a.reentrant {
                    continue;
                }
                for outer in &a.held {
                    if *outer == a.lock || read_write_pair(outer, &a.lock) {
                        continue;
                    }
                    let key = if *outer < a.lock {
                        (outer.clone(), a.lock.clone())
                    } else {
                        (a.lock.clone(), outer.clone())
                    };
                    if reported.contains(&key) {
                        continue;
                    }
                    // The opposite order, elsewhere, not serialised by a common third lock.
                    let opposite = all.iter().find(|b| {
                        b.lock == *outer
                            && b.held.contains(&a.lock)
                            && !b.reentrant
                            && b.node != a.node
                            && !a.held.iter().any(|g| g != outer && g != &a.lock && b.held.contains(g))
                    });
                    let Some(b) = opposite else { continue };
                    reported.insert(key);
                    found.push((a.node, b.node, outer.clone(), a.lock.clone(), b.method.clone()));
                }
            }
        }
        found.sort_by_key(|f| tree.node(f.0).text_range().start);
        for (first, second, outer, inner, method) in found {
            let node = tree.node(first);
            let other = tree.node(second);
            cx.report(node, format!("`{inner}` is taken here while `{outer}` is held, and `{method}` takes them in the opposite order"))
                .label(other, "the opposite order")
                .note("two threads, one on each path, can each hold the lock the other waits for; take the locks in one order everywhere")
                .emit();
        }
    }
}
