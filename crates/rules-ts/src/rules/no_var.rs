use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARROW_FUNCTION, BLOCK, CONSTRUCTOR, DECLARATOR, DECLARE_KW, EXPORT_ASSIGNMENT, EXPORT_DECL, EXPORT_KW,
    FUNCTION_DECL, FUNCTION_EXPR, GET_ACCESSOR, IMPORT_DECL, METHOD, MODULE_DECL, NAME, SET_ACCESSOR,
    SOURCE_FILE, VAR_DECL, VAR_KW,
};

use super::info;
use crate::scope::{Access, Reference, Scopes, Target};

/// `var` declares a variable for the whole function, visible before its declaration and
/// shared by every iteration of a loop; `let` and `const` declare it for the block, which
/// is what is almost always meant.
///
/// The fix to `let` is safe when it cannot change what the code does: the declaration is
/// directly in the body of a function or at the top level of a module, so its scope stays
/// the same, every variable it declares is declared only there, and every use comes after
/// it in the text, outside function declarations, which could be called before it.
/// Otherwise it is offered as unsafe. Declarations in ambient contexts,
/// `declare var` and those in `declare global` or `declare module`, describe globals and
/// must stay `var`.
///
/// Not reported in a JavaScript file whose `package.json` names an older Node in
/// `engines.node`: let and const came with Node 6.
pub(crate) struct NoVar(RuleInfo);

impl NoVar {
    pub(crate) fn new() -> Self {
        Self(info("no-var", Tier::All, Level::Warning, &["style"], "a variable is declared with `var`"))
    }
}

impl Default for NoVar {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NoVar {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PACKAGE)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[VAR_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::syntax_before(cx, (6, 0)) {
            return;
        }
        if is_declaration_file(cx.path()) {
            return;
        }
        let tree = cx.tree();
        let root = tree.root();
        let module = root.children().any(|n| {
            [IMPORT_DECL, EXPORT_DECL, EXPORT_ASSIGNMENT].contains(&n.kind())
                || n.child_token(EXPORT_KW).is_some()
        });
        let mut scopes = None;
        for decl in cx.nodes_of(VAR_DECL) {
            let Some(keyword) = decl.child_token(VAR_KW) else { continue };
            if ambient(decl) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let safe = same_scope(decl, module) && only_used_after(scopes, decl);
            let applicability = if safe { Applicability::Safe } else { Applicability::Unsafe };
            let range = keyword.text_range();
            let span = Span::new(range.start, range.end);
            let edit = Edit { span, replacement: "let".to_owned() };
            let snippet_end = decl.child(DECLARATOR).map_or(range.end, |d| d.text_range().end);
            cx.report_span(
                Span::new(range.start, snippet_end),
                crate::symbol(decl),
                "use `let` or `const` instead of `var`",
            )
            .note("`var` is scoped to the whole function and can be used before it is declared")
            .fix(applicability, "declare with `let`", vec![edit])
            .emit();
        }
    }
}

fn is_declaration_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    [".d.ts", ".d.mts", ".d.cts"].iter().any(|suffix| name.ends_with(suffix))
}

/// Whether a declaration describes something that exists elsewhere.
fn ambient(decl: SyntaxNode<'_>) -> bool {
    std::iter::once(decl)
        .chain(decl.ancestors())
        .any(|n| (n.kind() == VAR_DECL || n.kind() == MODULE_DECL) && n.child_token(DECLARE_KW).is_some())
}

/// Whether the block scope of `let` in place of this `var` is the function scope of the
/// `var`: the declaration is in the body of a function, or at the top of a module, where
/// a `var` is not a property of the global object.
fn same_scope(decl: SyntaxNode<'_>, module: bool) -> bool {
    let Some(parent) = decl.parent() else { return false };
    if parent.kind() == SOURCE_FILE {
        return module;
    }
    parent.kind() == BLOCK
        && parent.parent().is_some_and(|f| {
            [FUNCTION_DECL, FUNCTION_EXPR, ARROW_FUNCTION, METHOD, CONSTRUCTOR, GET_ACCESSOR, SET_ACCESSOR]
                .contains(&f.kind())
        })
}

/// Whether every variable the declaration declares is declared only by it and used only
/// after it has run: after it in the text, and not in a function declaration, which can be
/// called before.
fn only_used_after(scopes: &Scopes<'_>, decl: SyntaxNode<'_>) -> bool {
    let end = decl.text_range().end;
    let scope = decl.parent();
    let used_after = |r: Reference<'_>| {
        let hoisted =
            r.token.parent().ancestors().take_while(|a| Some(*a) != scope).any(|a| a.kind() == FUNCTION_DECL);
        r.access == Access::Declaration || (r.token.text_range().start >= end && !hoisted)
    };
    decl.descendants().filter(|n| n.kind() == NAME).all(|name| {
        let Some(token) = name.first_token() else { return false };
        let Target::Variable(var) = scopes.resolve_token(token) else { return true };
        let declared_here = scopes.bindings(var).any(|b| b.node.parent() == Some(decl));
        // Names declared inside an initializer, such as parameters, are not this one's.
        !declared_here || (scopes.bindings(var).count() == 1 && scopes.references(var).all(used_after))
    })
}
