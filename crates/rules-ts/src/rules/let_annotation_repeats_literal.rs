use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{DECLARATOR, LET_KW, TYPE_ANNOTATION, VAR_DECL};

use super::info;
use crate::syntax::{Constant, constant, recovered, simple_type_name};

/// `let count: number = 0`, `let title: string = ""`: a variable initialized with a literal
/// gets the literal's primitive type without an annotation. The annotation repeats what
/// the value already says.
///
/// Only `let` declarations whose annotation is `number`, `string`, `boolean` or `bigint`
/// and whose value is a literal of that type are reported; for `const`, the annotation
/// widens the literal type and so says something. The fix removes the annotation, which
/// gives the variable the same type, and is safe.
pub(crate) struct LetAnnotationRepeatsLiteral(RuleInfo);

impl LetAnnotationRepeatsLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "let-annotation-repeats-literal",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `let` initialized with a literal is annotated with the type it would get anyway",
        ))
    }
}

impl Default for LetAnnotationRepeatsLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LetAnnotationRepeatsLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECLARATOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for declarator in cx.nodes_of(DECLARATOR) {
            if !declarator.parent().is_some_and(|d| d.kind() == VAR_DECL && d.child_token(LET_KW).is_some()) {
                continue;
            }
            let Some(annotation) = declarator.child(TYPE_ANNOTATION) else { continue };
            let Some(name) = annotation.children().next().and_then(simple_type_name) else { continue };
            let Some(value) = declarator.children().last().filter(|v| *v != annotation) else { continue };
            let same = match constant(value) {
                Some(Constant::String(_)) => name == "string",
                Some(Constant::Number(_)) => name == "number",
                Some(Constant::Bool(_)) => name == "boolean",
                Some(Constant::BigInt(_)) => name == "bigint",
                _ => false,
            };
            if !same || recovered(declarator) {
                continue;
            }
            let range = annotation.text_range();
            cx.report(annotation, format!("the value already gives this variable the type `{name}`"))
                .fix(
                    Applicability::Safe,
                    "remove the annotation",
                    vec![Edit { span: Span::new(range.start, range.end), replacement: String::new() }],
                )
                .emit();
        }
    }
}
