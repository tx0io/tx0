use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ANN_ASSIGN_STMT, ARROW, FUNCTION_DEF, NAME, PARAM};
use tx0_rule::{Context, Rule};
use tx0_syntax::{Element, SyntaxNode};

use super::info;

/// `def f(items: list) -> dict` tells type checkers and readers only that a list comes in and a
/// dict goes out; `list[str]` and `dict[str, int]` say what is inside and let the checker catch
/// mixed-up elements.
pub(crate) struct BareGenericAnnotation(RuleInfo);

impl BareGenericAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "bare-generic-annotation",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "an annotation names a generic collection such as `list` or `dict` without saying what it holds",
        ))
    }
}

impl Default for BareGenericAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BareGenericAnnotation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut annotations: Vec<SyntaxNode<'_>> = Vec::new();
        for def in cx.nodes_of(FUNCTION_DEF) {
            annotations.extend(
                def.elements()
                    .skip_while(|e| !matches!(e, Element::Token(t) if t.kind() == ARROW))
                    .find_map(Element::into_node),
            );
            let Some(list) = def.child(tx0_python::kind::PARAMETERS) else { continue };
            for param in list.children().filter(|p| p.kind() == PARAM) {
                annotations.extend(param.children().next());
            }
        }
        for stmt in cx.nodes_of(ANN_ASSIGN_STMT) {
            annotations.extend(stmt.children().nth(1));
        }
        for annotation in annotations {
            if annotation.kind() != NAME {
                continue;
            }
            if matches!(
                annotation.text(),
                b"list"
                    | b"dict"
                    | b"set"
                    | b"frozenset"
                    | b"tuple"
                    | b"List"
                    | b"Dict"
                    | b"Set"
                    | b"Tuple"
                    | b"type"
            ) {
                cx.report(annotation, "this generic annotation does not say what the collection holds")
                    .emit();
            }
        }
    }
}
