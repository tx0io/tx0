use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, LITERAL, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, called, unparen};

/// `context.WithValue(ctx, "user", u)`: values are looked up by comparing keys, and a key
/// of a predeclared type such as `string` or `int` equals the same key that any other
/// package uses, so two packages can read and overwrite each other's values. A key of an
/// unexported type of the package, such as `type userKey struct{}`, cannot collide.
///
/// Reported are keys written as a string, number or rune literal, and constants of the file
/// declared without a type whose value is such a literal; a constant declared with a type
/// of its own is fine. `context` is resolved through the imports of the file.
pub(crate) struct ContextKeyBasicType(RuleInfo);

impl ContextKeyBasicType {
    pub(crate) fn new() -> Self {
        Self(info(
            "context-key-basic-type",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a context value is stored under a key of a predeclared type, which other packages can collide with",
        ))
    }
}

impl Default for ContextKeyBasicType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ContextKeyBasicType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["context"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"context") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"context", b"WithValue")) {
                continue;
            }
            let args = arguments(call);
            let [_, key, _] = args.as_slice() else { continue };
            if !basic_key(&scopes, *key) {
                continue;
            }
            let text = cx.text_of(*key).to_owned();
            cx.report(
                *key,
                format!("the key `{text}` has a predeclared type, so other packages can use the same key"),
            )
            .note("declare an unexported type for the package's keys, such as `type userKey struct{}`")
            .emit();
        }
    }
}

/// Whether a key is a literal, or an untyped constant of the file with a literal value.
fn basic_key(scopes: &Scopes<'_>, key: SyntaxNode<'_>) -> bool {
    let key = unparen(key);
    if key.kind() == LITERAL {
        return true;
    }
    if key.kind() != NAME {
        return false;
    }
    matches!(
        scopes.resolve(key),
        Target::Decl(Decl { kind: DeclKind::Const, ty: None, value: Some(value), .. })
            if unparen(value).kind() == LITERAL
    )
}
