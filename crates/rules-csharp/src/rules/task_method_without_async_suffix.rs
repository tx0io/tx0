use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, NAME, OVERRIDE_KW};
use tx0_rule::{Context, Rule};

use crate::syntax::{enclosing_type, has_modifier, is_test_method, name_text};
use crate::types::{type_child, type_text};

use super::info;

/// The .NET naming guidelines end the names of task-returning methods with `Async`, so
/// that a call that has to be awaited is visible at the call site. Overrides, tests, `Main`,
/// controller actions and methods of classes named after Blazor components or `SignalR` hubs
/// are left alone, since their names are given by a framework.
pub(crate) struct TaskMethodWithoutAsyncSuffix(RuleInfo);

impl TaskMethodWithoutAsyncSuffix {
    pub(crate) fn new() -> Self {
        Self(info(
            "task-method-without-async-suffix",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a method returns a task but its name does not end in `Async`",
        ))
    }
}

impl Default for TaskMethodWithoutAsyncSuffix {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TaskMethodWithoutAsyncSuffix {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(METHOD_DECL) {
            let Some(ty) = type_child(decl).map(type_text) else { continue };
            if !(ty == "Task" || ty.starts_with("Task<") || ty == "ValueTask" || ty.starts_with("ValueTask<"))
            {
                continue;
            }
            let name = name_text(decl);
            if name.ends_with("Async")
                || name == "Main"
                || has_modifier(decl, OVERRIDE_KW)
                || is_test_method(decl)
            {
                continue;
            }
            let owner = enclosing_type(decl).map(name_text).unwrap_or_default();
            if ["Controller", "Hub", "Component", "Page", "Tests", "Test", "Fixture"]
                .iter()
                .any(|s| owner.ends_with(s))
            {
                continue;
            }
            cx.report(
                decl.child(NAME).unwrap_or(decl),
                format!("`{name}` returns a task but is not named `...Async`"),
            )
            .emit();
        }
    }
}
