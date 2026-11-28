use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{CLASS_BODY, GET_ACCESSOR, OBJECT_EXPR, SET_ACCESSOR, STATIC_KW};

use super::{info, shape};
use crate::syntax::member_name_token;

/// A property with a setter and no getter can be written but reads as `undefined`, which
/// surprises every caller that reads back what it wrote. Either a getter belongs with it,
/// or a method says that the value goes in only.
///
/// Reported are setters in object literals and classes without a getter of the same name,
/// and the same staticness, in the same literal or class body. Computed names are left
/// alone.
pub(crate) struct SetterWithoutGetter(RuleInfo);

impl SetterWithoutGetter {
    pub(crate) fn new() -> Self {
        Self(info(
            "setter-without-getter",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a property has a setter but no getter, so reading it gives `undefined`",
        ))
    }
}

impl Default for SetterWithoutGetter {
    fn default() -> Self {
        Self::new()
    }
}

/// The name of an accessor and whether it is static.
fn key(accessor: SyntaxNode<'_>) -> Option<(Vec<u8>, bool)> {
    let name = member_name_token(accessor)?;
    Some((name.text().to_vec(), accessor.child_token(STATIC_KW).is_some()))
}

impl Rule for SetterWithoutGetter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SET_ACCESSOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for setter in cx.nodes_of(SET_ACCESSOR) {
            let Some(owner) = setter.parent().filter(|p| p.kind() == CLASS_BODY || p.kind() == OBJECT_EXPR)
            else {
                continue;
            };
            let Some(wanted) = key(setter) else { continue };
            let has_getter =
                owner.children().any(|m| m.kind() == GET_ACCESSOR && key(m).as_ref() == Some(&wanted));
            if has_getter {
                continue;
            }
            let Some(name) = member_name_token(setter) else { continue };
            let message = format!(
                "`{}` has a setter but no getter, so reading it gives `undefined`",
                String::from_utf8_lossy(name.text())
            );
            cx.report_span(shape::span_of(name), crate::symbol(setter), message).emit();
        }
    }
}
