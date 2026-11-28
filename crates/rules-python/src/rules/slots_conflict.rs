use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ANN_ASSIGN_STMT, ASSIGN_STMT, BLOCK, CLASS_DEF, EQ, FUNCTION_DEF, LIST_EXPR, NAME, TUPLE_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{string_value, unparen};

/// `__slots__ = ("name",)` together with `name = "unknown"` in the class body: a slot is a
/// descriptor stored under the same class attribute, so defining both raises
/// `ValueError: 'name' in __slots__ conflicts with class variable` when the class is
/// created. A default for a slot belongs in `__init__`.
///
/// `__slots__` must be a list or tuple display of string literals. Methods with the name
/// of a slot conflict too. Classes given a metaclass or other keywords, which may take
/// the attributes out first, and stubs are left alone.
pub(crate) struct SlotsConflict(RuleInfo);

impl SlotsConflict {
    pub(crate) fn new() -> Self {
        Self(info(
            "slots-conflict",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a name in `__slots__` is also a class attribute, and defining the class raises `ValueError`",
        ))
    }
}

impl Default for SlotsConflict {
    fn default() -> Self {
        Self::new()
    }
}

/// The name a class body statement defines with a value, and the node to report.
fn defined(stmt: SyntaxNode<'_>) -> Option<(&[u8], SyntaxNode<'_>)> {
    let kind = stmt.kind();
    if kind == ASSIGN_STMT {
        let (target, _) = crate::syntax::two_children(stmt)?;
        return (target.kind() == NAME).then(|| (target.text(), target));
    }
    if kind == ANN_ASSIGN_STMT && stmt.child_token(EQ).is_some() {
        let target = stmt.first_child().filter(|t| t.kind() == NAME)?;
        return Some((target.text(), target));
    }
    if kind == FUNCTION_DEF {
        let name = stmt.child_token(tx0_python::kind::IDENT)?;
        return Some((name.text(), stmt));
    }
    None
}

impl Rule for SlotsConflict {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().rsplit_once('.').is_some_and(|(_, extension)| extension == "pyi") {
            return;
        }
        for class in cx.nodes_of(CLASS_DEF) {
            // A metaclass may take the class attributes out before the class is made.
            let keywords = class
                .child(tx0_python::kind::ARG_LIST)
                .is_some_and(|bases| bases.children().any(|b| b.kind() == tx0_python::kind::KEYWORD_ARG));
            if keywords {
                continue;
            }
            let Some(body) = class.child(BLOCK) else { continue };
            let statements: Vec<_> = body.children().collect();
            let mut slots: Vec<Vec<u8>> = Vec::new();
            for stmt in &statements {
                let Some((b"__slots__", _)) = defined(*stmt) else { continue };
                let Some(value) = stmt.children().last().map(unparen) else { continue };
                if value.kind() != LIST_EXPR && value.kind() != TUPLE_EXPR {
                    continue;
                }
                slots.extend(value.children().filter_map(|n| string_value(unparen(n))).map(|v| v.value));
            }
            if slots.is_empty() {
                continue;
            }
            for stmt in statements {
                let Some((name, node)) = defined(stmt) else { continue };
                if name == b"__slots__" || !slots.iter().any(|s| s == name) {
                    continue;
                }
                let shown = String::from_utf8_lossy(name).into_owned();
                let target = if node.kind() == FUNCTION_DEF {
                    crate::metrics::name_span(node)
                } else {
                    let r = node.text_range();
                    tx0_diagnostics::Span::new(r.start, r.end)
                };
                cx.report_span(target, crate::symbol(node), format!("`{shown}` is in `__slots__` and also a class attribute, so defining the class raises `ValueError`"))
                    .emit();
            }
        }
    }
}
