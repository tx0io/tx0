use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, INDEX_EXPR, SELECTOR_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::http::{request_param, response_writer};
use crate::scope::{self, Scopes};
use crate::syntax::{method_call, unparen};

/// `r.Header["content-type"]`: `net/http` stores the headers it reads under their
/// canonical names, such as `Content-Type`, so indexing the map with any other spelling
/// finds nothing. `r.Header.Get` and `Values` turn the name into its canonical form first.
///
/// Reported is an index into `r.Header` of a parameter declared as `*http.Request`, or
/// into `w.Header()` of one declared as `http.ResponseWriter`, with a constant name that
/// differs from its canonical form, where the index is read rather than assigned.
pub(crate) struct NonCanonicalHeaderKey(RuleInfo);

impl NonCanonicalHeaderKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "non-canonical-header-key",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a header is looked up in the map under a spelling that `net/http` never stores",
        ))
    }
}

impl Default for NonCanonicalHeaderKey {
    fn default() -> Self {
        Self::new()
    }
}

/// The canonical form of a header name: the first letter and every letter after a hyphen
/// in upper case, the others in lower case. Names with a space or other characters that
/// may not appear in a header name are kept as they are.
fn canonical(name: &[u8]) -> Vec<u8> {
    let valid = name.iter().all(|&b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b));
    if !valid {
        return name.to_vec();
    }
    let mut upper = true;
    name.iter()
        .map(|&b| {
            let out = if upper { b.to_ascii_uppercase() } else { b.to_ascii_lowercase() };
            upper = b == b'-';
            out
        })
        .collect()
}

impl Rule for NonCanonicalHeaderKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") || !cx.text().contains("Header") {
            return;
        }
        let scopes = Scopes::of(cx);
        for index in cx.nodes_of(INDEX_EXPR) {
            let Some(map) = index.first_child().map(unparen) else { continue };
            let headers = if map.kind() == SELECTOR_EXPR {
                map.child_token(tx0_go::kind::IDENT).is_some_and(|f| f.text() == b"Header")
                    && map.first_child().is_some_and(|r| request_param(&scopes, r))
            } else {
                matches!(method_call(map), Some((w, b"Header")) if response_writer(&scopes, w))
            };
            if !headers {
                continue;
            }
            let assigned = index.parent().and_then(tx0_syntax::SyntaxNode::parent).is_some_and(|stmt| {
                stmt.kind() == ASSIGN_STMT
                    && stmt.first_child().is_some_and(|l| crate::syntax::inside(index, l))
            });
            if assigned {
                continue;
            }
            let Some(key) = index.children().nth(1) else { continue };
            let Some(name) = scopes.constant_string(key) else { continue };
            let wanted = canonical(&name);
            if wanted != name {
                cx.report(
                    key,
                    format!(
                        "headers are stored as `{}`, so this lookup finds nothing",
                        String::from_utf8_lossy(&wanted)
                    ),
                )
                .note("use `Get` or `Values`, or the canonical name")
                .emit();
            }
        }
    }
}
