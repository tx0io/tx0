use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{DECLARATION, INIT_DECLARATOR, LINKAGE_SPEC, NAME, TYPEDEF_KW};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};

use super::info;

/// `using Callback = void (*)(int);` puts the new name first, and alias templates exist only
/// in the `using` form. The fix rewrites simple aliases, `typedef T name;`. Headers ending in
/// `.h` and code in `extern "C"` are left alone, since C may read them.
pub(crate) struct TypedefDeclaration(RuleInfo);

impl TypedefDeclaration {
    pub(crate) fn new() -> Self {
        Self(info(
            "typedef-declaration",
            Tier::All,
            Level::Note,
            &["style"],
            "a type alias is declared with `typedef`, where `using` reads left to right and also works for templates",
        ))
    }
}

impl Default for TypedefDeclaration {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypedefDeclaration {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::cxx::shared_with_c(cx) || !cx.text().contains("typedef") {
            return;
        }
        for declaration in cx.nodes_of(DECLARATION) {
            let Some(specifiers) = declaration.child(tx0_cpp::kind::SPECIFIERS) else { continue };
            let Some(keyword) = specifiers.child_token(TYPEDEF_KW) else { continue };
            if declaration.ancestors().any(|a| a.kind() == LINKAGE_SPEC) {
                continue;
            }
            let declarators: Vec<_> =
                declaration.children().filter(|c| c.kind() == INIT_DECLARATOR).collect();
            let simple = match declarators.as_slice() {
                [only] => only.first_child().filter(|n| n.kind() == NAME && only.children().count() == 1),
                _ => None,
            };
            let first_token = specifiers.first_token().map(tx0_syntax::SyntaxToken::kind);
            let fix = simple
                .filter(|_| first_token == Some(TYPEDEF_KW) && specifiers.children().count() <= 1)
                .and_then(|name| {
                    let ty_start =
                        keyword.next_token().map_or(keyword.text_range().end, |t| t.text_range().start);
                    // In broken code the specifiers can end at `typedef` itself: no type, no fix.
                    let ty = cx.text().get(ty_start as usize..specifiers.text_range().end as usize)?.trim();
                    if ty.is_empty() {
                        return None;
                    }
                    let name_text = String::from_utf8_lossy(name.text()).into_owned();
                    let range = declaration.text_range();
                    Some(Edit {
                        span: Span::new(range.start, range.end),
                        replacement: format!("using {name_text} = {ty};"),
                    })
                });
            let report = cx
                .report(keyword.parent(), "this alias is declared with `typedef`")
                .note("write `using Name = Type;`");
            match fix {
                Some(edit) => {
                    report.fix(Applicability::Safe, "rewrite as a `using` alias", vec![edit]).emit();
                }
                None => report.emit(),
            }
        }
    }
}
