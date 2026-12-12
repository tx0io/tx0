use crate::cxx::{member_calls, text};
use crate::syntax::same_tokens;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Pairs of `m.lock()` and `m.unlock()` have to match on every path; a `return` or an exception
/// in between keeps the mutex locked. `std::lock_guard`, `std::unique_lock` and
/// `std::scoped_lock` unlock in their destructors, so a `std::unique_lock` or
/// `std::shared_lock` the function declares may be unlocked and locked again by hand.
pub(crate) struct ManualMutexLocking(RuleInfo);

impl ManualMutexLocking {
    pub(crate) fn new() -> Self {
        Self(info(
            "manual-mutex-locking",
            Tier::Strict,
            Level::Note,
            &["concurrency"],
            "a function calls `lock()` and `unlock()` on a mutex itself, which leaves it locked when an exception or early return comes between",
        ))
    }
}

impl Default for ManualMutexLocking {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManualMutexLocking {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = member_calls(cx, &[b"lock", b"unlock"]);
        for call in calls.iter().filter(|c| c.name == b"lock") {
            let Some(function) = crate::cxx::enclosing_function(call.call) else { continue };
            let unlocked = calls.iter().any(|u| {
                u.name == b"unlock"
                    && same_tokens(u.object, call.object)
                    && crate::cxx::enclosing_function(u.call) == Some(function)
            });
            if !unlocked || call.arguments().is_none_or(|a| !a.is_empty()) {
                continue;
            }
            let object = text(cx, call.object);
            if declared_as_lock(cx.text_of(function), &object) {
                continue;
            }
            cx.report(call.call, format!("`{object}` is locked and unlocked by hand"))
                .note("hold it with `std::lock_guard` or `std::unique_lock` for the scope that needs it")
                .emit();
        }
    }
}

/// Whether `body` declares `name` as a `unique_lock` or `shared_lock`, which unlocks in its
/// destructor only what it still holds: `std::unique_lock<std::mutex> lk(m)`,
/// `auto lk = std::unique_lock(m)`.
fn declared_as_lock(body: &str, name: &str) -> bool {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return false;
    }
    for ty in ["unique_lock", "shared_lock"] {
        for (at, _) in body.match_indices(ty) {
            let rest = &body[at + ty.len()..];
            // `= std::unique_lock(...)` after the name.
            let before = body[..at].trim_end_matches("std::").trim_end();
            if let Some(head) = before.strip_suffix('=') {
                let head = head.trim_end();
                if head.ends_with(name)
                    && !head[..head.len() - name.len()]
                        .ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
                {
                    return true;
                }
            }
            // The type, its template arguments, then the name.
            let mut depth = 0;
            let mut end = 0;
            for (i, c) in rest.char_indices() {
                match c {
                    '<' => depth += 1,
                    '>' => depth -= 1,
                    c if depth == 0 && !c.is_whitespace() => {
                        end = i;
                        break;
                    }
                    _ => {}
                }
            }
            let declared = &rest[end..];
            if declared.starts_with(name)
                && !declared[name.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            {
                return true;
            }
        }
    }
    false
}
