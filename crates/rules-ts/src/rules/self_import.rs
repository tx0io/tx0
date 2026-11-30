use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{EXPORT_DECL, IMPORT_DECL, STRING};

use super::{info, shape};
use crate::syntax::string_value;

/// A module that imports itself gets its own exports, possibly before they are
/// initialized, and gains nothing it could not refer to directly. It is usually left
/// behind when code is moved between files.
///
/// An import or re-export is reported when its source is `./` followed by the file's own
/// name, with or without its extension, or with the extension a TypeScript file is
/// imported by (`.js` for `.ts`, `.mjs` for `.mts`, `.cjs` for `.cts`).
pub(crate) struct SelfImport(RuleInfo);

impl SelfImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-import",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an import names the file it is written in",
        ))
    }
}

impl Default for SelfImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let file = cx.path().rsplit('/').next().unwrap_or("");
        let Some((stem, extension)) = file.rsplit_once('.') else { return };
        let stem = stem.strip_suffix(".d").unwrap_or(stem);
        if stem.is_empty() || stem == "index" {
            return;
        }
        // TypeScript resolves `./a.js` to `a.ts`, and `.mjs` and `.cjs` to `.mts` and `.cts`;
        // in JavaScript `./a.js` from `a.mjs` is another file.
        let compiled = match extension {
            "ts" | "tsx" => Some("js"),
            "mts" => Some("mjs"),
            "cts" => Some("cjs"),
            _ => None,
        };
        let mut names = vec![stem.to_owned(), file.to_owned()];
        names.extend(compiled.map(|e| format!("{stem}.{e}")));
        let decls: Vec<_> = cx.nodes_of(IMPORT_DECL).chain(cx.nodes_of(EXPORT_DECL)).collect();
        for decl in decls {
            // Types only, as Flow's `import typeof * as Exports from './self'`, which checks
            // the file's own exports: nothing is loaded.
            if crate::syntax::type_only_import(decl) {
                continue;
            }
            let Some(source) = decl.child_token(STRING) else { continue };
            let Some(module) = string_value(source.text()) else { continue };
            let Some(name) = module.strip_prefix("./") else { continue };
            if names.iter().any(|n| n == name) {
                cx.report_span(shape::span_of(source), crate::symbol(decl), "this module imports itself")
                    .emit();
            }
        }
    }
}
