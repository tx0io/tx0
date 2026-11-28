use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, NAME};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, called, unparen};

/// `net.Dial("tcp", fmt.Sprintf("%s:%d", host, port))`: an IPv6 address contains colons,
/// so `::1:8080` cannot be split into host and port again and dialing it fails. An IPv6
/// host belongs in brackets, as `[::1]:8080`, which `net.JoinHostPort` writes.
///
/// Reported is a call of `fmt.Sprintf` whose format is `%s:%d`, `%s:%s`, `%v:%v`, `%s:%v`
/// or `%v:%d`, given as the address of `net.Dial`, `net.DialTimeout`, `net.Listen`,
/// `tls.Dial`, `http.ListenAndServe` or a `Dial` or `DialContext` method, directly or
/// through a local variable declared with it.
pub(crate) struct HostPortSprintf(RuleInfo);

impl HostPortSprintf {
    pub(crate) fn new() -> Self {
        Self(info(
            "host-port-sprintf",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a network address is formatted as host and port with a colon, which breaks for IPv6 hosts",
        ))
    }
}

impl Default for HostPortSprintf {
    fn default() -> Self {
        Self::new()
    }
}

const FORMATS: [&[u8]; 5] = [b"%s:%d", b"%s:%s", b"%v:%v", b"%s:%v", b"%v:%d"];

/// The `fmt.Sprintf` call that an address is, directly or through a local variable.
fn sprintf<'a>(scopes: &Scopes<'a>, address: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    let address = unparen(address);
    let call = if address.kind() == NAME {
        match scopes.resolve(address) {
            Target::Decl(Decl { kind: DeclKind::Var, value: Some(value), package_level: false, .. }) => {
                unparen(value)
            }
            _ => return None,
        }
    } else {
        address
    };
    if called(scopes, call) != Some((b"fmt", b"Sprintf")) {
        return None;
    }
    let format = scopes.constant_string(*arguments(call).first()?)?;
    FORMATS.contains(&format.as_slice()).then_some(call)
}

impl Rule for HostPortSprintf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"fmt") || !cx.text().contains(":%") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            let args = arguments(call);
            let address = match called(&scopes, call) {
                Some((b"net", b"Dial" | b"DialTimeout" | b"Listen") | (b"crypto/tls", b"Dial")) => {
                    args.get(1)
                }
                Some((b"net/http", b"ListenAndServe")) => args.first(),
                Some(_) => None,
                None => match crate::syntax::method_call(call) {
                    Some((_, b"Dial")) => args.get(1),
                    Some((_, b"DialContext")) => args.get(2),
                    _ => None,
                },
            };
            if let Some(found_call) = address.and_then(|a| sprintf(&scopes, *a)) {
                found.push(found_call);
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        found.dedup();
        for call in found {
            cx.report(call, "the address is joined with a plain colon, which an IPv6 host breaks")
                .note("join host and port with `net.JoinHostPort`")
                .emit();
        }
    }
}
