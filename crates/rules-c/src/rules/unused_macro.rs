use tx0_c::kind::{DEFINE_DIRECTIVE, NAME};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `#define BUFFER_SIZE 512` in a source file, with `BUFFER_SIZE` mentioned nowhere else
/// in it: a macro of a source file is visible to that file only, so one that is never used
/// is dead and leaves a reader wondering what it was for.
///
/// Only source files count, not headers, and only macros defined after the last
/// `#include`, since one defined before it may configure what the header declares. The
/// name must occur nowhere else in the code of the file: not in code, other macros,
/// conditional directives or branches that are not read.
pub(crate) struct UnusedMacro(RuleInfo);

impl UnusedMacro {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-macro",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a macro defined in a source file is never used in it",
        ))
    }
}

impl Default for UnusedMacro {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedMacro {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::has_extension(cx.path(), "c") {
            return;
        }
        // A macro defined before an `#include` may configure the header, as `_GNU_SOURCE`
        // and `PY_SSIZE_T_CLEAN` do.
        let last_include =
            cx.nodes_of(tx0_c::kind::INCLUDE_DIRECTIVE).last().map_or(0, |d| d.text_range().start);
        let defines: Vec<_> = cx
            .nodes_of(DEFINE_DIRECTIVE)
            .filter(|d| d.text_range().start > last_include)
            .filter_map(|d| d.child(NAME))
            .collect();
        if defines.is_empty() {
            return;
        }
        let mut names: Vec<&[u8]> = defines.iter().map(|n| n.text()).collect();
        names.sort_unstable();
        names.dedup();
        let counts = super::unused_label::uses(cx.tree(), &names);
        for name in defines {
            let Ok(index) = names.binary_search(&name.text()) else { continue };
            if counts[index] > 1 {
                continue;
            }
            let text = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(name, format!("the macro `{text}` is never used")).emit();
        }
    }
}
