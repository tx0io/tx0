use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{imports, remove_line};
use crate::scope::Scopes;

/// Some imports change nothing: a class of `java.lang`, which every file sees, a class of
/// the file's own package, and an import that repeats an earlier one. They only lengthen the
/// list a reader goes through. The fix removes the import.
///
/// Classes in subpackages of `java.lang`, such as `java.lang.reflect`, need their imports and
/// are not reported.
pub(crate) struct NeedlessImport(RuleInfo);

impl NeedlessImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "needless-import",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "an import repeats another or names a class the file sees anyway",
        ))
    }
}

impl Default for NeedlessImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NeedlessImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let decls = imports(cx);
        if decls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        let package = scopes.package().map(str::to_owned);
        let mut seen: std::collections::HashSet<(&str, bool, bool)> = std::collections::HashSet::new();
        let mut found = Vec::new();
        for decl in &decls {
            let key = (decl.path.as_str(), decl.is_static, decl.on_demand);
            let parent = decl.path.rsplit_once('.').map(|(p, _)| p);
            let why = if !seen.insert(key) {
                Some("it repeats an earlier import".to_owned())
            } else if !decl.is_static
                && ((!decl.on_demand && parent == Some("java.lang"))
                    || (decl.on_demand && decl.path == "java.lang"))
            {
                Some("classes of `java.lang` are visible in every file".to_owned())
            } else if !decl.is_static && !decl.on_demand && parent.is_some() && parent == package.as_deref() {
                Some("the class is in the file's own package".to_owned())
            } else {
                None
            };
            if let Some(why) = why {
                found.push((decl.node, decl.path.clone(), why));
            }
        }
        for (node, path, why) in found {
            let edit = remove_line(cx.text(), node);
            cx.report(node, format!("the import of `{path}` is not needed: {why}"))
                .fix(Applicability::Safe, "remove the import", vec![edit])
                .emit();
        }
    }
}
