use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, ATTRIBUTE_EXPR, CALL_EXPR, CLASS_DEF, IDENT, NAME};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, Keyword, callee, calls_named, keyword_constant, sole_value};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `hashlib.sha256(password.encode()).hexdigest()`: general-purpose hashes are built to
/// be fast, so whoever gets the stored hashes can try billions of guesses per second on a
/// graphics card, and the same password always gives the same hash, which lookup tables
/// exploit (CWE-916). Password hashes such as `hashlib.scrypt`, `hashlib.pbkdf2_hmac`,
/// bcrypt or Argon2 are slow and salted on purpose.
///
/// Reported are the constructors of `hashlib` (`md5`, `sha1`, the SHA-2, SHA-3 and BLAKE2
/// families, `new`) given data that mentions a variable or attribute named as a password,
/// such as `password`, `passwd`, `pwd` or `new_password`, and `update` called with such
/// data on an object made by one of them. Calls with `usedforsecurity=False` are left
/// alone, and so are the classes of password hasher frameworks (a base class whose name
/// ends in `Hasher`), which implement old formats on purpose. Clients that hash a password
/// because a remote service asks for it still make findings, which is why the rule is
/// strict.
pub(crate) struct PasswordHashedWithDigest(RuleInfo);

impl PasswordHashedWithDigest {
    pub(crate) fn new() -> Self {
        Self(info(
            "password-hashed-with-digest",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-916"],
            "a password goes into a fast general-purpose hash such as SHA-256 instead of a password hash",
        ))
    }
}

impl Default for PasswordHashedWithDigest {
    fn default() -> Self {
        Self::new()
    }
}

const CONSTRUCTORS: &[&str] = &[
    "hashlib.md5",
    "hashlib.sha1",
    "hashlib.sha224",
    "hashlib.sha256",
    "hashlib.sha384",
    "hashlib.sha512",
    "hashlib.sha3_224",
    "hashlib.sha3_256",
    "hashlib.sha3_384",
    "hashlib.sha3_512",
    "hashlib.blake2b",
    "hashlib.blake2s",
    "hashlib.new",
];

impl Rule for PasswordHashedWithDigest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("hashlib") || !(cx.text_has("pass") || cx.text_has("pwd")) {
            return;
        }
        let mut scopes = None;
        let mut found = Vec::new();
        for (call, name) in calls_named(cx, &mut scopes, CONSTRUCTORS) {
            let Some(args) = Args::of(call) else { continue };
            if args.keyword("usedforsecurity").and_then(keyword_constant) == Some(Keyword::False) {
                continue;
            }
            let data = if name == "hashlib.new" { args.get(1, "data") } else { args.get(0, "data") };
            if let Some(data) = data.filter(|d| mentions_password(*d)) {
                found.push(data);
            }
        }
        if cx.text_has("update") {
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            for call in cx.nodes_of(CALL_EXPR) {
                let Some(target) = call.first_child().map(unparen).filter(|t| t.kind() == ATTRIBUTE_EXPR)
                else {
                    continue;
                };
                if target.last_token().map(tx0_syntax::SyntaxToken::text) != Some(b"update") {
                    continue;
                }
                let Some(data) = Args::of(call).and_then(|a| a.positional.first().copied()) else { continue };
                if !mentions_password(data) {
                    continue;
                }
                let Some(receiver) = target.first_child().map(unparen) else { continue };
                let receiver =
                    if receiver.kind() == NAME { sole_value(scopes, receiver) } else { Some(receiver) };
                let made_by_hashlib = receiver.map(unparen).is_some_and(|r| {
                    r.kind() == CALL_EXPR
                        && callee(scopes, r).is_some_and(|q| CONSTRUCTORS.contains(&q.as_str()))
                        && Args::of(r).is_some_and(|a| {
                            a.keyword("usedforsecurity").and_then(keyword_constant) != Some(Keyword::False)
                        })
                });
                if made_by_hashlib {
                    found.push(data);
                }
            }
        }
        found.retain(|data| !in_hasher_class(*data));
        for data in found {
            cx.report(data, "this password is hashed with a fast general-purpose hash")
                .note("use a password hash such as `hashlib.scrypt`, bcrypt or Argon2, with a salt")
                .emit();
        }
    }
}

/// Whether a node is inside a class derived from a password hasher, such as Django's
/// `BasePasswordHasher`, which exists to read and write such formats.
fn in_hasher_class(node: SyntaxNode<'_>) -> bool {
    node.ancestors().filter(|a| a.kind() == CLASS_DEF).any(|class| {
        class.child(ARG_LIST).is_some_and(|bases| {
            bases.children().any(|b| b.last_token().is_some_and(|t| t.text().ends_with(b"Hasher")))
        })
    })
}

/// Whether an expression mentions a variable or attribute named as a password.
fn mentions_password(data: SyntaxNode<'_>) -> bool {
    std::iter::once(data).chain(data.descendants()).any(|n| {
        let ident = match n.kind() {
            k if k == NAME => n.first_token(),
            k if k == ATTRIBUTE_EXPR => n.child_token(IDENT),
            _ => None,
        };
        // A called name is a function, such as `get_password_hint(...)`.
        let called = n.parent().is_some_and(|p| p.kind() == CALL_EXPR && p.first_child() == Some(n));
        !called && ident.is_some_and(|t| password_name(t.text()))
    })
}

fn password_name(name: &[u8]) -> bool {
    let lower = String::from_utf8_lossy(name).to_ascii_lowercase();
    let lower = lower.trim_start_matches('_');
    ["password", "passwd", "pwd", "passphrase"]
        .iter()
        .any(|p| lower == *p || lower.ends_with(&format!("_{p}")) || (p.len() > 3 && lower.ends_with(p)))
}
