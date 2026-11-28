use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_diagnostics::{Edit, Span};
use tx0_java::kind::{ABSTRACT_KW, CLASS_DECL, CONSTRUCTOR_DECL, MODIFIERS, PUBLIC_KW};

/// An abstract class cannot be instantiated, so its constructors are only ever called by
/// subclasses. `protected` says so; `public` suggests a use that does not exist.
///
/// The fix writes `protected`.
pub(crate) struct PublicAbstractConstructor(RuleInfo);

impl PublicAbstractConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-abstract-constructor",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an abstract class has a public constructor, though only subclasses can call it",
        ))
    }
}

impl Default for PublicAbstractConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PublicAbstractConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !crate::decl::has_modifier(class, ABSTRACT_KW) {
                continue;
            }
            for ctor in crate::decl::members(class).filter(|m| m.kind() == CONSTRUCTOR_DECL) {
                if let Some(keyword) =
                    ctor.child(MODIFIERS).and_then(|m| m.child_tokens().find(|t| t.kind() == PUBLIC_KW))
                {
                    found.push(keyword);
                }
            }
        }
        for keyword in found {
            let range = keyword.text_range();
            let edit = Edit { span: Span::new(range.start, range.end), replacement: "protected".to_owned() };
            let symbol = crate::symbol(keyword.parent());
            cx.report_span(
                Span::new(range.start, range.end),
                symbol,
                "only subclasses can call the constructor of an abstract class",
            )
            .fix(Applicability::Safe, "make it protected", vec![edit])
            .emit();
        }
    }
}
