use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ANN_ASSIGN_STMT, BLOCK, CALL_EXPR, CLASS_DEF, DICT_COMP, DICT_EXPR, EQ, LIST_COMP, LIST_EXPR, SET_COMP,
    SET_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use crate::api::qualified;
use crate::defs::decorators;
use crate::scope::Scopes;
use crate::syntax::{one_line, unparen};

/// `items: list = []` in a `@dataclass`: the default would be shared by every instance,
/// so `dataclasses` refuses it and raises `ValueError` when the class is defined.
/// `field(default_factory=list)` makes a new value per instance.
///
/// Reported are list, dict and set displays, comprehensions and calls of `list`, `dict`
/// and `set` as defaults of fields of classes decorated with `dataclasses.dataclass`.
/// Fields annotated `ClassVar` are class attributes, not fields, and are left alone.
pub(crate) struct DataclassMutableDefault(RuleInfo);

impl DataclassMutableDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "dataclass-mutable-default",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a dataclass field defaults to a list, dict or set, and defining the class raises `ValueError`",
        ))
    }
}

impl Default for DataclassMutableDefault {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a class is decorated with `dataclasses.dataclass`.
pub(crate) fn is_dataclass(scopes: &Scopes<'_>, class: SyntaxNode<'_>) -> bool {
    decorators(class).any(|d| qualified(scopes, d).is_some_and(|q| q == "dataclasses.dataclass"))
}

impl Rule for DataclassMutableDefault {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for class in cx.nodes_of(CLASS_DEF) {
            if decorators(class).next().is_none() {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !is_dataclass(scopes, class) {
                continue;
            }
            let Some(body) = class.child(BLOCK) else { continue };
            for stmt in body.children().filter(|s| s.kind() == ANN_ASSIGN_STMT) {
                let mut nodes = stmt.children();
                let (Some(_), Some(annotation)) = (nodes.next(), nodes.next()) else { continue };
                if one_line(cx, annotation).contains("ClassVar") {
                    continue;
                }
                let default = stmt
                    .elements()
                    .skip_while(|e| !matches!(e, Element::Token(t) if t.kind() == EQ))
                    .find_map(Element::into_node);
                let Some(default) = default.map(unparen) else { continue };
                let kind = default.kind();
                let mutable = [LIST_EXPR, DICT_EXPR, SET_EXPR, LIST_COMP, DICT_COMP, SET_COMP]
                    .contains(&kind)
                    || (kind == CALL_EXPR
                        && default
                            .first_child()
                            .and_then(|c| scopes.builtin(c))
                            .is_some_and(|b| matches!(b, "list" | "dict" | "set")));
                if !mutable {
                    continue;
                }
                let shown = one_line(cx, default);
                cx.report(
                    default,
                    format!("`dataclasses` refuses the default `{shown}` and raises `ValueError`"),
                )
                .note("use `field(default_factory=...)` to make a value per instance")
                .emit();
            }
        }
    }
}
