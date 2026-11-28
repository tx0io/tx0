use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ANN_ASSIGN_STMT, ASSIGN_STMT, ATTRIBUTE_EXPR, BLOCK, CLASS_DEF, IDENT, NAME, STRING};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;

/// An attribute whose name starts with two underscores is renamed by Python to belong to its
/// class, so only code in that class can read it. When the class assigns it but never reads
/// it, the value is computed and stored for nothing, or the read that was meant uses another
/// name. Checked are `self.__name = ...` assignments in the methods of a class whose body
/// never mentions `__name` in any other way; names ending in two underscores are special and
/// not private.
pub(crate) struct WriteOnlyPrivateField(RuleInfo);

impl WriteOnlyPrivateField {
    pub(crate) fn new() -> Self {
        Self(info(
            "write-only-private-field",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a class assigns a private attribute `self.__name` that nothing reads",
        ))
    }
}

impl Default for WriteOnlyPrivateField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WriteOnlyPrivateField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DEF) {
            let Some(body) = class.child(BLOCK) else { continue };
            let mut assigned: Vec<SyntaxNode<'_>> = Vec::new();
            let mut read: Vec<&[u8]> = Vec::new();
            for attr in body.descendants().filter(|n| n.kind() == ATTRIBUTE_EXPR) {
                let Some(name) = attr.child_token(IDENT) else { continue };
                let text = name.text();
                if !text.starts_with(b"__") || text.ends_with(b"__") {
                    continue;
                }
                let target = attr.parent().is_some_and(|p| {
                    [ASSIGN_STMT, ANN_ASSIGN_STMT].contains(&p.kind()) && p.children().last() != Some(attr)
                });
                let on_self = attr.first_child().is_some_and(|o| o.kind() == NAME && o.text() == b"self");
                if target && on_self {
                    assigned.push(attr);
                } else {
                    read.push(text);
                }
            }
            // A name written in a string, as for `getattr`, or as a bare name counts as a use.
            let mut reported: Vec<&[u8]> = Vec::new();
            for attr in assigned {
                let Some(name) = attr.child_token(IDENT) else { continue };
                let n = name.text();
                if read.contains(&n) || reported.contains(&n) {
                    continue;
                }
                let mentions = body
                    .tokens()
                    .filter(|t| {
                        t.text() == n || (t.kind() == STRING && t.text().windows(n.len()).any(|w| w == n))
                    })
                    .count();
                let assignments = body
                    .descendants()
                    .filter(|a| {
                        a.kind() == ATTRIBUTE_EXPR && a.child_token(IDENT).is_some_and(|t| t.text() == n)
                    })
                    .count();
                if mentions > assignments {
                    continue;
                }
                reported.push(n);
                let shown = String::from_utf8_lossy(n).into_owned();
                cx.report(attr, format!("the private attribute `{shown}` is assigned but never read")).emit();
            }
        }
    }
}
