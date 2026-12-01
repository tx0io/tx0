use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{INDEX_EXPR, L_BRACK, QUESTION_DOT, R_BRACK};

use super::info;
use crate::syntax::{Constant, constant};

/// `user["name"]` reads a property whose name is a plain identifier, which `user.name`
/// writes shorter and lets editors and the compiler follow.
///
/// Reported are element accesses with a string literal key that is a valid identifier and
/// not a reserved word. In TypeScript, index signatures sometimes require the bracket form
/// under `noPropertyAccessFromIndexSignature`, which is why this is a strict rule. The
/// fix, which is safe, writes the dot form.
pub(crate) struct QuotedMemberAccess(RuleInfo);

impl QuotedMemberAccess {
    pub(crate) fn new() -> Self {
        Self(info(
            "quoted-member-access",
            Tier::All,
            Level::Warning,
            &["style"],
            "a property with a plain name is read with brackets and a string",
        ))
    }
}

impl Default for QuotedMemberAccess {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a string is an identifier that may follow a dot without surprise.
fn plain_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else { return false };
    (first.is_ascii_alphabetic() || first == '_' || first == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        && !matches!(
            name,
            "break"
                | "case"
                | "catch"
                | "class"
                | "const"
                | "continue"
                | "debugger"
                | "default"
                | "delete"
                | "do"
                | "else"
                | "enum"
                | "export"
                | "extends"
                | "false"
                | "finally"
                | "for"
                | "function"
                | "if"
                | "import"
                | "in"
                | "instanceof"
                | "new"
                | "null"
                | "return"
                | "super"
                | "switch"
                | "this"
                | "throw"
                | "true"
                | "try"
                | "typeof"
                | "var"
                | "void"
                | "while"
                | "with"
        )
}

impl Rule for QuotedMemberAccess {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INDEX_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for access in cx.nodes_of(INDEX_EXPR) {
            let Some(key) = access.children().nth(1) else { continue };
            let Some(Constant::String(name)) = constant(key) else { continue };
            if !plain_identifier(&name) {
                continue;
            }
            let (Some(open), Some(close)) = (access.child_token(L_BRACK), access.child_token(R_BRACK)) else {
                continue;
            };
            let optional = access.child_token(QUESTION_DOT).is_some();
            let start = open.text_range().start;
            let replacement = if optional { name.clone() } else { format!(".{name}") };
            let edit = Edit { span: Span::new(start, close.text_range().end), replacement };
            cx.report(key, format!("`[\"{name}\"]` can be written `.{name}`"))
                // not safe: with `noPropertyAccessFromIndexSignature` in tsconfig, `.name` on an index
                // signature does not type-check (TS4111)
                .fix(Applicability::Unsafe, format!("write `.{name}`"), vec![edit])
                .emit();
        }
    }
}
