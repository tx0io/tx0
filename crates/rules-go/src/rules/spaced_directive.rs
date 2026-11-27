use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{comments, covering_offset};

/// `// go:generate stringer -type=Kind`: the go tool and the compiler recognize a
/// directive only when `go:` follows the slashes directly. With a space it is an ordinary
/// comment, so the generator never runs, the file is not embedded, or the function is
/// inlined after all.
///
/// Reported are line comments on lines of their own that start with `// go:` or
/// `//\tgo:` followed by one of the directives `build`, `generate`, `embed`, `noinline`,
/// `nosplit`, `noescape`, `linkname`, `norace` or `nocheckptr`. The fix removes the
/// space.
pub(crate) struct SpacedDirective(RuleInfo);

impl SpacedDirective {
    pub(crate) fn new() -> Self {
        Self(info(
            "spaced-directive",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `go:` directive has a space after the slashes, which turns it into a plain comment",
        ))
    }
}

impl Default for SpacedDirective {
    fn default() -> Self {
        Self::new()
    }
}

const DIRECTIVES: [&[u8]; 9] = [
    b"build ",
    b"generate ",
    b"embed ",
    b"noinline",
    b"nosplit",
    b"noescape",
    b"linkname ",
    b"norace",
    b"nocheckptr",
];

impl Rule for SpacedDirective {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let root = cx.tree().root();
        let text = cx.text().as_bytes();
        let comments = comments(cx);
        for &(start, end, _) in &comments.0 {
            let comment = &text[start as usize..end as usize];
            let Some(rest) = comment.strip_prefix(b"//") else { continue };
            let blanks = rest.iter().take_while(|b| **b == b' ' || **b == b'\t').count();
            let Some(directive) = rest[blanks..].strip_prefix(b"go:") else { continue };
            let known = DIRECTIVES.iter().any(|d| {
                directive.starts_with(d)
                    && (d.ends_with(b" ") || directive.get(d.len()).is_none_or(u8::is_ascii_whitespace))
            });
            let line_start = text[..start as usize].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
            let alone = text[line_start..start as usize].iter().all(u8::is_ascii_whitespace);
            if blanks == 0 || !known || !alone {
                continue;
            }
            let name: String =
                String::from_utf8_lossy(directive).split_whitespace().next().unwrap_or_default().to_owned();
            let symbol = crate::symbol(covering_offset(root, start));
            let space = Span::new(start + 2, start + 2 + u32::try_from(blanks).unwrap_or(0));
            cx.report_span(
                Span::new(start, end),
                symbol,
                format!("`go:{name}` is not a directive here, because of the space after `//`"),
            )
            .fix(
                Applicability::Unsafe,
                "remove the space",
                vec![Edit { span: space, replacement: String::new() }],
            )
            .emit();
        }
    }
}
