use tx0_c::kind::{
    CALL_EXPR, CAST_EXPR, COMPOUND_STMT, EXPR_STMT, FIELD_EXPR, NAME_REF, PAREN_EXPR, RETURN_STMT,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{info, library_function};
use crate::facts::{Calls, function_of};
use crate::scope::Scopes;
use crate::syntax::{Call, has_directive, is_statement, same_tokens, unparen};

/// `pthread_mutex_lock(&q->lock); if (q->n == 0) return -1; ... pthread_mutex_unlock(&q->lock);`:
/// the early return leaves the mutex locked, and the next thread that locks it waits
/// forever. The function unlocks the mutex on its main path, so the return was meant to as
/// well.
///
/// The lock must be a statement of its own, so that a return after a failed lock is not
/// counted, and the return must follow it in the same block or a block nested in it. The
/// return is left alone if an unlock of the same mutex comes before it in a block that
/// holds it, or any call before it is given the mutex or what holds it, or has `unlock` in
/// its name. Functions without any unlock of the mutex, functions named as if they lock,
/// and functions with `pthread_cleanup_push` or conditional directives are left alone.
pub(crate) struct ReturnWithMutexLocked(RuleInfo);

impl ReturnWithMutexLocked {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-with-mutex-locked",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency", "cwe-667"],
            "a function returns early while it holds a mutex that it unlocks on its other paths",
        ))
    }
}

impl Default for ReturnWithMutexLocked {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions that lock, with the function that unlocks what they lock.
const LOCKS: &[(&[u8], &[u8])] = &[
    (b"pthread_mutex_lock", b"pthread_mutex_unlock"),
    (b"pthread_spin_lock", b"pthread_spin_unlock"),
    (b"pthread_rwlock_rdlock", b"pthread_rwlock_unlock"),
    (b"pthread_rwlock_wrlock", b"pthread_rwlock_unlock"),
    (b"mtx_lock", b"mtx_unlock"),
];

impl Rule for ReturnWithMutexLocked {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["_lock"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names: Vec<&[u8]> = LOCKS.iter().map(|l| l.0).collect();
        let locks = Calls::named(cx, &names);
        if locks.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut reported: Vec<tx0_syntax::NodeId> = Vec::new();
        for lock in locks {
            let Some(&(_, unlock)) = LOCKS.iter().find(|l| l.0 == lock.name()) else { continue };
            if !library_function(&scopes, lock.name()) {
                continue;
            }
            let Some(statement) = own_statement(lock.node) else { continue };
            let Some(block) = statement.parent().filter(|p| p.kind() == COMPOUND_STMT) else { continue };
            let Some(function) = function_of(lock.node) else { continue };
            let Some((name, _)) = super::defined_name(function) else { continue };
            let lower = name.to_ascii_lowercase();
            if ["lock", "acquire", "enter", "begin", "start"].iter().any(|w| lower.contains(w)) {
                continue;
            }
            let Some(mutex) = lock.arguments().and_then(|a| a.first().copied()) else { continue };
            if has_directive(function) {
                continue;
            }
            let calls: Vec<Call<'_>> = function
                .descendants()
                .filter(|n| n.kind() == CALL_EXPR && n.text_range().start > lock.node.text_range().end)
                .filter_map(Call::of)
                .collect();
            if function.descendants().filter_map(Call::of).any(|c| c.name() == b"pthread_cleanup_push") {
                continue;
            }
            let releasing: Vec<Call<'_>> =
                calls.iter().copied().filter(|c| releases(c, unlock, mutex)).collect();
            if !releasing.iter().any(|c| c.name() == unlock) {
                continue;
            }
            let returns = block
                .descendants()
                .filter(|n| n.kind() == RETURN_STMT && n.text_range().start > statement.text_range().end);
            for ret in returns {
                let end = ret.text_range().end;
                let handed_on = releasing
                    .iter()
                    .filter(|c| c.node.text_range().start < end)
                    .any(|c| c.name() != unlock || c.node.ancestors().any(|a| a == ret));
                let released = handed_on || unlocked_before(ret, statement, block, unlock, mutex);
                if released {
                    continue;
                }
                // Only the first return of the function is reported for a lock, and each once.
                if reported.contains(&ret.id()) {
                    break;
                }
                reported.push(ret.id());
                let shown = cx.one_line(mutex);
                cx.report(ret, format!("this return leaves `{name}` with `{shown}` still locked"))
                    .label(lock.node, "locked here")
                    .note("unlock the mutex before returning, as the other paths do")
                    .emit();
                break;
            }
        }
    }
}

/// The expression statement a call is all of, through parentheses and casts such as
/// `(void)`.
fn own_statement(call: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut node = call;
    loop {
        let parent = node.parent()?;
        match parent.kind() {
            k if k == PAREN_EXPR || k == CAST_EXPR => node = parent,
            k if k == EXPR_STMT => return Some(parent),
            _ => return None,
        }
    }
}

/// Whether a call may release the mutex: it unlocks it, it is given the mutex or what holds
/// it, or its name says it unlocks. Waits on a condition variable give the mutex back
/// before they return, and do not count.
fn releases(call: &Call<'_>, unlock: &[u8], mutex: SyntaxNode<'_>) -> bool {
    let name = call.name();
    if name.windows(4).any(|w| w == b"wait") {
        return false;
    }
    if name.to_ascii_lowercase().windows(6).any(|w| w == b"unlock") {
        return name != unlock
            || call.arguments().and_then(|a| a.first().copied()).is_some_and(|a| same_tokens(a, mutex));
    }
    let holders: Vec<SyntaxNode<'_>> = std::iter::once(mutex)
        .chain(mutex.descendants())
        .map(unparen)
        .filter(|n| n.kind() == NAME_REF || n.kind() == FIELD_EXPR || n.kind() == tx0_c::kind::PREFIX_EXPR)
        .collect();
    call.arguments().is_some_and(|args| {
        args.iter().any(|a| {
            let a = unparen(*a);
            holders.iter().any(|h| same_tokens(a, *h))
        })
    })
}

/// Whether every path from the lock to a return passes an unlock of the mutex: some
/// statement before the return in a block around it, and after the lock, always unlocks.
fn unlocked_before(
    ret: SyntaxNode<'_>,
    lock: SyntaxNode<'_>,
    top: SyntaxNode<'_>,
    unlock: &[u8],
    mutex: SyntaxNode<'_>,
) -> bool {
    let (from, to) = (lock.text_range().end, ret.text_range().start);
    for block in ret.ancestors().filter(|a| a.kind() == COMPOUND_STMT) {
        let before = block.children().filter(|c| c.text_range().start >= from && c.text_range().end <= to);
        if before.into_iter().any(|c| always_unlocks(c, unlock, mutex, 0)) {
            return true;
        }
        if block == top {
            break;
        }
    }
    false
}

/// How deeply [`always_unlocks`] looks into nested statements.
const NESTING: u32 = 32;

/// Whether a statement unlocks the mutex on every path through it: it is the unlock, a
/// block with such a statement, a label before one, or an `if` with an `else` whose
/// branches both do.
fn always_unlocks(stmt: SyntaxNode<'_>, unlock: &[u8], mutex: SyntaxNode<'_>, depth: u32) -> bool {
    if depth > NESTING {
        return false;
    }
    let kind = stmt.kind();
    if kind == EXPR_STMT {
        return stmt.first_child().map(unparen).and_then(Call::of).is_some_and(|c| {
            c.name() == unlock
                && c.arguments().and_then(|a| a.first().copied()).is_some_and(|a| same_tokens(a, mutex))
        });
    }
    if kind == COMPOUND_STMT || kind == tx0_c::kind::LABELED_STMT {
        return stmt.children().any(|c| always_unlocks(c, unlock, mutex, depth + 1));
    }
    if kind == tx0_c::kind::IF_STMT {
        let branches: Vec<SyntaxNode<'_>> = stmt.children().filter(|c| is_statement(c.kind())).collect();
        return branches.len() == 2 && branches.iter().all(|b| always_unlocks(*b, unlock, mutex, depth + 1));
    }
    false
}
