use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_BODY, DECLARATOR, ENUM_BODY, FIELD_DECL, METHOD_DECL, NAME};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::name_of;

/// A class with a field `URL` and a method `url()` has names that are easy to mix up when
/// reading or completing code.
///
/// Reported is a field whose name differs from a method of the same class only in case.
/// Names that are the same, as a field `name` and its accessor `name()`, are fine.
pub(crate) struct MemberNamesDifferByCase(RuleInfo);

impl MemberNamesDifferByCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "names-differ-by-case",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a field name differs from a method name only in case",
        ))
    }
}

impl Default for MemberNamesDifferByCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MemberNamesDifferByCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [CLASS_BODY, ENUM_BODY] {
            for body in cx.nodes_of(kind) {
                let methods: Vec<&str> =
                    body.children().filter(|m| m.kind() == METHOD_DECL).filter_map(name_of).collect();
                for field in body.children().filter(|m| m.kind() == FIELD_DECL) {
                    for decl in field.children().filter(|d| d.kind() == DECLARATOR) {
                        let Some(name) = name_of(decl) else { continue };
                        let clash = methods
                            .iter()
                            .find(|m| **m != name && m.eq_ignore_ascii_case(name))
                            .map(|m| format!("the method `{m}`"));
                        if let Some(clash) = clash {
                            found.push((decl.child(NAME).unwrap_or(decl), name.to_owned(), clash));
                        }
                    }
                }
            }
        }
        found.sort_by_key(|(n, ..)| n.id());
        for (node, name, clash) in found {
            cx.report(node, format!("the field `{name}` differs from {clash} only in case")).emit();
        }
    }
}
