use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_python::kind::{
    ANN_ASSIGN_STMT, ASSIGN_STMT, AUG_ASSIGN_STMT, BLOCK, CLASS_DEF, DOTTED_NAME, EQ, EXCEPT_CLAUSE,
    FOR_STMT, FUNCTION_DEF, GLOBAL_STMT, IDENT, IMPORT_ALIAS, LIST_EXPR, NAME, NAMED_EXPR, NEWLINE,
    NONLOCAL_STMT, PARAMETERS, PAREN_EXPR, STARRED_EXPR, TUPLE_EXPR, WITH_ITEM,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use crate::metrics::{name_span, own_nodes};

use super::info_with;

/// Each local variable is a piece of state a reader has to keep in mind. Counted are the
/// names a function binds in its own scope by assignment, `for`, `with`, `except`, `import`,
/// `def` or `class`; parameters and names declared `global` or `nonlocal` are not counted,
/// and neither are the names that comprehensions and functions inside bind.
pub(crate) struct TooManyLocals(RuleInfo);

impl TooManyLocals {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "too-many-locals",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a function binds more local variables than the configured limit",
            &[("max", ParamValue::Integer(15), "the most local variables a function may bind")],
        ))
    }
}

impl Default for TooManyLocals {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TooManyLocals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        for function in cx.nodes_of(FUNCTION_DEF) {
            // A function needs more than `max` statements to bind more than `max` names.
            let Some(body) = function.child(BLOCK) else { continue };
            if body.tokens().filter(|t| t.kind() == NEWLINE).nth(max).is_none() {
                continue;
            }
            let names = local_names(function);
            if names.len() <= max {
                continue;
            }
            let span = name_span(function);
            let name = function
                .child_token(IDENT)
                .map_or(String::new(), |t| String::from_utf8_lossy(t.text()).into_owned());
            let value = names.len();
            cx.report_span(
                span,
                crate::symbol(function),
                format!("`{name}` binds {value} local variables, more than {max}"),
            )
            .emit();
        }
    }
}

/// The distinct names a function binds in its own scope, without its parameters and the
/// names it declares `global` or `nonlocal`.
fn local_names(function: SyntaxNode<'_>) -> Vec<&[u8]> {
    let mut names: Vec<&[u8]> = Vec::new();
    let mut excluded: Vec<&[u8]> = Vec::new();
    if let Some(params) = function.child(PARAMETERS) {
        excluded.extend(
            params.children().filter_map(|p| p.child_token(IDENT)).map(tx0_syntax::SyntaxToken::text),
        );
    }
    let mut targets: Vec<SyntaxNode<'_>> = Vec::new();
    for node in own_nodes(function) {
        let kind = node.kind();
        if kind == ASSIGN_STMT {
            let parts: Vec<_> = node.children().collect();
            targets.extend(&parts[..parts.len().saturating_sub(1)]);
        } else if kind == AUG_ASSIGN_STMT
            || kind == FOR_STMT
            || kind == NAMED_EXPR
            || (kind == ANN_ASSIGN_STMT && node.child_token(EQ).is_some())
        {
            targets.extend(node.first_child());
        } else if kind == WITH_ITEM {
            targets.extend(node.children().nth(1));
        } else if kind == EXCEPT_CLAUSE || kind == FUNCTION_DEF || kind == CLASS_DEF {
            names.extend(node.child_token(IDENT).map(tx0_syntax::SyntaxToken::text));
        } else if kind == IMPORT_ALIAS {
            let own = node.child_tokens().filter(|t| t.kind() == IDENT).last();
            let first = node.child(DOTTED_NAME).and_then(tx0_syntax::SyntaxNode::first_token);
            names.extend(own.or(first).map(tx0_syntax::SyntaxToken::text));
        } else if kind == GLOBAL_STMT || kind == NONLOCAL_STMT {
            excluded
                .extend(node.child_tokens().filter(|t| t.kind() == IDENT).map(tx0_syntax::SyntaxToken::text));
        }
    }
    while let Some(target) = targets.pop() {
        match target.kind() {
            k if k == NAME => names.push(target.text()),
            k if [TUPLE_EXPR, LIST_EXPR, PAREN_EXPR, STARRED_EXPR].contains(&k) => {
                targets.extend(target.children());
            }
            _ => {}
        }
    }
    names.sort_unstable();
    names.dedup();
    names.retain(|n| !excluded.contains(n));
    names
}
