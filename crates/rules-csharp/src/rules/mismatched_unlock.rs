use std::collections::HashMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::IF_STMT;
use tx0_rule::{Context, Rule};
use tx0_syntax::{NodeId, SyntaxNode};

use super::info;
use crate::syntax::{BODIES, Call, calls_named, condition, enclosing_body, in_test_code, same_tokens};

/// `ExitWriteLock` on a `ReaderWriterLockSlim` that the method entered with
/// `EnterReadLock` throws `SynchronizationLockException`, and leaves the read lock held; the
/// same holds for every other pair that does not match, and for `ReleaseReaderLock` and
/// `ReleaseWriterLock` of the older `ReaderWriterLock`. Reported is a release of one kind on
/// a lock that the same method takes only in another kind, unless an `if` around it checks
/// that the lock is held, as with `IsReadLockHeld`.
pub(crate) struct MismatchedUnlock(RuleInfo);

impl MismatchedUnlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "mismatched-unlock",
            Tier::Strict,
            Level::Warning,
            &["bug", "concurrency"],
            "a reader-writer lock is released in another mode than the one the method took it in",
        ))
    }
}

impl Default for MismatchedUnlock {
    fn default() -> Self {
        Self::new()
    }
}

/// The modes of a reader-writer lock, each with the methods that take and release it.
const MODES: &[(&str, &[&str], &str)] = &[
    ("read", &["EnterReadLock", "TryEnterReadLock"], "ExitReadLock"),
    ("write", &["EnterWriteLock", "TryEnterWriteLock"], "ExitWriteLock"),
    (
        "upgradeable read",
        &["EnterUpgradeableReadLock", "TryEnterUpgradeableReadLock"],
        "ExitUpgradeableReadLock",
    ),
    ("reader", &["AcquireReaderLock"], "ReleaseReaderLock"),
    ("writer", &["AcquireWriterLock", "UpgradeToWriterLock"], "ReleaseWriterLock"),
];

impl Rule for MismatchedUnlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let release_names: Vec<&str> = MODES.iter().map(|(_, _, r)| *r).collect();
        let take_names: Vec<&str> = MODES.iter().flat_map(|(_, t, _)| t.iter().copied()).collect();
        let released: Vec<_> = calls_named(cx, &release_names).collect();
        if released.is_empty() {
            return;
        }
        let mut taken: HashMap<Option<NodeId>, Vec<Call<'_>>> = HashMap::new();
        for call in calls_named(cx, &take_names) {
            taken.entry(enclosing_body(call.node).map(SyntaxNode::id)).or_default().push(call);
        }
        for release in released {
            let Some(receiver) = release.receiver else { continue };
            let body = enclosing_body(release.node).map(SyntaxNode::id);
            let Some(&(mode, _, _)) = MODES.iter().find(|(_, _, r)| release.named(r)) else { continue };
            let on_same: Vec<&Call<'_>> = taken
                .get(&body)
                .into_iter()
                .flatten()
                .filter(|t| t.receiver.is_some_and(|r| same_tokens(r, receiver)))
                .collect();
            let mode_of = |name: &[u8]| {
                MODES.iter().find(|(_, t, _)| t.iter().any(|n| n.as_bytes() == name)).map(|(m, _, _)| *m)
            };
            if on_same.is_empty() || on_same.iter().any(|t| mode_of(t.name.text()) == Some(mode)) {
                continue;
            }
            if guarded(release.node) || in_test_code(cx, release.node) {
                continue;
            }
            let other = mode_of(on_same[0].name.text()).unwrap_or("another");
            let method = String::from_utf8_lossy(release.name.text()).into_owned();
            cx.report(
                release.node,
                format!("`{method}` releases a {mode} lock, but this method took the lock in {other} mode"),
            )
            .label(on_same[0].node, "taken here")
            .note("a release in the wrong mode throws and leaves the lock held")
            .emit();
        }
    }
}

/// Whether a release runs only after a check that the lock is held in that mode, as in
/// `if (gate.IsReadLockHeld) gate.ExitReadLock();`.
fn guarded(release: SyntaxNode<'_>) -> bool {
    release.ancestors().take_while(|a| !BODIES.contains(&a.kind())).any(|a| {
        a.kind() == IF_STMT
            && condition(a).is_some_and(|c| {
                let text = c.text();
                text.windows(4).any(|w| w == b"Held")
            })
    })
}
