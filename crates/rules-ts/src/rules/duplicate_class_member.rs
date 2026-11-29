use std::collections::HashMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, SyntaxToken};
use tx0_ts::kind::{
    BLOCK, CLASS_BODY, DECLARE_KW, EQ, GET_ACCESSOR, METHOD, PROPERTY_DECL, SET_ACCESSOR, STATIC_KW,
};

use super::info;
use crate::syntax::{key_text, member_name_token, recovered};

/// `class A { run() {} run() {} }`: a class member defined twice under the same name
/// replaces the first definition, which then never runs.
///
/// Static and instance members are kept apart. A getter and a setter of the same name make
/// one property. TypeScript's overload signatures and abstract methods have no body and
/// are not definitions, and fields count only with an initializer: without one they
/// declare a type, or a field that starts as `undefined` either way. Ambient classes,
/// declared with `declare class`, define nothing. Names are compared as keys: `'run'` and
/// `run` are the same. Computed names are not compared.
pub(crate) struct DuplicateClassMember(RuleInfo);

impl DuplicateClassMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-class-member",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a class defines a member twice",
        ))
    }
}

impl Default for DuplicateClassMember {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Value,
    Getter,
    Setter,
}

impl Rule for DuplicateClassMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let bodies = cx.nodes_of(CLASS_BODY);
        for body in bodies.filter(|b| b.parent().is_none_or(|c| c.child_token(DECLARE_KW).is_none())) {
            // The definitions so far of each name, static or not, in the order of the class.
            let mut seen: HashMap<(bool, String), Vec<(Part, SyntaxNode<'_>)>> = HashMap::new();
            for member in body.children() {
                let Some((name, token, part)) = definition(member) else { continue };
                let is_static = member.child_token(STATIC_KW).is_some_and(|s| s != token);
                let pair = |p: Part| {
                    (part == Part::Getter && p == Part::Setter) || (part == Part::Setter && p == Part::Getter)
                };
                let earlier = seen.entry((is_static, name)).or_default();
                let first = earlier.iter().find(|(p, _)| !pair(*p)).map(|e| e.1);
                if let Some(first) = first.filter(|_| !recovered(member)) {
                    let text = String::from_utf8_lossy(token.text()).into_owned();
                    let range = token.text_range();
                    cx.report_span(
                        Span::new(range.start, range.end),
                        crate::symbol(member),
                        format!("`{text}` is defined again, which replaces the earlier definition"),
                    )
                    .label(first, "first defined here")
                    .emit();
                }
                earlier.push((part, member));
            }
        }
    }
}

/// The name of a member that defines something, as a key, its token, and what it defines.
fn definition(member: SyntaxNode<'_>) -> Option<(String, SyntaxToken<'_>, Part)> {
    let kind = member.kind();
    let part = match kind {
        k if k == GET_ACCESSOR => Part::Getter,
        k if k == SET_ACCESSOR => Part::Setter,
        k if k == METHOD || k == PROPERTY_DECL => Part::Value,
        _ => return None,
    };
    let declared_only =
        if kind == PROPERTY_DECL { member.child_token(EQ).is_none() } else { member.child(BLOCK).is_none() };
    if declared_only {
        return None;
    }
    let token = member_name_token(member)?;
    Some((key_text(token)?, token, part))
}
