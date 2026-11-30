use tx0_c::kind::{AMP, CALL_EXPR, FUNCTION_DEF, NAME_REF, PREFIX_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::parts::text;
use super::{as_written, info, library_function};
use crate::facts::{Calls, function_of};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::unparen;

/// One function locks `a` and then `b` while it holds `a`, another locks `b` and then `a`:
/// when two threads run them at once, each can hold the mutex the other waits for, and both
/// wait forever. Every path should take the mutexes in the same order.
///
/// The mutexes must be variables at file scope or static ones, locked by their address, and
/// both orders must be taken in the same file. A mutex counts as held from its lock to the
/// next unlock of it in the text of the function; `trylock`, which does not wait, does not
/// count.
pub(crate) struct LockOrderInversion(RuleInfo);

impl LockOrderInversion {
    pub(crate) fn new() -> Self {
        Self(info(
            "lock-order-inversion",
            Tier::Strict,
            Level::Warning,
            &["bug", "concurrency", "cwe-833"],
            "two mutexes are locked in one order in one place and in the other order in another, which can deadlock",
        ))
    }
}

impl Default for LockOrderInversion {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions that lock and wait, and the functions that unlock.
const LOCKS: &[&[u8]] = &[
    b"pthread_mutex_lock",
    b"pthread_rwlock_rdlock",
    b"pthread_rwlock_wrlock",
    b"pthread_spin_lock",
    b"mtx_lock",
];
const UNLOCKS: &[&[u8]] =
    &[b"pthread_mutex_unlock", b"pthread_rwlock_unlock", b"pthread_spin_unlock", b"mtx_unlock"];

/// A lock taken while another was held: the one held, the one taken, and the call.
struct Nested<'a, 's> {
    held: Decl<'s>,
    taken: Decl<'s>,
    call: SyntaxNode<'a>,
    function: SyntaxNode<'a>,
}

impl Rule for LockOrderInversion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["lock"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names: Vec<&[u8]> = LOCKS.iter().chain(UNLOCKS).copied().collect();
        let calls = Calls::named(cx, &names);
        if calls.len() < 4 {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut nested: Vec<Nested<'_, '_>> = Vec::new();
        let mut pairs: std::collections::HashMap<(u32, u32), usize> = std::collections::HashMap::new();
        let mut held: Vec<Decl<'_>> = Vec::new();
        let mut current: Option<SyntaxNode<'_>> = None;
        for call in &calls {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(function) = function_of(call.node) else { continue };
            if current != Some(function) {
                held.clear();
                current = Some(function);
            }
            let Some(mutex) =
                call.arguments().and_then(|a| a.first().copied()).and_then(|a| shared_mutex(&scopes, a))
            else {
                continue;
            };
            if UNLOCKS.contains(&call.name()) {
                held.retain(|h| *h != mutex);
                continue;
            }
            for &h in &held {
                if h != mutex {
                    pairs.entry((key(h), key(mutex))).or_insert_with(|| {
                        nested.push(Nested { held: h, taken: mutex, call: call.node, function });
                        nested.len() - 1
                    });
                }
            }
            if !held.contains(&mutex) {
                held.push(mutex);
            }
        }
        for (i, later) in nested.iter().enumerate() {
            let Some(&j) = pairs.get(&(key(later.taken), key(later.held))).filter(|&&j| j < i) else {
                continue;
            };
            let earlier = &nested[j];
            if !as_written(&scopes, later.call) || !as_written(&scopes, earlier.call) {
                continue;
            }
            let (a, b) = (text(later.held.name), text(later.taken.name));
            let other = super::defined_name(earlier.function).map_or_else(String::new, |(n, _)| n);
            let place = if earlier.function == later.function {
                "earlier in this function".to_owned()
            } else {
                format!("in `{other}`")
            };
            cx.report(
                later.call,
                format!(
                    "`{b}` is locked while `{a}` is held, but {place} `{a}` is locked while `{b}` is held"
                ),
            )
            .label(earlier.call, format!("`{a}` locked while `{b}` is held"))
            .note("take the mutexes in the same order everywhere")
            .emit();
        }
    }
}

/// The mutex at file scope or static one that an argument is the address of: `&lock`.
fn shared_mutex<'a>(scopes: &Scopes<'a>, argument: SyntaxNode<'_>) -> Option<Decl<'a>> {
    let argument = unparen(argument);
    if argument.kind() != PREFIX_EXPR || argument.child_token(AMP).is_none() {
        return None;
    }
    let operand = unparen(argument.first_child()?);
    if operand.kind() != NAME_REF {
        return None;
    }
    scopes
        .decl_of(operand)
        .filter(|d| matches!(d.kind, DeclKind::Global | DeclKind::StaticLocal) && d.certain())
        .filter(|d| d.node.ancestors().all(|a| a.kind() != FUNCTION_DEF) || d.kind == DeclKind::StaticLocal)
}

/// A key for a declaration: where its name starts.
fn key(decl: Decl<'_>) -> u32 {
    decl.name.text_range().start
}
