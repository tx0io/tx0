use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// A derived `Debug` prints every field. Once the struct is logged with `{:?}`, a password
    /// or token field ends up in the log. A manual `Debug` that redacts the field, or a wrapper
    /// type for secrets, keeps it out.
    DebugWithSecret, "derived-debug-shows-secret", Recommended, Warning, ["security", "cwe-532"],
    "a struct derives `Debug` and has a field named like a password, key or token, which `{:?}` prints in clear text"
}

impl DebugWithSecret {
    fn run(cx: &mut Context<'_>) {
        for item in cx.nodes_of(STRUCT) {
            let derives_debug = attrs(item).any(|a| {
                path_text(a) == "derive"
                    && a.descendants().any(|d| {
                        d.kind() == TOKEN_TREE
                            && cx.text_of(d).split(|c: char| !c.is_alphanumeric()).any(|w| w == "Debug")
                    })
            });
            if !derives_debug {
                continue;
            }
            let Some(fields) = item.child(RECORD_FIELD_LIST) else { continue };
            for field in fields.children().filter(|f| f.kind() == RECORD_FIELD) {
                let Some(name) = field.child(NAME) else { continue };
                let written = cx.text_of(name).to_ascii_lowercase();
                let secret = [
                    "password",
                    "passwd",
                    "secret",
                    "api_key",
                    "private_key",
                    "access_token",
                    "refresh_token",
                    "auth_token",
                ]
                .iter()
                .any(|w| written == *w || written.ends_with(&format!("_{w}")));
                let ty = field.children().last().map_or("", |t| cx.text_of(t));
                if secret && !ty.contains("Secret") && !ty.contains("Redact") && !ty.contains("Hidden") {
                    cx.report(name, format!("`{}` is printed by the derived `Debug`", cx.text_of(name)))
                        .note("implement `Debug` by hand and redact it, or wrap it in a secret type")
                        .emit();
                }
            }
        }
    }
}
