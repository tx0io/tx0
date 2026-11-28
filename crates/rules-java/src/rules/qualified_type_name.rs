use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{ANNOTATION, CLASS_TYPE, NAME_TOKENS, TYPE_ARGS};

use crate::scope::Scopes;

/// `java.util.List` in a file that imports `java.util.List`, or `java.lang.String`
/// anywhere, says the same as the simple name with more to read.
///
/// Reported is a type written with its package when a single-type import names the same
/// class, or when the class is in `java.lang` and the file neither declares nor imports
/// another type of that simple name. The fix writes the simple name: safely after an
/// import, which settles what the name means, and as a suggestion for `java.lang`, since a
/// class of the same name in the file's own package would win.
pub(crate) struct QualifiedTypeName(RuleInfo);

impl QualifiedTypeName {
    pub(crate) fn new() -> Self {
        Self(info(
            "qualified-type-name",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a type is written with its package where its simple name already refers to it",
        ))
    }
}

impl Default for QualifiedTypeName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for QualifiedTypeName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for ty in cx.nodes_of(CLASS_TYPE) {
            if !ty.child_tokens().any(|t| t.kind() == tx0_java::kind::DOT) {
                continue;
            }
            if ty.children().any(|c| c.kind() == ANNOTATION) {
                continue;
            }
            if ty.children().any(|c| c.kind() == TYPE_ARGS)
                && ty
                    .children()
                    .filter(|c| c.kind() == TYPE_ARGS)
                    .any(|a| ty.last_token().is_some_and(|l| a.text_range().end < l.text_range().start))
            {
                continue;
            }
            let names: Vec<_> = ty.child_tokens().filter(|t| NAME_TOKENS.contains(t.kind())).collect();
            let [package @ .., last] = names.as_slice() else { continue };
            if package.is_empty()
                || !package.iter().all(|t| t.text().first().is_some_and(u8::is_ascii_lowercase))
            {
                continue;
            }
            if !last.text().first().is_some_and(u8::is_ascii_uppercase) {
                continue;
            }
            let qualified: Vec<&[u8]> = names.iter().map(|t| t.text()).collect();
            let qualified = String::from_utf8_lossy(&qualified.join(&b'.')).into_owned();
            let simple = last.text();
            let mut single = scopes.imports().iter().filter(|i| !i.is_static && !i.on_demand);
            let imported = single.clone().any(|i| i.path == qualified);
            let clash = single.any(|i| {
                i.path != qualified && i.path.rsplit('.').next().is_some_and(|s| s.as_bytes() == simple)
            });
            let lang = qualified.strip_prefix("java.lang.").is_some_and(|rest| !rest.contains('.'))
                && !clash
                && !scopes.declares_type(simple);
            if !imported && !lang {
                continue;
            }
            let start = package[0].text_range().start;
            let end = last.text_range().end;
            found.push((ty, Span::new(start, end), String::from_utf8_lossy(simple).into_owned(), imported));
        }
        for (ty, span, simple, imported) in found {
            let applicability = if imported { Applicability::Safe } else { Applicability::Unsafe };
            let edit = Edit { span, replacement: simple.clone() };
            cx.report(ty, format!("`{simple}` can be written without its package"))
                .fix(applicability, "write the simple name", vec![edit])
                .emit();
        }
    }
}
