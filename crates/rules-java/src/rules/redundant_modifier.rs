use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{
    ABSTRACT_KW, ANNOTATION_TYPE_DECL, BLOCK, CLASS_BODY, CLASS_DECL, CONSTRUCTOR_DECL, ENUM_BODY, ENUM_DECL,
    FIELD_DECL, FINAL_KW, INTERFACE_DECL, METHOD_DECL, MODIFIERS, PRIVATE_KW, PUBLIC_KW, RECORD_DECL,
    STATIC_KW,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxKind, SyntaxNode};

use super::info;
use super::support::has_modifier;

/// Some modifiers say what the language already implies, and only add words:
///
/// - `public` and `abstract` on the methods of an interface, and `public`, `static` and
///   `final` on its fields and `public` and `static` on its member types;
/// - `static` on an interface, enum or record declared inside another type;
/// - `final` on a record, and `private` on the constructor of an enum;
/// - `final` on a method of a `final` class or on a `private` method.
///
/// The fix removes the modifier.
pub(crate) struct RedundantModifier(RuleInfo);

impl RedundantModifier {
    pub(crate) fn new() -> Self {
        Self(info(
            "implied-modifier",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a modifier states what the language already implies",
        ))
    }
}

impl Default for RedundantModifier {
    fn default() -> Self {
        Self::new()
    }
}

const TYPES: [SyntaxKind; 5] = [CLASS_DECL, INTERFACE_DECL, ENUM_DECL, RECORD_DECL, ANNOTATION_TYPE_DECL];

impl Rule for RedundantModifier {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[MODIFIERS])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for modifiers in cx.nodes_of(MODIFIERS) {
            let Some(decl) = modifiers.parent() else { continue };
            let owner = decl
                .parent()
                .filter(|b| b.kind() == CLASS_BODY || b.kind() == ENUM_BODY)
                .and_then(SyntaxNode::parent);
            let owner_kind = owner.map(tx0_syntax::SyntaxNode::kind);
            let in_interface =
                matches!(owner_kind, Some(k) if k == INTERFACE_DECL || k == ANNOTATION_TYPE_DECL);
            let kind = decl.kind();
            let mut redundant: Vec<(SyntaxKind, &str, &str)> = Vec::new();
            if in_interface {
                if kind == METHOD_DECL {
                    redundant.push((PUBLIC_KW, "interface methods", "public"));
                    if decl.child(BLOCK).is_none() {
                        redundant.push((
                            ABSTRACT_KW,
                            "interface methods",
                            "abstract unless they have a body",
                        ));
                    }
                } else if kind == FIELD_DECL {
                    redundant.push((PUBLIC_KW, "interface fields", "public"));
                    redundant.push((STATIC_KW, "interface fields", "static"));
                    redundant.push((FINAL_KW, "interface fields", "final"));
                } else if TYPES.contains(&kind) {
                    redundant.push((PUBLIC_KW, "member types of interfaces", "public"));
                    redundant.push((STATIC_KW, "member types of interfaces", "static"));
                }
            } else if owner.is_some()
                && [INTERFACE_DECL, ENUM_DECL, RECORD_DECL, ANNOTATION_TYPE_DECL].contains(&kind)
            {
                redundant.push((STATIC_KW, "nested interfaces, enums and records", "static"));
            }
            if kind == RECORD_DECL {
                redundant.push((FINAL_KW, "records", "final"));
            }
            if kind == CONSTRUCTOR_DECL && owner_kind == Some(ENUM_DECL) {
                redundant.push((PRIVATE_KW, "enum constructors", "private"));
            }
            if kind == METHOD_DECL && !in_interface {
                let final_class = owner.is_some_and(|o| o.kind() == CLASS_DECL && has_modifier(o, FINAL_KW));
                if final_class {
                    redundant.push((FINAL_KW, "methods of a final class", "never overridden"));
                } else if has_modifier(decl, PRIVATE_KW) {
                    redundant.push((FINAL_KW, "private methods", "never overridden"));
                }
            }
            let present: Vec<_> = redundant
                .into_iter()
                .filter_map(|(k, subject, property)| {
                    modifiers.child_tokens().find(|t| t.kind() == k).map(|t| (t, subject, property))
                })
                .collect();
            if !present.is_empty() {
                found.push((modifiers, present));
            }
        }
        for (modifiers, present) in found {
            let mut tokens: Vec<_> = present.iter().map(|(t, ..)| *t).collect();
            tokens.sort_by_key(|t| t.id());
            let words: Vec<String> =
                tokens.iter().map(|t| String::from_utf8_lossy(t.text()).into_owned()).collect();
            let mut reasons: Vec<String> = Vec::new();
            let mut subjects: Vec<&str> = present.iter().map(|(_, s, _)| *s).collect();
            subjects.dedup();
            for subject in subjects {
                let properties: Vec<&str> =
                    present.iter().filter(|(_, s, _)| *s == subject).map(|(.., p)| *p).collect();
                reasons.push(format!("{subject} are {}", join_and(&properties)));
            }
            let edits = tokens
                .iter()
                .map(|token| {
                    let range = token.text_range();
                    // The modifier and the spaces after it, up to the next token.
                    let next = token.next_token();
                    let comment = next.is_some_and(|n| {
                        n.leading_trivia().any(|p| matches!(p.class(), tx0_syntax::TriviaClass::Comment))
                    });
                    let end =
                        if comment { range.end } else { next.map_or(range.end, |n| n.text_range().start) };
                    Edit { span: Span::new(range.start, end), replacement: String::new() }
                })
                .collect();
            let first = tokens[0].text_range();
            let last = tokens[tokens.len() - 1].text_range();
            let written = words.join(" ");
            let verb = if words.len() == 1 { "is" } else { "are" };
            cx.report_span(
                Span::new(first.start, last.end),
                crate::symbol(modifiers),
                format!("`{written}` {verb} redundant here: {}", reasons.join("; ")),
            )
            .fix(Applicability::Safe, format!("remove `{written}`"), edits)
            .emit();
        }
    }
}

/// Words joined with commas and a final "and".
fn join_and(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}
