use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CLASS_DECL, ENUM_DECL, INTERFACE_DECL, NAME, RECORD_DECL, STRUCT_DECL};
use tx0_rule::{Context, Rule};

use crate::syntax::{enclosing_type, has_word_modifier, name_text};

use super::info;

/// One type per file, named after the type, lets readers and tools find a type by its name.
/// The rule reports every top-level class, struct, interface, record or enum after the first.
/// Partial types and delegates are left alone, as are files that hold only small records.
pub(crate) struct SeveralTypesInFile(RuleInfo);

impl SeveralTypesInFile {
    pub(crate) fn new() -> Self {
        Self(info(
            "several-types-in-file",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a file declares more than one top-level type",
        ))
    }
}

impl Default for SeveralTypesInFile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SeveralTypesInFile {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut types: Vec<_> = [CLASS_DECL, STRUCT_DECL, INTERFACE_DECL, RECORD_DECL, ENUM_DECL]
            .into_iter()
            .flat_map(|k| cx.nodes_of(k))
            .filter(|t| enclosing_type(*t).is_none() && !has_word_modifier(*t, "partial"))
            .collect();
        types.sort_by_key(|t| t.text_range().start);
        if types.iter().all(|t| t.kind() == RECORD_DECL) {
            return;
        }
        for ty in types.iter().skip(1) {
            let name = name_text(*ty);
            cx.report(
                ty.child(NAME).unwrap_or(*ty),
                format!("`{name}` is another top-level type in this file"),
            )
            .emit();
        }
    }
}
