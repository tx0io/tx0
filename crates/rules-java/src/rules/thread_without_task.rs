use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ABSTRACT_KW, CLASS_DECL, CONSTRUCTOR_DECL, EXTENDS_CLAUSE, METHOD_DECL, NAME, SUPER_KW,
};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_modifier, is_method, members, simple_name};
use crate::syntax::Call;

/// A class that extends `Thread` but does not override `run()`, and passes no task to the
/// `Thread` constructor, starts threads that do nothing: `Thread.run()` runs only a task
/// given to the constructor.
pub(crate) struct ThreadWithoutTask(RuleInfo);

impl ThreadWithoutTask {
    pub(crate) fn new() -> Self {
        Self(info(
            "thread-without-task",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a subclass of `Thread` neither overrides `run()` nor passes a task to its constructor",
        ))
    }
}

impl Default for ThreadWithoutTask {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThreadWithoutTask {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DECL) {
            let Some(parent) = class.child(EXTENDS_CLAUSE).and_then(|e| e.children().next()) else {
                continue;
            };
            if simple_name(parent) != Some(b"Thread") || has_modifier(class, ABSTRACT_KW) {
                continue;
            }
            let runs = members(class).any(|m| m.kind() == METHOD_DECL && is_method(m, "run", 0));
            let passes_task = members(class).filter(|m| m.kind() == CONSTRUCTOR_DECL).any(|c| {
                c.descendants()
                    .filter_map(Call::of)
                    .any(|call| call.name.kind() == SUPER_KW && call.arg_count() > 0)
            });
            if runs || passes_task {
                continue;
            }
            let Some(name) = class.child(NAME) else { continue };
            let text = cx.text_of(name).to_owned();
            cx.report(name, format!("`{text}` extends `Thread` but gives it nothing to run"))
                .note("override `run()`, or pass a `Runnable` to the `Thread` constructor")
                .emit();
        }
    }
}
