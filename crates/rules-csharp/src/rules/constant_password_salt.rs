use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ARG, ARG_LIST, ARRAY_CREATION, COLLECTION_EXPR, IDENT, IMPLICIT_ARRAY_CREATION, INITIALIZER_EXPR,
    LITERAL, NAME_REF, OBJECT_CREATION, VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{
    Call, calls_named, enclosing_body, enclosing_type, in_test_code, is_string_literal, text_has, unparen,
};
use crate::types::{declaration, type_child, type_text};

/// A salt makes the hash of one password differ between users and between systems, so that
/// one table of precomputed hashes cannot crack them all and equal passwords do not show as
/// equal hashes. A salt written in the code is the same for everyone and defeats both. Each
/// password needs its own random salt, from `RandomNumberGenerator`, stored next to the hash.
///
/// Reported is the salt argument of `new Rfc2898DeriveBytes(...)`, `Rfc2898DeriveBytes.Pbkdf2`
/// and `KeyDerivation.Pbkdf2` when it is fixed: an array of literal bytes, a zeroed
/// `new byte[n]`, the bytes of a string literal, or a variable or field of the file
/// initialized with literal bytes and used for nothing else. The constructors that take a
/// salt size make a random salt and are fine, and so is a zeroed array in a variable, which
/// is usually filled with random bytes before use. Tests, which use fixed salts to check
/// known results, are left alone.
pub(crate) struct ConstantPasswordSalt(RuleInfo);

impl ConstantPasswordSalt {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-password-salt",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-760"],
            "a password hash is derived with a salt fixed in the code",
        ))
    }
}

impl Default for ConstantPasswordSalt {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantPasswordSalt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !text_has(cx, &["Rfc2898DeriveBytes", "Pbkdf2"]) || in_test_code(cx, cx.tree().root()) {
            return;
        }
        let mut salts = Vec::new();
        for creation in cx.nodes_of(OBJECT_CREATION) {
            let ty = type_child(creation).map(type_text).unwrap_or_default();
            if ty.rsplit('.').next() != Some("Rfc2898DeriveBytes") {
                continue;
            }
            let args: Vec<SyntaxNode<'_>> = creation
                .child(ARG_LIST)
                .into_iter()
                .flat_map(SyntaxNode::children)
                .filter(|a| a.kind() == ARG)
                .collect();
            salts.extend(salt_argument(&args));
        }
        for call in calls_named(cx, &["Pbkdf2"]) {
            let args: Vec<SyntaxNode<'_>> = call.args.children().filter(|a| a.kind() == ARG).collect();
            salts.extend(salt_argument(&args));
        }
        for &salt in &salts {
            if fixed(salt, &salts) {
                cx.report(salt, "the salt of this password hash is fixed in the code")
                    .note("make a random salt for each password with `RandomNumberGenerator` and store it with the hash")
                    .emit();
            }
        }
    }
}

/// The salt among the arguments: the one named `salt`, or else the second.
fn salt_argument<'a>(args: &[SyntaxNode<'a>]) -> Option<SyntaxNode<'a>> {
    let named = |a: &SyntaxNode<'a>| a.child_tokens().find(|t| t.kind() == IDENT).map(|t| t.text().to_vec());
    if let Some(arg) = args.iter().find(|a| named(a).as_deref() == Some(b"salt")) {
        return arg.first_child();
    }
    let second = args.get(1)?;
    if named(second).is_some() {
        return None;
    }
    second.first_child()
}

/// Whether an expression is a fixed sequence of bytes: an array of literals, a zeroed
/// `new byte[n]`, the bytes of a string literal, or a variable or field whose initializer is
/// an array of literals or the bytes of a string literal and which is used for nothing but
/// the arguments in `uses`, so that no code fills it with random bytes.
pub(super) fn fixed(expr: SyntaxNode<'_>, uses: &[SyntaxNode<'_>]) -> bool {
    let expr = unparen(expr);
    if expr.kind() == ARRAY_CREATION && expr.child(INITIALIZER_EXPR).is_none() {
        return true;
    }
    if literal_bytes(expr) {
        return true;
    }
    if expr.kind() != NAME_REF || expr.children().next().is_some() {
        return false;
    }
    let Some(name) = expr.child_token(IDENT) else { return false };
    let name = name.text();
    let Some(decl) = declaration(expr, name) else { return false };
    let Some(declarator) = decl.parent().filter(|p| p.kind() == VAR_DECLARATOR) else { return false };
    let Some(value) = declarator.children().filter(|c| c.id() != decl.id()).last() else { return false };
    if !literal_bytes(unparen(value)) {
        return false;
    }
    let Some(scope) = enclosing_body(declarator).or_else(|| enclosing_type(declarator)) else { return false };
    scope
        .descendants()
        .filter(|n| n.kind() == NAME_REF && n.text() == name)
        .all(|n| uses.iter().any(|s| unparen(*s).id() == n.id()))
}

/// Whether an expression makes bytes from literals: an array of literal elements or the
/// bytes of a string literal.
fn literal_bytes(expr: SyntaxNode<'_>) -> bool {
    let kind = expr.kind();
    if kind == ARRAY_CREATION || kind == IMPLICIT_ARRAY_CREATION {
        return expr.child(INITIALIZER_EXPR).is_some_and(all_literals);
    }
    if kind == COLLECTION_EXPR || kind == INITIALIZER_EXPR {
        return all_literals(expr);
    }
    Call::of(expr).is_some_and(|c| {
        c.named("GetBytes") && c.arguments().next().is_some_and(|a| is_string_literal(unparen(a)))
    })
}

/// Whether every element of an initializer or collection expression is a literal, and
/// there is at least one.
fn all_literals(list: SyntaxNode<'_>) -> bool {
    let mut elements = list.children().map(unparen).peekable();
    elements.peek().is_some() && elements.all(|e| e.kind() == LITERAL)
}
