use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{FALSE_KW, FIELD_ACCESS, LITERAL, NAME_REF, TRUE_KW};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{calls_named, receiver_is, string_value};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// A file that every user of the machine may write can be changed or replaced by any of
/// them: a script, a configuration or data the program trusts later.
///
/// Reported: `PosixFilePermissions.fromString` with write permission for others, as
/// `"rw-rw-rw-"`; the constant `PosixFilePermission.OTHERS_WRITE` among the elements of
/// `Set.of` or `EnumSet.of`; and `File.setWritable(true,
/// false)`, whose `false` grants the permission to everyone rather than only the owner.
pub(crate) struct WorldWritable(RuleInfo);

impl WorldWritable {
    pub(crate) fn new() -> Self {
        Self(info(
            "world-writable",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-732"],
            "a file is given write permission for every user",
        ))
    }
}

impl Default for WorldWritable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WorldWritable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["fromString", "setWritable"]) {
            if call.named("fromString") {
                let others_write = receiver_is(&scopes, &call, "PosixFilePermissions")
                    && call
                        .arguments()
                        .next()
                        .and_then(string_value)
                        .is_some_and(|p| p.len() == 9 && p.as_bytes()[7] == b'w');
                if others_write {
                    found.push(node);
                }
            } else {
                let mut args = call.arguments();
                if let (Some(a), Some(b), None) = (args.next(), args.next(), args.next())
                    && literal(a, TRUE_KW)
                    && literal(b, FALSE_KW)
                {
                    found.push(node);
                }
            }
        }
        for access in cx.nodes_of(FIELD_ACCESS) {
            if access.last_token().is_some_and(|t| t.text() == b"OTHERS_WRITE") && in_set_of(access) {
                found.push(access);
            }
        }
        for name in cx.nodes_of(NAME_REF) {
            let statically_imported = name.text() == b"OTHERS_WRITE"
                && in_set_of(name)
                && scopes.resolve(name) == crate::scope::Target::Unknown
                && scopes.imports().iter().any(|i| i.is_static && i.path.contains("PosixFilePermission"));
            if statically_imported {
                found.push(name);
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for node in found {
            cx.report(node, "every user of the machine is allowed to write this file")
                .note("permissions for the owner, or the owner's group, are usually enough")
                .emit();
        }
    }
}

fn literal(expr: SyntaxNode<'_>, keyword: tx0_syntax::SyntaxKind) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == keyword)
}

/// Whether an expression is an element of a set built with `of`.
fn in_set_of(expr: SyntaxNode<'_>) -> bool {
    expr.parent()
        .filter(|p| p.kind() == tx0_java::kind::ARG_LIST)
        .and_then(SyntaxNode::parent)
        .and_then(crate::syntax::Call::of)
        .is_some_and(|c| c.named("of"))
}
