use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, FUNC_DECL, FUNC_LIT, IDENT, PARAM_DECL, RESULT, RETURN_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{code_lines, enclosing_function};

/// A `return` without values in a function with named results returns whatever the names
/// hold at that point. In a short function that is easy to see; in a long one the reader
/// has to trace every assignment to know what is returned.
///
/// Reported are `return` statements without values in functions with named results that
/// have more lines of code than the parameter `max_lines`, 10 by default.
pub(crate) struct NakedReturn(RuleInfo);

impl NakedReturn {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "naked-return",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a long function returns its named results without saying which values they hold",
        );
        info.params = vec![Param {
            name: "max_lines".to_owned(),
            default: ParamValue::Integer(10),
            description: "the most lines of code a function may have and still return without values"
                .to_owned(),
        }];
        Self(info)
    }
}

impl Default for NakedReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NakedReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_lines")).unwrap_or(usize::MAX);
        let text = cx.text();
        for stmt in cx.nodes_of(RETURN_STMT) {
            if stmt.first_child().is_some() {
                continue;
            }
            let Some(function) = enclosing_function(stmt) else { continue };
            let named = function.child(RESULT).is_some_and(|r| {
                r.children().any(|d| d.kind() == PARAM_DECL && d.child_token(IDENT).is_some())
            });
            if !named || !(function.kind() == FUNC_DECL || function.kind() == FUNC_LIT) {
                continue;
            }
            let Some(body) = function.child(BLOCK) else { continue };
            let lines = code_lines(text, body);
            if lines > max {
                cx.report(stmt, format!("the function has {lines} lines; say which values are returned"))
                    .emit();
            }
        }
    }
}
