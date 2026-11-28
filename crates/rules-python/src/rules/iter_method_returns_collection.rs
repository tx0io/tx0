use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    DICT_COMP, DICT_EXPR, FUNCTION_DEF, LIST_COMP, LIST_EXPR, LITERAL, RETURN_STMT, SET_COMP, SET_EXPR,
    STRING_LIT, TUPLE_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::defs::{class_of, own_nodes};
use crate::syntax::{one_line, unparen};

/// `def __iter__(self): return [self.a, self.b]`: `iter()` requires `__iter__` to return
/// an iterator, an object with `__next__`, and raises `TypeError: iter() returned
/// non-iterator` for a list, tuple, dict, set, string, number or `None`. Wrapping the
/// value in `iter(...)`, or writing `__iter__` as a generator, returns an iterator.
pub(crate) struct IterMethodReturnsCollection(RuleInfo);

impl IterMethodReturnsCollection {
    pub(crate) fn new() -> Self {
        Self(info(
            "iter-method-returns-collection",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`__iter__` returns a collection or literal, which is not an iterator",
        ))
    }
}

impl Default for IterMethodReturnsCollection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IterMethodReturnsCollection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for def in cx.nodes_of(FUNCTION_DEF) {
            if !matches!(crate::defs::name(def), Some(b"__iter__" | b"__aiter__")) || class_of(def).is_none()
            {
                continue;
            }
            if crate::defs::is_generator(def) {
                continue;
            }
            for stmt in own_nodes(def).filter(|n| n.kind() == RETURN_STMT) {
                let Some(value) = stmt.first_child().map(unparen) else { continue };
                let kind = value.kind();
                let collection = [
                    LIST_EXPR, TUPLE_EXPR, DICT_EXPR, SET_EXPR, LIST_COMP, DICT_COMP, SET_COMP, STRING_LIT,
                    LITERAL,
                ]
                .contains(&kind);
                if !collection {
                    continue;
                }
                let shown = one_line(cx, value);
                cx.report(
                    value,
                    format!("`{shown}` is not an iterator, so `iter()` raises `TypeError` on this object"),
                )
                .note("return `iter(...)` of it, or make `__iter__` a generator")
                .emit();
            }
        }
    }
}
