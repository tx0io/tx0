use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, SyntaxToken};
use tx0_ts::kind::{
    CLASS_BODY, CONSTRUCTOR, DECLARE_KW, DECORATOR, GET_ACCESSOR, METHOD, NAME, PARAM, PARAM_LIST,
    PRIVATE_KW, PRIVATE_NAME, PROPERTY_DECL, SET_ACCESSOR, STRING,
};

use super::{info, shape};
use crate::syntax::member_name_token;

/// A private member can only be used inside its class, so when the class never mentions
/// it, nothing does: the field, method or accessor is dead code that still has to be read
/// and kept compiling.
///
/// Members marked `private` in TypeScript, members named `#name`, and parameter properties
/// such as `constructor(private readonly cache: Cache)` are reported when no other token in
/// the class body has their name, as a property access, a `#name` or a string in an
/// element access. Decorated members, which frameworks read by reflection, are left alone,
/// and so are declaration files, which describe classes defined elsewhere.
pub(crate) struct UnreadPrivateMember(RuleInfo);

impl UnreadPrivateMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "unread-private-member",
            Tier::Default,
            Level::Warning,
            &["smell"],
            "a private field or method is never referenced inside its class",
        ))
    }
}

impl Default for UnreadPrivateMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnreadPrivateMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Declaration files describe classes whose bodies are elsewhere.
        if cx.path().ends_with(".d.ts") || cx.path().ends_with(".d.mts") || cx.path().ends_with(".d.cts") {
            return;
        }
        for body in cx.nodes_of(CLASS_BODY) {
            if body.parent().is_some_and(|c| c.child_token(DECLARE_KW).is_some()) {
                continue;
            }
            let mut names: Vec<SyntaxToken<'_>> = Vec::new();
            for member in body.children() {
                let kind = member.kind();
                if [PROPERTY_DECL, METHOD, GET_ACCESSOR, SET_ACCESSOR].contains(&kind)
                    && member.child(DECORATOR).is_none()
                {
                    let Some(name) = member_name_token(member) else { continue };
                    if name.kind() == PRIVATE_NAME || member.child_token(PRIVATE_KW).is_some() {
                        names.push(name);
                    }
                }
                if kind == CONSTRUCTOR {
                    names.extend(parameter_properties(member));
                }
            }
            if names.is_empty() {
                continue;
            }
            for name in names {
                if used(body, name) {
                    continue;
                }
                let message =
                    format!("the private member `{}` is never used", String::from_utf8_lossy(name.text()));
                cx.report_span(shape::span_of(name), crate::symbol(name.parent()), message).emit();
            }
        }
    }
}

/// The names of the private parameter properties of a constructor.
fn parameter_properties(constructor: SyntaxNode<'_>) -> Vec<SyntaxToken<'_>> {
    let Some(list) = constructor.child(PARAM_LIST) else { return Vec::new() };
    list.children()
        .filter(|p| p.kind() == PARAM && p.child_token(PRIVATE_KW).is_some() && p.child(DECORATOR).is_none())
        .filter_map(|p| p.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token))
        .collect()
}

/// Whether a token other than the declaring one in the class body has the member's name.
fn used(body: SyntaxNode<'_>, name: SyntaxToken<'_>) -> bool {
    let text = name.text();
    body.tokens().any(|t| {
        t != name
            && match t.kind() {
                k if k == STRING => {
                    t.text().len() == text.len() + 2 && &t.text()[1..t.text().len() - 1] == text
                }
                // Keywords such as `set` or `type` are names after a dot.
                _ => t.text() == text,
            }
    })
}
