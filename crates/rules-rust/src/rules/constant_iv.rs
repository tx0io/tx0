use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::syntax::*;

declare! {
    /// A nonce or initialization vector must not repeat for one key. AES-GCM and
    /// ChaCha20-Poly1305 with a reused nonce leak the XOR of the plaintexts and let an
    /// attacker forge messages; CBC with a fixed IV shows which messages start alike
    /// (CWE-329). A constant written into the code repeats for every message. A fresh
    /// random nonce for each message, or a counter that never repeats, is needed.
    ///
    /// Reported where a nonce or IV is made from a byte string or array literal, and where
    /// such a literal is passed directly to `encrypt`. Tests are left out, as they use fixed
    /// test vectors.
    ConstantIv, "constant-iv", Recommended, Warning, ["security", "cwe-329"],
    "a nonce or initialization vector is a constant, so it repeats for every message"
}

impl ConstantIv {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("once") && !cx.text_has("Iv") && !cx.text_has("encrypt") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            let Some(path) = c.path() else { continue };
            let mut segments = path.rsplit("::");
            let (Some(method), Some(ty)) = (segments.next(), segments.next()) else { continue };
            let nonce_type = matches!(ty, "Nonce" | "XNonce" | "Iv" | "IV" | "Tag96" | "Nonce96");
            let constructor = matches!(
                method,
                "from_slice"
                    | "from"
                    | "clone_from_slice"
                    | "assume_unique_for_key"
                    | "try_assume_unique_for_key"
                    | "new"
            );
            if !nonce_type || !constructor {
                continue;
            }
            let Some(arg) = c.arguments().next() else { continue };
            if constant_bytes(arg) && !in_test(cx, call) {
                cx.report(arg, format!("the {} is a constant and repeats for every message", noun(ty)))
                    .note("generate a fresh random nonce for each message")
                    .emit();
            }
        }
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(m) = MethodCall::of(call) else { continue };
            if !matches!(text(m.name), "encrypt" | "encrypt_in_place" | "encrypt_in_place_detached")
                || m.arg_count() < 2
            {
                continue;
            }
            let Some(nonce) = m.arguments().next() else { continue };
            // `b"unique nonce".into()` or `GenericArray::from_slice(b"..")`.
            let inner = match MethodCall::of(unparen(nonce)) {
                Some(into) if into.named("into") && into.arg_count() == 0 => into.receiver,
                _ => match Call::of(unparen(nonce)) {
                    Some(from) if from.path_ends_with(&["GenericArray", "from_slice"]) => {
                        let Some(arg) = from.arguments().next() else { continue };
                        arg
                    }
                    _ => continue,
                },
            };
            if constant_bytes(inner) && !in_test(cx, call) {
                cx.report(inner, "the nonce is a constant and repeats for every message")
                    .note("generate a fresh random nonce for each message")
                    .emit();
            }
        }
    }
}

fn noun(ty: &str) -> &'static str {
    if ty.starts_with('I') { "initialization vector" } else { "nonce" }
}

/// Whether an expression is a byte string literal or an array of literals, possibly
/// borrowed: `b"unique nonce"`, `&[0u8; 12]`, `[1, 2, 3]`.
fn constant_bytes(expr: SyntaxNode<'_>) -> bool {
    let mut expr = unparen(expr);
    if expr.kind() == REF_EXPR {
        let Some(inner) = expr.first_child() else { return false };
        expr = unparen(inner);
    }
    match expr.kind() {
        LITERAL => expr.first_token().is_some_and(|t| matches!(t.kind(), BYTE_STRING | RAW_BYTE_STRING)),
        ARRAY_EXPR if expr.child_token(SEMICOLON).is_some() => {
            expr.first_child().and_then(int_value).is_some()
        }
        ARRAY_EXPR => {
            let mut elements = expr.children().filter(|c| c.kind() != ATTR).peekable();
            elements.peek().is_some() && elements.all(|e| int_value(e).is_some())
        }
        _ => false,
    }
}
