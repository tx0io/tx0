use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, PROPERTY, TEMPLATE_EXPR, TEMPLATE_HEAD};

use super::{calls, info};
use crate::syntax::{constant, operation, unparen};

/// `db.users.find({ $where: "this.name == '" + name + "'" })`: MongoDB runs the text of
/// `$where` as JavaScript on the server. A value put into that text can end the string
/// and add code, which reads or changes other documents (CWE-943). Query operators such as
/// `{ name: value }` or `$expr` take values without running them.
///
/// Reported is a property `$where` whose value is a template literal with a substitution
/// or a string concatenation with a part that is not a literal. A literal and a function
/// are left alone.
pub(crate) struct NosqlWhereBuiltFromStrings(RuleInfo);

impl NosqlWhereBuiltFromStrings {
    pub(crate) fn new() -> Self {
        Self(info(
            "nosql-where-built-from-strings",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-943"],
            "the JavaScript of a MongoDB `$where` is built from strings",
        ))
    }
}

impl Default for NosqlWhereBuiltFromStrings {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NosqlWhereBuiltFromStrings {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PROPERTY]).text(&["$where"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("$where") {
            return;
        }
        for property in cx.nodes_of(PROPERTY) {
            if calls::property_name(property).as_deref() != Some(b"$where") {
                continue;
            }
            let Some(value) = property.children().last().map(unparen) else { continue };
            if built(value) {
                cx.report(
                    value,
                    "the JavaScript of this `$where` is built from strings, so a value in it can run as code",
                )
                .note("compare with query operators such as `{ field: value }` or `$expr`, which take values")
                .emit();
            }
        }
    }
}

/// Whether an expression is a template with a substitution, or a concatenation with a part
/// that is not a literal.
fn built(expr: SyntaxNode<'_>) -> bool {
    match expr.kind() {
        k if k == TEMPLATE_EXPR => expr.child_tokens().any(|t| t.kind() == TEMPLATE_HEAD),
        k if k == BINARY_EXPR => operation(expr).is_some_and(|op| {
            op.operator == "+"
                && [op.left, op.right].iter().any(|part| {
                    let part = unparen(*part);
                    built(part) || (constant(part).is_none() && part.kind() != BINARY_EXPR)
                })
        }),
        _ => false,
    }
}
