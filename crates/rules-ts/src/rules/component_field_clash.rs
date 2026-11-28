use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARROW_FUNCTION, BLOCK, OBJECT_EXPR, PAREN_EXPR, RETURN_STMT};

use super::{info, vue};
use crate::syntax::unparen;

/// Vue puts props, data, computed properties, methods and what `setup` returns on the same
/// component instance. A name defined twice is shadowed by one of them, depending on the
/// order Vue applies them, and Vue warns.
///
/// Reported are names that appear in more than one of these options, when `data` and
/// `setup` return an object literal.
pub(crate) struct ComponentFieldClash(RuleInfo);

impl ComponentFieldClash {
    pub(crate) fn new() -> Self {
        Self(info(
            "component-field-clash",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a Vue component defines the same name in two of `props`, `data`, `computed`, `methods` and `setup`",
        ))
    }
}

impl Default for ComponentFieldClash {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComponentFieldClash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for options in vue::components(cx) {
            let mut seen: Vec<(String, &str)> =
                vue::prop_names(options).into_iter().map(|n| (n, "props")).collect();
            for group in ["data", "computed", "methods", "setup"] {
                let Some(value) = vue::member(options, group).and_then(vue::value) else { continue };
                let object = if value.kind() == OBJECT_EXPR && (group == "computed" || group == "methods") {
                    Some(value)
                } else if group == "data" || group == "setup" {
                    returned_object(value)
                } else {
                    None
                };
                let Some(object) = object else { continue };
                for (name, member) in vue::members(object) {
                    if let Some((_, first)) = seen.iter().find(|(n, _)| *n == name) {
                        cx.report(member, format!("`{name}` is also defined in `{first}`")).emit();
                    } else {
                        seen.push((name, group));
                    }
                }
            }
        }
    }
}

/// The object literal a function returns, as its expression body or its only `return`.
fn returned_object(function: tx0_syntax::SyntaxNode<'_>) -> Option<tx0_syntax::SyntaxNode<'_>> {
    if function.kind() == ARROW_FUNCTION {
        let body = function.children().last()?;
        if body.kind() == PAREN_EXPR || body.kind() == OBJECT_EXPR {
            return Some(unparen(body)).filter(|o| o.kind() == OBJECT_EXPR);
        }
    }
    let block = function.child(BLOCK)?;
    let ret = block.children().filter(|s| s.kind() == RETURN_STMT).last()?;
    ret.first_child().map(unparen).filter(|o| o.kind() == OBJECT_EXPR)
}
