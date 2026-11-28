use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{
    CHAR_LITERAL, CLASS_TYPE, DECLARATOR, FALSE_KW, FIELD_DECL, FINAL_KW, FLOAT_LITERAL, INT_LITERAL,
    LITERAL, NAME, NULL_KW, PRIMITIVE_TYPE,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{has_modifier, initializer};
use crate::syntax::unparen;

/// A field is `0`, `false` or `null` before any initializer runs, so `private int count = 0;`
/// spells out what is already the case. The fix removes the initializer; it is unsafe,
/// because an explicit initializer runs after the superclass constructor and so resets a
/// value that an overridden method called from there may have set.
///
/// `final` fields need their initializer and are left alone.
pub(crate) struct DefaultValueInitializer(RuleInfo);

impl DefaultValueInitializer {
    pub(crate) fn new() -> Self {
        Self(info(
            "default-value-initializer",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a field initializer repeats the value the field has before it runs",
        ))
    }
}

impl Default for DefaultValueInitializer {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a literal is the default value of a field of the given type node.
fn is_default(ty: SyntaxNode<'_>, value: SyntaxNode<'_>) -> bool {
    let value = unparen(value);
    if value.kind() != LITERAL {
        return false;
    }
    let Some(token) = value.first_token() else { return false };
    if ty.kind() == CLASS_TYPE || ty.kind() == tx0_java::kind::ARRAY_TYPE {
        return token.kind() == NULL_KW;
    }
    if ty.kind() != PRIMITIVE_TYPE {
        return false;
    }
    let text = String::from_utf8_lossy(token.text()).to_ascii_lowercase().replace('_', "");
    match token.kind() {
        k if k == FALSE_KW => true,
        k if k == INT_LITERAL => text.trim_end_matches('l') == "0" || text == "0x0",
        k if k == FLOAT_LITERAL => {
            let digits = text.trim_end_matches(['f', 'd']);
            !digits.contains('e') && digits.chars().all(|c| c == '0' || c == '.') && digits.contains('0')
        }
        k if k == CHAR_LITERAL => text == "'\\u0000'" || text == "'\\0'",
        _ => false,
    }
}

impl Rule for DefaultValueInitializer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FIELD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for field in cx.nodes_of(FIELD_DECL) {
            if has_modifier(field, FINAL_KW) {
                continue;
            }
            let in_interface = field
                .parent()
                .and_then(SyntaxNode::parent)
                .is_some_and(|d| d.kind() == tx0_java::kind::INTERFACE_DECL);
            let Some(ty) = field
                .children()
                .find(|c| [PRIMITIVE_TYPE, CLASS_TYPE, tx0_java::kind::ARRAY_TYPE].contains(&c.kind()))
            else {
                continue;
            };
            if in_interface {
                continue;
            }
            for decl in field.children().filter(|d| d.kind() == DECLARATOR) {
                if decl.child(tx0_java::kind::DIMS).is_some() {
                    continue;
                }
                let Some(value) = initializer(decl) else { continue };
                if is_default(ty, value) {
                    found.push((decl, value));
                }
            }
        }
        for (decl, value) in found {
            let name =
                decl.child(NAME).map(|n| String::from_utf8_lossy(n.text()).into_owned()).unwrap_or_default();
            let end = decl.child(NAME).map_or(decl.text_range().start, |n| n.text_range().end);
            let span = Span::new(end, value.text_range().end);
            let text = cx.text_of(value).to_owned();
            cx.report(decl, format!("`{name}` is initialized to `{text}`, its default value"))
                .fix(
                    Applicability::Unsafe,
                    "remove the initializer",
                    vec![Edit { span, replacement: String::new() }],
                )
                .emit();
        }
    }
}
