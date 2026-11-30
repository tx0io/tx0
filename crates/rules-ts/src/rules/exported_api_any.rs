use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    AS_EXPR, BLOCK, CLASS_BODY, CLASS_DECL, CONDITIONAL_TYPE, EXPORT_ASSIGNMENT, EXPORT_KW, FUNCTION_DECL,
    INDEX_SIGNATURE, INTERFACE_DECL, METHOD, MODULE_BLOCK, PARAM, PRIVATE_KW, PRIVATE_NAME, PROPERTY_DECL,
    PROTECTED_KW, REST_TYPE, SATISFIES_EXPR, SOURCE_FILE, TYPE_ALIAS_DECL, TYPE_ARGS, TYPE_ASSERTION,
    TYPE_PARAM, TYPE_REF, VAR_DECL,
};

use super::info;
use crate::syntax::{recovered, simple_type_name};

/// `export function parse(input: any): any`: `any` in what a module exports spreads to
/// every caller. Their arguments are not checked against what the function needs, and
/// what it returns switches off checking wherever it goes, in code the author of the
/// module never sees. `unknown`, a type parameter or the real type keep the checks.
///
/// Reported are `any` types in the parameters, return types and property types of
/// exported functions, variables, classes (outside private and protected members),
/// interfaces and type aliases, but not inside their bodies, type parameter constraints,
/// conditional types, type arguments, type assertions, index signatures or rest elements,
/// where `any` often stands for "whatever fits", and not on parameters that are private or
/// protected properties. Test files are left alone. Libraries that wrap untyped code use
/// `any` in their signatures often and on purpose, which is why the rule is in the tier
/// `all`.
/// Declaration files and `declare module` blocks describe libraries written without types
/// and are left alone.
pub(crate) struct ExportedApiAny(RuleInfo);

impl ExportedApiAny {
    pub(crate) fn new() -> Self {
        Self(info(
            "exported-api-any",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "an exported function, class or type uses `any`, which spreads unchecked values to its callers",
        ))
    }
}

impl Default for ExportedApiAny {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExportedApiAny {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[TYPE_REF]).tokens(&["any"]).text(&["export"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file()
            || cx.path().ends_with(".d.ts")
            || cx.path().ends_with(".d.mts")
            || cx.path().ends_with(".d.cts")
        {
            return;
        }
        let mut found = Vec::new();
        for ty in cx.nodes_of(TYPE_REF) {
            if simple_type_name(ty) != Some("any") || recovered(ty) {
                continue;
            }
            if let Some(name) = exported_owner(ty) {
                found.push((ty, name));
            }
        }
        for (ty, name) in found {
            cx.report(
                ty,
                format!("`{name}` is exported with `any` in its signature, so callers lose type checking"),
            )
            .note("use `unknown`, a type parameter or the real type")
            .emit();
        }
    }
}

/// The name of the exported declaration whose signature holds a type, if it does.
fn exported_owner(ty: SyntaxNode<'_>) -> Option<String> {
    let mut node = ty;
    loop {
        let parent = node.parent()?;
        let kind = parent.kind();
        if [
            BLOCK,
            TYPE_PARAM,
            CONDITIONAL_TYPE,
            TYPE_ARGS,
            AS_EXPR,
            SATISFIES_EXPR,
            TYPE_ASSERTION,
            MODULE_BLOCK,
            INDEX_SIGNATURE,
            REST_TYPE,
        ]
        .contains(&kind)
        {
            return None;
        }
        if kind == PARAM && parent.child_tokens().any(|t| [PRIVATE_KW, PROTECTED_KW].contains(&t.kind())) {
            return None;
        }
        if (kind == METHOD || kind == PROPERTY_DECL)
            && parent.parent().is_some_and(|p| p.kind() == CLASS_BODY)
        {
            let hidden =
                parent.child_tokens().any(|t| [PRIVATE_KW, PROTECTED_KW, PRIVATE_NAME].contains(&t.kind()));
            if hidden {
                return None;
            }
        }
        if parent.kind() == SOURCE_FILE {
            return exported(node).then(|| declared_name(node));
        }
        node = parent;
    }
}

/// Whether a top-level declaration is exported.
fn exported(declaration: SyntaxNode<'_>) -> bool {
    let kinds = [FUNCTION_DECL, CLASS_DECL, VAR_DECL, INTERFACE_DECL, TYPE_ALIAS_DECL];
    (kinds.contains(&declaration.kind()) && declaration.first_token().is_some_and(|t| t.kind() == EXPORT_KW))
        || declaration.kind() == EXPORT_ASSIGNMENT
}

/// The name a declaration declares, or `default` for an export assignment.
fn declared_name(declaration: SyntaxNode<'_>) -> String {
    if declaration.kind() == EXPORT_ASSIGNMENT {
        return "default".to_owned();
    }
    let name = if declaration.kind() == VAR_DECL {
        declaration.child(tx0_ts::kind::DECLARATOR).and_then(SyntaxNode::first_child)
    } else {
        declaration.child(tx0_ts::kind::NAME)
    };
    name.map_or_else(|| "default".to_owned(), |n| String::from_utf8_lossy(n.text()).into_owned())
}
