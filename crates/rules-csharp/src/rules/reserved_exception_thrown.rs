use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{OBJECT_CREATION, THROW_EXPR, THROW_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::types::{type_child, type_text};

/// `throw new Exception(...)` gives callers nothing to catch but everything, and
/// `NullReferenceException`, `IndexOutOfRangeException`, `OutOfMemoryException` and
/// `StackOverflowException` are meant to be thrown by the runtime: thrown by code, they hide
/// what went wrong. A specific type, such as `ArgumentException` or
/// `InvalidOperationException`, or an own exception type, says what happened.
pub(crate) struct ReservedExceptionThrown(RuleInfo);

impl ReservedExceptionThrown {
    pub(crate) fn new() -> Self {
        Self(info(
            "reserved-exception-thrown",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a too general or runtime-reserved exception type is thrown",
        ))
    }
}

impl Default for ReservedExceptionThrown {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReservedExceptionThrown {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const RESERVED: [&str; 8] = [
            "Exception",
            "SystemException",
            "ApplicationException",
            "NullReferenceException",
            "IndexOutOfRangeException",
            "OutOfMemoryException",
            "StackOverflowException",
            "ExecutionEngineException",
        ];
        for creation in cx.nodes_of(OBJECT_CREATION) {
            let Some(parent) = creation.parent() else { continue };
            if parent.kind() != THROW_STMT && parent.kind() != THROW_EXPR {
                continue;
            }
            let Some(name) = type_child(creation).map(type_text) else { continue };
            let simple = name.strip_prefix("System.").unwrap_or(&name);
            if RESERVED.contains(&simple) {
                cx.report(creation, format!("`{simple}` is too general or reserved for the runtime")).emit();
            }
        }
    }
}
