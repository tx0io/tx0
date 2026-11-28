use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CLASS_DECL, ENUM_DECL, INTERFACE_DECL, NAME, RECORD_DECL, STRUCT_DECL};
use tx0_rule::{Context, Rule};

use crate::syntax::{enclosing_type, name_text};

use super::info;

/// When `OrderService.cs` declares `CustomerService`, searching the tree by file name finds
/// the wrong thing. Generic types, written as ``Cache`1.cs`` or `Cache{T}.cs`, and partial
/// types split over files such as `Parser.Expressions.cs`, match by the part before the
/// first `.`, `-`, `_`, backtick or `{`.
pub(crate) struct TypeNameDiffersFromFile(RuleInfo);

impl TypeNameDiffersFromFile {
    pub(crate) fn new() -> Self {
        Self(info(
            "type-name-differs-from-file",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "the only top-level type of a file has a name different from the file",
        ))
    }
}

impl Default for TypeNameDiffersFromFile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeNameDiffersFromFile {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let types: Vec<_> = [CLASS_DECL, STRUCT_DECL, INTERFACE_DECL, RECORD_DECL, ENUM_DECL]
            .into_iter()
            .flat_map(|k| cx.nodes_of(k))
            .filter(|t| enclosing_type(*t).is_none())
            .collect();
        let [ty] = types.as_slice() else { return };
        let file = cx.path().rsplit('/').next().unwrap_or("");
        let stem = file.split(['.', '`', '{', '-', '_']).next().unwrap_or("");
        let name = name_text(*ty);
        if stem.is_empty() || stem.eq_ignore_ascii_case(&name) {
            return;
        }
        cx.report(ty.child(NAME).unwrap_or(*ty), format!("`{name}` is declared in a file named `{file}`"))
            .emit();
    }
}
