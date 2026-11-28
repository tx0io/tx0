use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `SimpleDateFormat`, `DecimalFormat` and `MessageFormat` keep state while they work, and
/// their documentation says to give each thread its own instance. One kept in an object, a
/// companion or at the top level is shared by all threads and gives wrong results under
/// load. `java.time.format.DateTimeFormatter` is immutable and can be shared.
pub(crate) struct SharedDateFormat(RuleInfo);

impl SharedDateFormat {
    pub(crate) fn new() -> Self {
        Self(info(
            "shared-date-format",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a `SimpleDateFormat` or other `java.text` format is kept in a shared property, though it is not thread-safe",
        ))
    }
}

impl Default for SharedDateFormat {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SharedDateFormat {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(PROPERTY_DECL) {
            if is_local(decl) {
                continue;
            }
            let shared = match enclosing_class(decl) {
                None => true,
                Some(class) => class.kind() == OBJECT_DECL,
            };
            if !shared {
                continue;
            }
            let Some(call) = initializer(decl).map(unparen).and_then(Call::of) else { continue };
            let Some(name) = call.name() else { continue };
            if !matches!(name, "SimpleDateFormat" | "DecimalFormat" | "MessageFormat") {
                continue;
            }
            let at = decl.child(NAME).unwrap_or(decl);
            cx.report(
                at,
                format!("the `{name}` in `{}` is shared between threads but not thread-safe", text(at)),
            )
            .note("create one per use, keep one per thread, or use `DateTimeFormatter`")
            .emit();
        }
    }
}
