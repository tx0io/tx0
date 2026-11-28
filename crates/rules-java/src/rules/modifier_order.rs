use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{
    ABSTRACT_KW, ANNOTATION, DEFAULT_KW, FINAL_KW, MINUS, MODIFIERS, NATIVE_KW, PRIVATE_KW, PROTECTED_KW,
    PUBLIC_KW, SEALED_KW, STATIC_KW, STRICTFP_KW, SYNCHRONIZED_KW, TRANSIENT_KW, VOLATILE_KW,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxToken};

use super::info;
use super::support::has_comment;

/// The Java Language Specification recommends one order for modifiers: access first
/// (`public`, `protected`, `private`), then `abstract` or `default`, `static`, `final` or
/// `sealed` and `non-sealed`, `transient`, `volatile`, `synchronized`, `native` and
/// `strictfp`. Code that keeps to it reads the same everywhere.
///
/// Annotations may stand anywhere among the modifiers, since annotations of the type often
/// stand right before it. The fix sorts the keywords when nothing but spaces stands between
/// them.
pub(crate) struct ModifierOrder(RuleInfo);

impl ModifierOrder {
    pub(crate) fn new() -> Self {
        Self(info(
            "modifier-order",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "modifiers are written in another order than the one the language specification recommends",
        ))
    }
}

impl Default for ModifierOrder {
    fn default() -> Self {
        Self::new()
    }
}

/// The place of a modifier keyword in the recommended order.
fn rank(token: SyntaxToken<'_>) -> Option<u8> {
    let kind = token.kind();
    Some(match kind {
        k if k == PUBLIC_KW || k == PROTECTED_KW || k == PRIVATE_KW => 0,
        k if k == ABSTRACT_KW || k == DEFAULT_KW => 1,
        k if k == STATIC_KW => 2,
        k if k == FINAL_KW || k == SEALED_KW => 3,
        k if k == TRANSIENT_KW => 4,
        k if k == VOLATILE_KW => 5,
        k if k == SYNCHRONIZED_KW => 6,
        k if k == NATIVE_KW => 7,
        k if k == STRICTFP_KW => 8,
        // `non` of `non-sealed`, which is a plain identifier token.
        _ if token.text() == b"non" => 3,
        _ => return None,
    })
}

impl Rule for ModifierOrder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[MODIFIERS])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for modifiers in cx.nodes_of(MODIFIERS) {
            // Keywords as (rank, text, first token, last token); `non-sealed` is three tokens.
            let mut words: Vec<(u8, String, SyntaxToken<'_>, SyntaxToken<'_>)> = Vec::new();
            let mut annotation_between = false;
            let mut elements = modifiers.elements().peekable();
            while let Some(element) = elements.next() {
                match element {
                    Element::Node(n) if n.kind() == ANNOTATION => annotation_between |= !words.is_empty(),
                    Element::Token(t) => {
                        let Some(r) = rank(t) else { continue };
                        if t.text() == b"non" {
                            let minus =
                                elements.next().and_then(Element::into_token).filter(|m| m.kind() == MINUS);
                            let sealed = elements
                                .next()
                                .and_then(Element::into_token)
                                .filter(|s| s.kind() == SEALED_KW);
                            if let (Some(_), Some(sealed)) = (minus, sealed) {
                                words.push((r, "non-sealed".to_owned(), t, sealed));
                            }
                            continue;
                        }
                        words.push((r, String::from_utf8_lossy(t.text()).into_owned(), t, t));
                    }
                    Element::Node(_) => {}
                }
            }
            let sorted = words.windows(2).all(|w| w[0].0 <= w[1].0);
            if sorted {
                continue;
            }
            let written: Vec<&str> = words.iter().map(|w| w.1.as_str()).collect();
            let mut ordered = words.clone();
            ordered.sort_by_key(|w| w.0);
            let expected: Vec<&str> = ordered.iter().map(|w| w.1.as_str()).collect();
            let start = words[0].2.text_range().start;
            let end = words[words.len() - 1].3.text_range().end;
            let fixable = !annotation_between && !has_comment(modifiers);
            found.push((modifiers, written.join(" "), expected.join(" "), Span::new(start, end), fixable));
        }
        for (modifiers, written, expected, span, fixable) in found {
            let report = cx.report(modifiers, format!("`{written}` is usually written `{expected}`"));
            if fixable {
                let edit = Edit { span, replacement: expected.clone() };
                report.fix(Applicability::Safe, format!("write `{expected}`"), vec![edit]).emit();
            } else {
                report.emit();
            }
        }
    }
}
