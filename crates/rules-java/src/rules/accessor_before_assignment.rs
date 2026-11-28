use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{
    ASSIGN_EXPR, COMPACT_CONSTRUCTOR_DECL, CONSTRUCTOR_DECL, FIELD_ACCESS, METHOD_CALL, NAME,
    RECORD_COMPONENT, RECORD_DECL, RECORD_HEADER, THIS_EXPR,
};

use crate::decl;
use crate::syntax::Call;

/// In a compact constructor the fields are assigned only after its body has run, so an
/// accessor called there returns `null`, 0 or `false`, not the argument. The parameter of
/// the same name holds the value.
///
/// Reported is a call of a component's accessor, without arguments and on `this` or no
/// receiver, in a compact constructor, or in a canonical constructor before the statement
/// that assigns that field.
pub(crate) struct AccessorBeforeAssignment(RuleInfo);

impl AccessorBeforeAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "accessor-before-assignment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a record's constructor calls a component accessor before the component's field is assigned, so it reads the default value",
        ))
    }
}

impl Default for AccessorBeforeAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AccessorBeforeAssignment {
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
                let compact = member.kind() == COMPACT_CONSTRUCTOR_DECL;
                if !compact && member.kind() != CONSTRUCTOR_DECL {
                    continue;
                }
                let Some(body) = decl::body(member) else { continue };
                for call_node in body.descendants().filter(|d| d.kind() == METHOD_CALL) {
                    let Some(call) = Call::of(call_node) else { continue };
                    let own =
                        call.receiver.is_none_or(|r| r.kind() == THIS_EXPR && r.first_child().is_none());
                    if !own || call.arg_count() != 0 || !components.contains(&call.name.text()) {
                        continue;
                    }
                    if crate::syntax::enclosing(call_node)
                        .take_while(|a| *a != body)
                        .any(|a| crate::syntax::is_body(a))
                    {
                        continue;
                    }
                    let assigned_before = !compact
                        && body.descendants().filter(|d| d.kind() == ASSIGN_EXPR).any(|assign| {
                            assign.text_range().end <= call_node.text_range().start
                                && assign.first_child().is_some_and(|t| {
                                    t.kind() == FIELD_ACCESS
                                        && t.last_token().is_some_and(|n| n.text() == call.name.text())
                                })
                        });
                    if !assigned_before {
                        found.push(call_node);
                    }
                }
            }
        }
        for node in found {
            cx.report(node, "this accessor runs before its field is assigned and returns the default value")
                .emit();
        }
    }
}
