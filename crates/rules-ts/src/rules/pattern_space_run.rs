use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::recovered;

/// `/total:   (\d+)/`: several spaces in a row are hard to count when reading the pattern.
/// A quantifier says how many are meant, as `/total: {3}(\d+)/`.
///
/// Runs of two or more spaces outside character classes in regular expression literals
/// are reported. The fix replaces the run with one space and a count, which matches the
/// same text, and is safe; a run followed by a quantifier is left alone, since the
/// quantifier applies to its last space only.
pub(crate) struct PatternSpaceRun(RuleInfo);

impl PatternSpaceRun {
    pub(crate) fn new() -> Self {
        Self(info(
            "pattern-space-run",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `/.../` literal contains a run of spaces",
        ))
    }
}

impl Default for PatternSpaceRun {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PatternSpaceRun {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in crate::regex::patterns(cx).iter().filter(|p| p.literal) {
            let node = cx.tree().node(found.node);
            let Some(run) = space_run(&found.text) else { continue };
            if recovered(node) {
                continue;
            }
            // The pattern starts one byte after the literal's opening slash.
            let base = node.text_range().start as usize + 1;
            let span = Span::new(
                u32::try_from(base + run.0).unwrap_or(u32::MAX),
                u32::try_from(base + run.1).unwrap_or(u32::MAX),
            );
            let count = run.1 - run.0;
            cx.report(node, format!("this pattern has {count} spaces in a row"))
                .fix(
                    Applicability::Safe,
                    format!("write ` {{{count}}}`"),
                    vec![Edit { span, replacement: format!(" {{{count}}}") }],
                )
                .emit();
        }
    }
}

/// The byte range of the first run of two or more spaces outside classes that is not
/// followed by a quantifier.
fn space_run(pattern: &str) -> Option<(usize, usize)> {
    let bytes = pattern.as_bytes();
    let mut i = 0;
    let mut in_class = false;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'[' => {
                in_class = true;
                i += 1;
            }
            b']' => {
                in_class = false;
                i += 1;
            }
            b' ' if !in_class => {
                let start = i;
                while i < bytes.len() && bytes[i] == b' ' {
                    i += 1;
                }
                let quantified = bytes.get(i).is_some_and(|b| b"*+?{".contains(b));
                if i - start >= 2 && !quantified {
                    return Some((start, i));
                }
            }
            _ => i += 1,
        }
    }
    None
}
