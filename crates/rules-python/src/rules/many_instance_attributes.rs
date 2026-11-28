use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_python::kind::{
    ANN_ASSIGN_STMT, ASSIGN_STMT, ATTRIBUTE_EXPR, AUG_ASSIGN_STMT, BLOCK, CLASS_DEF, FUNCTION_DEF, IDENT,
    NAME, PARAM, PARAMETERS,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use crate::metrics::name_span;

use super::info_with;

/// A class with many instance attributes holds a lot of state, and usually several concerns
/// that could live in classes of their own. Counted are the distinct names `x` in assignments
/// to `self.x` in the methods of the class, through the name of their first parameter.
pub(crate) struct ManyInstanceAttributes(RuleInfo);

impl ManyInstanceAttributes {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "many-instance-attributes",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "the methods of a class assign more attributes of `self` than the configured limit",
            &[("max", ParamValue::Integer(15), "the most instance attributes a class may assign")],
        ))
    }
}

impl Default for ManyInstanceAttributes {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManyInstanceAttributes {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for class in cx.nodes_of(CLASS_DEF) {
            let Some(body) = class.child(BLOCK) else { continue };
            let mut names: Vec<&[u8]> = Vec::new();
            for method in body.children().filter(|n| n.kind() == FUNCTION_DEF) {
                attributes(method, &mut names);
            }
            names.sort_unstable();
            names.dedup();
            let value = names.len();
            if i64::try_from(value).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let span = name_span(class);
            let name = class
                .child_token(IDENT)
                .map_or(String::new(), |t| String::from_utf8_lossy(t.text()).into_owned());
            cx.report_span(
                span,
                crate::symbol(class),
                format!("`{name}` has {value} instance attributes, more than {max}"),
            )
            .emit();
        }
    }
}

/// The names of the attributes of the first parameter that a method assigns.
fn attributes<'a>(method: SyntaxNode<'a>, names: &mut Vec<&'a [u8]>) {
    let Some(this) = method.child(PARAMETERS).and_then(|p| p.child(PARAM)).and_then(|p| p.child_token(IDENT))
    else {
        return;
    };
    for node in method.descendants() {
        if node.kind() != ATTRIBUTE_EXPR {
            continue;
        }
        let Some(parent) = node.parent() else { continue };
        let target = [ASSIGN_STMT, ANN_ASSIGN_STMT, AUG_ASSIGN_STMT].contains(&parent.kind())
            && parent.children().last() != Some(node);
        let object = node.first_child().filter(|o| o.kind() == NAME && o.text() == this.text());
        if let (true, Some(_), Some(attr)) = (target, object, node.child_token(IDENT)) {
            names.push(attr.text());
        }
    }
}
