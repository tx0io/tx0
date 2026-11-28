//! A form with a password field that is sent with GET, which is what a form without
//! `method` does. The password ends up in the address, the browser history and server
//! logs (CWE-598).

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    PasswordInQuery,
    "password-in-query",
    Recommended,
    ["security", "cwe-598"],
    "a form sends a password in the URL"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (index, form) in doc.named("form") {
        if form.unknown("method")
            || form.bound("onsubmit")
            || form.attrs.iter().any(|a| a.name.contains("submit"))
        {
            continue;
        }
        if form.lower("method").is_some_and(|m| m != "get") {
            continue;
        }
        let password = (index + 1..form.end).find(|&i| {
            let e = &doc.elements[i];
            e.name == "input" && e.input_type().as_deref() == Some("password")
        });
        if let Some(password) = password {
            cx.report(doc.tag(form), "the form sends the password in the URL; use `method=\"post\"`")
                .label(doc.tag(&doc.elements[password]), "the password field")
                .emit();
        }
    }
}
