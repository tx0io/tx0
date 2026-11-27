use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{IMPORT_DECL, IMPORT_KW};
use tx0_rule::{Context, Rule};

use super::info;

/// `import "fmt"` followed by `import "os"`: several import declarations in one file
/// scatter what the file depends on, and `gofmt` and `goimports` sort and group only
/// within one declaration. A single parenthesized declaration keeps the imports in one
/// place.
///
/// Reported is every import declaration after the first. A separate declaration for
/// `import "C"`, which cgo requires on its own with its preamble, is left alone.
pub(crate) struct ScatteredImports(RuleInfo);

impl ScatteredImports {
    pub(crate) fn new() -> Self {
        Self(info(
            "scattered-imports",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a file has more than one import declaration",
        ))
    }
}

impl Default for ScatteredImports {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ScatteredImports {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let declarations: Vec<_> =
            cx.nodes_of(IMPORT_DECL).filter(|d| !d.descendants().any(|s| s.text() == b"\"C\"")).collect();
        for declaration in declarations.iter().skip(1) {
            let Some(keyword) = declaration.child_token(IMPORT_KW) else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                String::new(),
                "the imports are split over several declarations",
            )
            .note("group them in one `import ( ... )` declaration")
            .emit();
        }
    }
}
