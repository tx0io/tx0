use tx0_rule::Context;
use tx0_rust::kind::LITERAL;

use crate::syntax::{in_test, string_literal};

declare! {
    /// An `http://` URL sends everything, cookies and tokens included, in clear text that
    /// anyone on the path can read or change (CWE-319). Local addresses and the reserved
    /// example domains are left alone.
    CleartextUrl, "cleartext-url", Strict, Note, ["security", "cwe-319"],
    "an `http://` URL to a remote host is written in the code"
}

const LOCAL: [&str; 9] =
    ["localhost", "127.", "0.0.0.0", "[::1]", "example.", "www.w3.org", "schemas.", "test.", "purl.org"];

impl CleartextUrl {
    fn run(cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(value) = string_literal(literal) else { continue };
            let Some(rest) = value.strip_prefix("http://") else { continue };
            if rest.is_empty()
                || LOCAL.iter().any(|l| rest.starts_with(l))
                || rest.starts_with('{')
                || in_test(cx, literal)
            {
                continue;
            }
            cx.report(literal, "this URL uses plain `http`").note("use `https`").emit();
        }
    }
}
