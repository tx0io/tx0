use tx0_c::kind::{ELSE_DIRECTIVE, ENDIF_DIRECTIVE, IDENT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::directives::Directives;

/// `#ifdef USE_POLL ... #endif /* USE_EPOLL */`: the comment that labels the end of a
/// group names a different macro than the condition that opened it, usually after the
/// condition was renamed or groups were moved, and misleads whoever matches them up.
///
/// The comment must hold nothing but names written like macros, with `!`, `defined`,
/// `&&`, `||` and parentheses, none of which occurs in the opening condition.
pub(crate) struct EndifCommentMismatch(RuleInfo);

impl EndifCommentMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "endif-comment-mismatch",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "the comment after an `#endif` or `#else` names a macro that the group's condition does not test",
        ))
    }
}

impl Default for EndifCommentMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EndifCommentMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.nodes_of(ENDIF_DIRECTIVE).next().is_none() {
            return;
        }
        let directives = Directives::of(cx);
        let tree = cx.tree();
        let text = cx.text().as_bytes();
        let mut found = Vec::new();
        for (index, id) in directives.all.iter().enumerate() {
            let Some(end) = directives.end_of(index) else { continue };
            let open = tree.node(*id);
            let tested: Vec<&[u8]> = open
                .tokens()
                .skip(2)
                .filter(|t| t.kind() == IDENT)
                .map(tx0_syntax::SyntaxToken::text)
                .collect();
            if tested.is_empty() {
                continue;
            }
            // The `#else` of the group and its `#endif`.
            for later in index + 1..=end {
                let node = tree.node(directives.all[later]);
                let closes = node.kind() == ENDIF_DIRECTIVE && later == end;
                let alternative =
                    node.kind() == ELSE_DIRECTIVE && directives.depth(later) == directives.depth(index);
                if !(closes || alternative) {
                    continue;
                }
                let Some(words) = comment_names(text, node.text_range().end as usize) else { continue };
                let related = words.iter().any(|w| tested.iter().any(|t| contains(t, w) || contains(w, t)));
                if !related {
                    found.push((node, String::from_utf8_lossy(words[0]).into_owned()));
                }
            }
        }
        for (node, word) in found {
            cx.report(
                node,
                format!("this comment names `{word}`, which the opening condition does not test"),
            )
            .emit();
        }
    }
}

/// The names in a comment that starts on the rest of the line at `from`, if the comment
/// holds nothing but names written like macros and the operators of a condition.
fn comment_names(text: &[u8], from: usize) -> Option<Vec<&[u8]>> {
    let line_end = text[from..].iter().position(|b| *b == b'\n').map_or(text.len(), |p| from + p);
    let rest = text[from..line_end].trim_ascii();
    let body = if let Some(b) = rest.strip_prefix(b"/*") {
        let close = b.windows(2).position(|w| w == b"*/")?;
        &b[..close]
    } else {
        rest.strip_prefix(b"//")?
    };
    let mut names = Vec::new();
    for word in body.split(|b| b" \t!()&|".contains(b)).filter(|w| !w.is_empty()) {
        if word == b"defined" {
            continue;
        }
        let macro_like = word.len() > 2
            && word.iter().any(u8::is_ascii_uppercase)
            && word.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_');
        if !macro_like {
            return None;
        }
        names.push(word);
    }
    (!names.is_empty()).then_some(names)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len().max(1)).any(|w| w == needle)
}
