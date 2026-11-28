use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ACCESSOR, ARG, ARG_LIST, BRACKETED_PARAM_LIST, COLON, CONSTRUCTOR_DECL, CONVERSION_DECL, INDEXER_DECL,
    LAMBDA_EXPR, METHOD_DECL, NAME, OBJECT_CREATION, OPERATOR_DECL, PARAM, PARAM_LIST, PROPERTY_DECL,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{TYPE_DECLS, string_value, text};
use crate::types::{type_child, type_text};

/// `ArgumentNullException`, `ArgumentOutOfRangeException` and `ArgumentException` carry the
/// name of the parameter at fault, which tools and callers read. A name that is not a
/// parameter of the method, often left over from a rename, points them at nothing. `nameof`
/// keeps the name in step. For `ArgumentException`, whose message comes first, the name is
/// its second argument.
pub(crate) struct ArgumentExceptionName(RuleInfo);

impl ArgumentExceptionName {
    pub(crate) fn new() -> Self {
        Self(info(
            "argument-exception-name",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an argument exception names a parameter that the method does not have",
        ))
    }
}

impl Default for ArgumentExceptionName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArgumentExceptionName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for creation in cx.nodes_of(OBJECT_CREATION) {
            let Some(name) = type_child(creation).map(type_text) else { continue };
            let simple = name.strip_prefix("System.").unwrap_or(&name);
            let position = match simple {
                "ArgumentNullException" | "ArgumentOutOfRangeException" => 0,
                "ArgumentException" => 1,
                _ => continue,
            };
            let Some(args) = creation.child(ARG_LIST) else { continue };
            let values: Vec<_> = args
                .children()
                .filter(|a| a.kind() == ARG && !a.child_tokens().any(|t| t.kind() == COLON))
                .filter_map(tx0_syntax::SyntaxNode::first_child)
                .collect();
            let Some(arg) = values.get(position) else { continue };
            let Some(value) = string_value(*arg) else { continue };
            let Some(params) = parameter_names(creation) else { continue };
            if value.is_empty() || value.contains(' ') || params.contains(&value) {
                continue;
            }
            cx.report(*arg, format!("`{value}` is not a parameter of this method"))
                .note("use `nameof` with the parameter at fault")
                .emit();
        }
    }
}

/// The names of the parameters visible where an exception is created: those of the
/// enclosing member, its local functions and lambdas, and `value` in setters and primary
/// constructors. `None` where the names cannot be known, as at the top level.
fn parameter_names(node: SyntaxNode<'_>) -> Option<Vec<String>> {
    let mut names = Vec::new();
    let mut found_member = false;
    for ancestor in node.ancestors() {
        let kind = ancestor.kind();
        if kind == ACCESSOR {
            names.push("value".to_owned());
        }
        if kind == PROPERTY_DECL || kind == INDEXER_DECL {
            names.push("value".to_owned());
        }
        for list in [PARAM_LIST, BRACKETED_PARAM_LIST] {
            if let Some(params) = ancestor.child(list) {
                names.extend(params.children().filter_map(|p| p.child(NAME)).map(text));
            }
        }
        if let Some(param) = ancestor.child(PARAM).filter(|_| kind == LAMBDA_EXPR) {
            names.extend(param.child(NAME).map(text));
        }
        if [METHOD_DECL, CONSTRUCTOR_DECL, OPERATOR_DECL, CONVERSION_DECL, PROPERTY_DECL, INDEXER_DECL]
            .contains(&kind)
        {
            found_member = true;
        }
        if TYPE_DECLS.contains(&kind) {
            break;
        }
    }
    found_member.then_some(names)
}
