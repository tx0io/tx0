use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{
    ASSIGN_EXPR, COMPACT_CONSTRUCTOR_DECL, CONSTRUCTOR_DECL, EXPR_STMT, METHOD_DECL, NAME, RECORD_COMPONENT,
    RECORD_DECL, RECORD_HEADER, RETURN_STMT,
};
use tx0_syntax::SyntaxNode;

use crate::decl;
use crate::syntax::unparen;

/// A record already has a canonical constructor that assigns its fields and accessors that
/// return them. Writing them out adds code that only restates the header.
///
/// Reported is a canonical constructor whose body only assigns each component to its
/// field, a compact constructor with an empty body, and an accessor whose body only returns
/// its field.
pub(crate) struct RedundantRecordMember(RuleInfo);

impl RedundantRecordMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-record-member",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a record declares a constructor or accessor that does exactly what the record would do without it",
        ))
    }
}

impl Default for RedundantRecordMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantRecordMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for record in cx.nodes_of(RECORD_DECL) {
            let components: Vec<&[u8]> = record
                .child(RECORD_HEADER)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|c| c.kind() == RECORD_COMPONENT)
                .filter_map(|c| c.child(NAME).map(tx0_syntax::SyntaxNode::text))
                .collect();
            for member in decl::members(record) {
                let kind = member.kind();
                let Some(body) = decl::body(member) else { continue };
                if decl::annotations(member).any(|a| a != b"Override") {
                    continue;
                }
                let redundant = if kind == COMPACT_CONSTRUCTOR_DECL {
                    body.first_child().is_none()
                } else if kind == CONSTRUCTOR_DECL {
                    canonical_assignments(member, body, &components)
                } else if kind == METHOD_DECL {
                    decl::parameters(member).is_empty()
                        && decl::name(member).is_some_and(|n| components.contains(&n))
                        && returns_field(body, decl::name(member).unwrap_or_default())
                } else {
                    false
                };
                if redundant {
                    found.push(member);
                }
            }
        }
        for member in found {
            cx.report(member.child(NAME).unwrap_or(member), "the record already provides this member").emit();
        }
    }
}

/// Whether a constructor takes the components in order and only assigns each to its field.
fn canonical_assignments(ctor: SyntaxNode<'_>, body: SyntaxNode<'_>, components: &[&[u8]]) -> bool {
    let params: Vec<&[u8]> = decl::parameters(ctor).iter().filter_map(|p| decl::name(*p)).collect();
    if params != components || body.children().count() != components.len() {
        return false;
    }
    body.children().all(|stmt| {
        let Some(assign) = stmt.first_child().filter(|a| stmt.kind() == EXPR_STMT && a.kind() == ASSIGN_EXPR)
        else {
            return false;
        };
        let Some(op) = crate::syntax::operation(assign).filter(|o| o.operator == "=") else { return false };
        let target = op.left.kind() == tx0_java::kind::FIELD_ACCESS
            && op.left.first_child().is_some_and(|t| t.kind() == tx0_java::kind::THIS_EXPR)
            && op.left.last_token().is_some_and(|t| t.text() == op.right.text());
        target && op.right.kind() == tx0_java::kind::NAME_REF
    })
}

/// Whether a body is only `return name;` or `return this.name;`.
fn returns_field(body: SyntaxNode<'_>, name: &[u8]) -> bool {
    let mut statements = body.children();
    let (Some(stmt), None) = (statements.next(), statements.next()) else { return false };
    let Some(value) = stmt.first_child().filter(|_| stmt.kind() == RETURN_STMT).map(unparen) else {
        return false;
    };
    if value.kind() == tx0_java::kind::NAME_REF {
        return value.text() == name;
    }
    value.kind() == tx0_java::kind::FIELD_ACCESS
        && value
            .first_child()
            .is_some_and(|t| t.kind() == tx0_java::kind::THIS_EXPR && t.first_child().is_none())
        && value.last_token().is_some_and(|t| t.text() == name)
}
