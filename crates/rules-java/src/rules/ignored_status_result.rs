use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::EXPR_STMT;

use crate::scope::Scopes;
use crate::syntax::{Call, unparen};
use crate::types::is_class;

/// `file.delete();` returns `false` when the file could not be deleted, and does not
/// throw; dropping the result hides the failure. The same holds for `mkdir`, `mkdirs`,
/// `createNewFile`, `renameTo` and the permission setters of `File`, for `tryLock` of a
/// lock, `tryAcquire` of a semaphore, and the waits with a time limit, which return whether
/// they finished in time.
///
/// Reported is a statement that only calls one of these methods: the `File` methods on a
/// variable or instance creation of `java.io.File`, `tryLock` and `tryAcquire` on any
/// receiver, and `await` or `awaitTermination` with a time limit.
pub(crate) struct IgnoredStatusResult(RuleInfo);

impl IgnoredStatusResult {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-status-result",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a method that reports failure through its result is called and the result is dropped",
        ))
    }
}

impl Default for IgnoredStatusResult {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredStatusResult {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().map(unparen).and_then(Call::of) else { continue };
            let Some(receiver) = call.receiver else { continue };
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            let file = FILE.contains(&name.as_str()) && is_class(&scopes, receiver, "java.io.File");
            let attempt = (name == "tryLock" || name == "tryAcquire") && call.arg_count() <= 3;
            let wait = (name == "await" || name == "awaitTermination") && call.arg_count() == 2;
            if file || attempt || wait {
                found.push((
                    stmt,
                    format!("`{name}` reports failure through its result, which is dropped here"),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

/// The methods of `java.io.File` that return whether they succeeded.
const FILE: [&str; 10] = [
    "delete",
    "mkdir",
    "mkdirs",
    "createNewFile",
    "renameTo",
    "setLastModified",
    "setReadOnly",
    "setWritable",
    "setReadable",
    "setExecutable",
];
