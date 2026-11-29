use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, FUNCTION_DEF, PASS_STMT};
use tx0_rule::{Context, Rule};

use crate::defs::decorated_with;
use crate::metrics::name_span;

use super::info;

/// An empty function is either unfinished or deliberately does nothing, for example as a hook
/// for subclasses; a docstring or comment tells which. Abstract methods, overloads, methods of
/// protocols and stubs written with `...` are left alone.
pub(crate) struct EmptyFunction(RuleInfo);

impl EmptyFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-function",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a function's body is only `pass`, with no docstring or comment saying why it is empty",
        ))
    }
}

impl Default for EmptyFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("pass") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(block) = def.child(BLOCK) else { continue };
            let statements: Vec<_> = block.children().collect();
            let [only] = statements.as_slice() else { continue };
            if only.kind() != PASS_STMT || decorated_with(def, &["abstractmethod", "overload"]) {
                continue;
            }
            let protocol =
                crate::defs::class_of(def).is_some_and(|c| c.text().windows(8).any(|w| w == b"Protocol"));
            if protocol || explained(cx.text(), only.text_range().start as usize) {
                continue;
            }
            cx.report_span(name_span(def), crate::symbol(def), "this function does nothing and says not why")
                .emit();
        }
    }
}

/// Whether a comment explains the statement at `offset`: one on its own line, or on lines
/// right above it that hold only comments.
fn explained(text: &str, offset: usize) -> bool {
    let line_start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[offset..].find('\n').map_or(text.len(), |i| offset + i);
    if text[offset..line_end].contains('#') {
        return true;
    }
    text[..line_start]
        .lines()
        .rev()
        .take_while(|l| l.trim().is_empty() || l.trim_start().starts_with('#'))
        .any(|l| l.trim_start().starts_with('#'))
}
