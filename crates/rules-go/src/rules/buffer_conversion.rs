use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{AMP, CALL_EXPR, COMPOSITE_LIT, NAME, POINTER_TYPE, SLICE_TYPE, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, called, is_builtin_call, method_call, unparen};

/// `string(buf.Bytes())` or `[]byte(buf.String())` with a `bytes.Buffer`: converting what
/// the buffer returns copies its content a second time, while the buffer already has the
/// method that returns the wanted form.
///
/// The receiver must be a variable or parameter of this file declared as a
/// `bytes.Buffer` or a pointer to one, or with a value made by `new(bytes.Buffer)`,
/// `&bytes.Buffer{}`, `bytes.NewBuffer` or `bytes.NewBufferString`. Reported are
/// conversions with the predeclared `string` of its `Bytes()` and conversions to `[]byte`
/// of its `String()`. The fix calls the other method, which returns the same content, so
/// it is safe.
pub(crate) struct BufferConversion(RuleInfo);

impl BufferConversion {
    pub(crate) fn new() -> Self {
        Self(info(
            "buffer-conversion",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "the content of a buffer is converted between string and bytes instead of read in the wanted form",
        ))
    }
}

impl Default for BufferConversion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BufferConversion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["bytes"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"bytes") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let args = arguments(call);
            let [inner] = args.as_slice() else { continue };
            let inner = unparen(*inner);
            let Some((receiver, method)) = method_call(inner) else { continue };
            if !arguments(inner).is_empty() || !buffer(&scopes, receiver) {
                continue;
            }
            let to_bytes =
                call.first_child().is_some_and(|t| t.kind() == SLICE_TYPE && t.text() == b"[]byte");
            let wanted = if is_builtin_call(&scopes, call, "string") && method == b"Bytes" {
                "String"
            } else if to_bytes && method == b"String" {
                "Bytes"
            } else {
                continue;
            };
            let replacement = format!("{}.{wanted}()", cx.text_of(receiver));
            let shown = cx.text_of(call).to_owned();
            cx.report(
                call,
                format!("`{shown}` copies the content again; `{replacement}` returns it directly"),
            )
            .fix(Applicability::Safe, format!("call `{wanted}`"), vec![replace(call, replacement.clone())])
            .emit();
        }
    }
}

/// Whether an expression is a variable known to hold a `bytes.Buffer` or a pointer to one.
fn buffer(scopes: &Scopes<'_>, receiver: SyntaxNode<'_>) -> bool {
    let receiver = unparen(receiver);
    if receiver.kind() != NAME {
        return false;
    }
    let Target::Decl(Decl { kind: DeclKind::Var | DeclKind::Param, ty, value, .. }) =
        scopes.resolve(receiver)
    else {
        return false;
    };
    let is_buffer = |t: SyntaxNode<'_>| {
        let t = if t.kind() == POINTER_TYPE { t.first_child() } else { Some(t) };
        t.is_some_and(|t| scopes.imported(t) == Some((b"bytes", b"Buffer")))
    };
    if let Some(ty) = ty {
        return is_buffer(ty);
    }
    let Some(value) = value.map(unparen) else { return false };
    if matches!(called(scopes, value), Some((b"bytes", b"NewBuffer" | b"NewBufferString"))) {
        return true;
    }
    if is_builtin_call(scopes, value, "new") {
        return arguments(value).first().is_some_and(|t| is_buffer(*t));
    }
    value.kind() == UNARY_EXPR
        && value.child_token(AMP).is_some()
        && value
            .first_child()
            .is_some_and(|l| l.kind() == COMPOSITE_LIT && l.first_child().is_some_and(is_buffer))
}
