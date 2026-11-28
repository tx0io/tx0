//! A URL with a user name and password in it, such as `https://user:secret@host/`. The
//! credentials are in the page source for anyone to read (CWE-798).

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    CredentialsInUrl,
    "credentials-in-url",
    Recommended,
    ["security", "cwe-798"],
    "a URL in the page holds a user name and password"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        for name in ["href", "src", "action", "data", "formaction"] {
            let Some(attr) = element.attr(name) else { continue };
            let Some(url) = attr.literal() else { continue };
            let Some((_, rest)) = url.split_once("://") else { continue };
            let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
            let Some((userinfo, _)) = authority.rsplit_once('@') else { continue };
            if let Some((user, password)) = userinfo.split_once(':')
                && !user.is_empty()
                && !password.is_empty()
            {
                cx.report(doc.attr_node(attr), "the URL holds a password").emit();
            }
        }
    }
}
