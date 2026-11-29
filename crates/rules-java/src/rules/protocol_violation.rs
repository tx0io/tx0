use std::sync::OnceLock;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_TYPE, IDENT, METHOD_CALL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_typestate::{Protocols, check};

use super::flow::{Flow, node_at};
use super::info;
use crate::scope::Scopes;
use crate::syntax::Call;

/// `cipher.doFinal(data)` before `cipher.init(...)`, `rs.next()` after `rs.close()`, a
/// stream used again after a terminal operation, `iterator.remove()` twice in a row: the
/// JDK throws `IllegalStateException` or `SQLException` on every such call.
///
/// The protocols of these types are written as finite automata in the model file
/// `models/protocols.txt` (`Cipher`, `Mac`, `Signature`, the JDBC `Connection`,
/// `Statement`, `PreparedStatement` and `ResultSet`, `Stream`, `Iterator`, file streams,
/// readers and writers). Each object created in a method is followed through its paths;
/// a call is reported when it is wrong in every state the object can be in there. Methods
/// of the same file that the object is passed to are summarised first, bottom-up over the
/// calls of the file, with the state they leave the object in or a violation every path
/// through them runs into. An object stored in a field, passed to code nobody describes or
/// captured by a lambda is no longer followed.
pub(crate) struct ProtocolViolation(RuleInfo);

impl ProtocolViolation {
    pub(crate) fn new() -> Self {
        Self(info(
            "protocol-violation",
            Tier::All,
            Level::Error,
            &["bug"],
            "a method is called on an object in a state where its type's protocol forbids it, such as a cipher before `init` or a result set after `close`",
        ))
    }
}

fn protocols() -> &'static Protocols {
    static PROTOCOLS: OnceLock<Protocols> = OnceLock::new();
    PROTOCOLS.get_or_init(|| {
        Protocols::new(include_str!("../../models/protocols.txt")).expect("the protocols of the JDK compile")
    })
}

/// Whether the receiver of the call at `node` is a variable declared with a type of this
/// file or of an imported package outside the JDK, as `KStream stream = builder.stream(..)`:
/// the protocols name their creators by method name, and such an object is not the JDK type
/// whose creator has that name.
fn declared_elsewhere(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> bool {
    let Some(call) =
        std::iter::once(node).chain(node.ancestors()).find(|n| n.kind() == METHOD_CALL).and_then(Call::of)
    else {
        return false;
    };
    let Some(ty) = call.receiver.and_then(|r| scopes.variable_of(r)).and_then(|v| v.ty) else {
        return false;
    };
    if ty.kind() != CLASS_TYPE {
        return false;
    }
    // The last name before any type arguments, as `KStream` in `KStream<String, String>`.
    let Some(simple) = ty
        .tokens()
        .take_while(|t| t.text() != b"<")
        .filter(|t| t.kind() == IDENT)
        .last()
        .map(|t| t.text().to_vec())
    else {
        return false;
    };
    let simple = String::from_utf8_lossy(&simple).into_owned();
    scopes.declares_type(simple.as_bytes())
        || scopes.imports().iter().any(|i| {
            !i.is_static
                && !i.on_demand
                && i.path.rsplit('.').next() == Some(simple.as_str())
                && !i.path.starts_with("java.")
                && !i.path.starts_with("javax.")
        })
}

impl Rule for ProtocolViolation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !protocols().list().iter().any(|p| text.contains(p.owner.rsplit('.').next().unwrap_or(""))) {
            return;
        }
        let flow = Flow::of(cx);
        let bodies: Vec<_> = flow.bodies().map(|(b, _)| b).collect();
        let tree = cx.tree();
        let scopes = Scopes::new(tree);
        let mut found = Vec::new();
        for violations in check(&bodies, protocols()) {
            for v in violations {
                let Some(node) = node_at(tree, v.span) else { continue };
                if declared_elsewhere(&scopes, node) {
                    continue;
                }
                found.push((node, v));
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        found.dedup_by_key(|(n, _)| n.text_range().start);
        for (node, v) in found {
            let ty = v.protocol.rsplit('.').next().unwrap_or(&v.protocol);
            let states = v.states.join(" or ");
            let message = if v.through_call {
                format!("`{}` uses this `{ty}` in a way its state `{states}` does not allow", v.method)
            } else {
                format!(
                    "`{}` is called on a `{ty}` in state `{states}`, where its protocol does not allow it",
                    v.method
                )
            };
            cx.report(node, message)
                .note(format!("the protocol of `{}` is in models/protocols.txt", v.protocol))
                .emit();
        }
    }
}
