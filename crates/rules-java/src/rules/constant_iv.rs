use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARRAY_INIT, CLASS_TYPE, DIM_EXPR, FINAL_KW, NEW_ARRAY_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{initializer, news_of};
use crate::scope::{Scopes, VarKind};
use crate::strings::is_constant_text;
use crate::syntax::{Call, unparen};

/// `new IvParameterSpec(new byte[16])` or an IV spelled out in the code gives every message
/// the same initialization vector. With CBC, equal starts of messages then encrypt equally;
/// with GCM or CTR, reusing an IV under one key gives the key stream away.
///
/// An IV counts as fixed when it is an array initializer, the bytes of a string literal, a
/// new array that is never filled, or a variable that holds one of these: a `final` field,
/// or a local variable that is used nowhere else. Some protocols prescribe a zero IV, as
/// with a key used for a single message, so the rule is not in the default tier.
pub(crate) struct ConstantIv(RuleInfo);

impl ConstantIv {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-iv",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-329"],
            "an initialization vector is a constant or an array of zeros",
        ))
    }
}

impl Default for ConstantIv {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantIv {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::NEW_EXPR]).tokens(&["IvParameterSpec", "GCMParameterSpec"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in news_of(cx, &["IvParameterSpec", "GCMParameterSpec"]) {
            let Some(ty) = expr.child(CLASS_TYPE) else { continue };
            let Some(class) = ty.last_token() else { continue };
            let position = match class.text() {
                b"IvParameterSpec" => 0,
                b"GCMParameterSpec" => 1,
                _ => continue,
            };
            let Some(args) = expr.child(tx0_java::kind::ARG_LIST) else { continue };
            let Some(iv) = args.children().nth(position) else { continue };
            if let Some(what) = fixed(&scopes, iv) {
                found.push((expr, what));
            }
        }
        for (expr, what) in found {
            cx.report(expr, format!("the initialization vector is {what}"))
                .note("a fresh random IV for every message, as from `SecureRandom.nextBytes`, keeps equal messages apart")
                .emit();
        }
    }
}

/// What makes an IV fixed, for the message, if it is.
fn fixed(scopes: &Scopes<'_>, iv: SyntaxNode<'_>) -> Option<&'static str> {
    let iv = unparen(iv);
    if let Some(what) = constant_bytes(iv) {
        return Some(what);
    }
    let var = scopes.variable_of(iv)?;
    let init = initializer(var.node)?;
    let what = constant_bytes(unparen(init))?;
    let certain = match var.kind {
        VarKind::Field => var.has_modifier(FINAL_KW) && what != "an array of zeros",
        VarKind::Local => scopes.references(var).count() == 1,
        _ => false,
    };
    certain.then_some(what)
}

/// Whether an expression is a constant array of bytes.
fn constant_bytes(expr: SyntaxNode<'_>) -> Option<&'static str> {
    if expr.kind() == NEW_ARRAY_EXPR {
        if expr.child(ARRAY_INIT).is_some() {
            return Some("a constant");
        }
        if expr.child(DIM_EXPR).is_some() {
            return Some("an array of zeros");
        }
        return None;
    }
    if expr.kind() == ARRAY_INIT {
        return Some("a constant");
    }
    let call = Call::of(expr)?;
    (call.named("getBytes") && call.receiver.is_some_and(is_constant_text)).then_some("a constant")
}
