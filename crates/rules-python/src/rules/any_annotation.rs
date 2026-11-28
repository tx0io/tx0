use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARROW, COLON, FUNCTION_DEF, PARAM, PARAMETERS};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use crate::api::qualified;
use crate::scope::Scopes;

use super::info;

/// `Any` is compatible with every type in both directions, so a type checker accepts any use
/// of the value and the annotation documents nothing. `object` accepts every value but
/// allows only what all objects support, and a protocol or type variable says what is
/// really expected. Reported are annotations of parameters and return values that are
/// exactly `Any`; `*args: Any` and `**kwargs: Any`, which forward arguments, are left
/// alone, and so are stubs.
pub(crate) struct AnyAnnotation(RuleInfo);

impl AnyAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "any-annotation",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a parameter or return value is annotated with `Any`, which turns type checking off for it",
        ))
    }
}

impl Default for AnyAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AnyAnnotation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        let mut scopes = None;
        let mut found = Vec::new();
        for function in cx.nodes_of(FUNCTION_DEF) {
            let mut annotations: Vec<SyntaxNode<'_>> = Vec::new();
            if let Some(params) = function.child(PARAMETERS) {
                for param in params.children().filter(|p| p.kind() == PARAM) {
                    annotations.extend(after(param, COLON));
                }
            }
            annotations.extend(after(function, ARROW));
            for annotation in annotations {
                if !annotation.text().ends_with(b"Any") {
                    continue;
                }
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                if matches!(
                    qualified(scopes, annotation).as_deref(),
                    Some("typing.Any" | "typing_extensions.Any")
                ) {
                    found.push(annotation);
                }
            }
        }
        for annotation in found {
            cx.report(annotation, "`Any` turns type checking off for this value").emit();
        }
    }
}

/// The node right after the first token of `kind` among the children of `node`.
fn after(node: SyntaxNode<'_>, kind: tx0_syntax::SyntaxKind) -> Option<SyntaxNode<'_>> {
    let mut elements = node.elements().skip_while(|e| !matches!(e, Element::Token(t) if t.kind() == kind));
    elements.next()?;
    elements.next()?.into_node()
}
