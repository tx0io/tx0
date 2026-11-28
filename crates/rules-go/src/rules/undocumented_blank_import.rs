use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{IDENT, IMPORT_SPEC, PACKAGE_CLAUSE};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{after_comment, comments};

/// `import _ "github.com/lib/pq"`: a blank import runs a package only for the effects of
/// its initialization, such as registering a driver or a codec. Nothing in the code shows
/// which effect is wanted, so the import looks unused and is easily removed. A comment
/// next to it says why it is there.
///
/// Reported are blank imports without a comment on the line before or at the end of the
/// line, in packages other than `main` and in files other than tests, where such imports
/// are expected. `import _ "embed"` is left alone.
pub(crate) struct UndocumentedBlankImport(RuleInfo);

impl UndocumentedBlankImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "undocumented-blank-import",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a package is imported only for its side effects without a comment that says why",
        ))
    }
}

impl Default for UndocumentedBlankImport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UndocumentedBlankImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IMPORT_SPEC])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().ends_with("_test.go") {
            return;
        }
        let root = cx.tree().root();
        let main = root
            .child(PACKAGE_CLAUSE)
            .and_then(|p| p.child_token(IDENT))
            .is_some_and(|n| n.text() == b"main");
        if main {
            return;
        }
        let text = cx.text().as_bytes();
        let comments = comments(cx);
        for spec in cx.nodes_of(IMPORT_SPEC) {
            let Some(blank) = spec.child_token(IDENT).filter(|t| t.text() == b"_") else { continue };
            // A lone `import _ "x"` has its comment before the `import` keyword.
            let lone = spec
                .parent()
                .filter(|d| d.children().count() == 1)
                .and_then(tx0_syntax::SyntaxNode::first_token);
            if spec.text().ends_with(b"\"embed\"") || after_comment(blank) || lone.is_some_and(after_comment)
            {
                continue;
            }
            // A comment at the end of the line belongs to the next token, so look for one
            // that starts on this line after the import.
            let end = spec.text_range().end as usize;
            let line_end = text[end..].iter().position(|&b| b == b'\n').map_or(text.len(), |p| end + p);
            let trailing = comments.0.iter().any(|&(start, ..)| (end..line_end).contains(&(start as usize)));
            if trailing {
                continue;
            }
            let path = String::from_utf8_lossy(spec.text()).replace("_ ", "");
            cx.report(
                spec,
                format!("{path} is imported for its side effects without a comment that says why"),
            )
            .emit();
        }
    }
}
