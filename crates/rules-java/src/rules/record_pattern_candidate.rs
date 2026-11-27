use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{NAME, RECORD_COMPONENT, RECORD_DECL, RECORD_HEADER, TYPE_PATTERN};

use crate::scope::{Scopes, Target};
use crate::syntax::Call;

/// `if (o instanceof Point p) return p.x() + p.y();` binds the record only to take it
/// apart. A record pattern, `o instanceof Point(int x, int y)`, binds the components.
///
/// Reported is a type pattern of a record declared in the file whose variable is used at
/// least once and only as the receiver of calls of the record's accessors.
pub(crate) struct RecordPatternCandidate(RuleInfo);

impl RecordPatternCandidate {
    pub(crate) fn new() -> Self {
        Self(info(
            "record-pattern-candidate",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a value matched by a type pattern of a record is used only to call its accessors, which a record pattern would bind directly",
        ))
    }
}

impl Default for RecordPatternCandidate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RecordPatternCandidate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.nodes_of(RECORD_DECL).next().is_none() {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for pattern in cx.nodes_of(TYPE_PATTERN) {
            let Some(ty) = crate::scope::type_child(pattern) else { continue };
            let Some(simple) = crate::decl::simple_name(ty) else { continue };
            let Some(record) = super::local_types::declared(cx, simple).filter(|d| d.kind() == RECORD_DECL)
            else {
                continue;
            };
            let components: Vec<&[u8]> = record
                .child(RECORD_HEADER)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|c| c.kind() == RECORD_COMPONENT)
                .filter_map(|c| c.child(NAME).map(tx0_syntax::SyntaxNode::text))
                .collect();
            let Some(name) = pattern.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) else {
                continue;
            };
            let var = scopes.variables().find(|v| v.name == name);
            let Some(var) = var else { continue };
            let mut uses = 0;
            let only_accessors = scopes.references(var).all(|token| {
                uses += 1;
                let name_ref = token.parent();
                name_ref.parent().and_then(Call::of).is_some_and(|c| {
                    c.receiver == Some(name_ref) && c.arg_count() == 0 && components.contains(&c.name.text())
                })
            });
            let _ = Target::Unknown;
            if uses > 0 && only_accessors {
                found.push(pattern);
            }
        }
        for pattern in found {
            cx.report(pattern, "this record is only taken apart; a record pattern would bind its components")
                .emit();
        }
    }
}
