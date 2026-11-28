use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::null_flow::null_uses;
use crate::syntax::recovered;

/// ```java
/// Session session = null;
/// if (pooled) {
///     session = pool.take();
/// }
/// session.send(message); // throws when `pooled` is false
/// ```
///
/// A local variable that is `null` on one path through a method and dereferenced where
/// that path leads throws a `NullPointerException` whenever the path is taken.
///
/// The rule follows each method through the shared IR with the nullness analysis, which
/// keeps up to four paths apart, so that a variable assigned under a condition and used
/// under the same condition is not reported. A value is `null` on a path because `null`
/// is assigned to it there or because the path has found it `null`, as the `else` side of
/// `x != null`. Reported is a field access, method call or element assignment through a
/// local variable that is `null` on some, but not every, path to it; the variable must be
/// compared with `null` or assigned `null` in the source. A dereference in a `try` block
/// that catches `NullPointerException` or a supertype is left alone. Method calls inside
/// the block of a `try` with a handler are not seen as dereferences, since an exception
/// there would continue at the handler.
pub(crate) struct NullableDereference(RuleInfo);

impl NullableDereference {
    pub(crate) fn new() -> Self {
        Self(info(
            "nullable-dereference",
            Tier::Strict,
            Level::Warning,
            &["bug", "cwe-476"],
            "a local variable that is null on some path to this point is dereferenced",
        ))
    }
}

impl Default for NullableDereference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullableDereference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = null_uses(cx).into_iter().filter(|u| !u.always && !recovered(u.node)).collect();
        for use_ in found {
            let name = String::from_utf8_lossy(use_.var.name.text()).into_owned();
            cx.report(use_.node, format!("`{name}` can be null here, so dereferencing it may throw"))
                .note("on some path to this point it is assigned `null` or found to be `null`")
                .emit();
        }
    }
}
