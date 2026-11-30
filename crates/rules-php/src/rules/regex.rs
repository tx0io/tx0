//! The regular expressions of a file, read from the string literals given to the `preg_*`
//! functions, for the rules that look into them.
//!
//! A pattern is written between delimiters, as `'/^\d+$/i'`, with its modifiers after the
//! closing delimiter. The body is read in the PCRE dialect of `tx0_regex`; what that reader
//! rejects or does not model is a [`Problem`], and the rules leave such patterns alone.
//! Patterns with the `x` modifier, where white space and `#` mean something else, or with
//! the `n` modifier, where plain groups do not capture, are not read at all.

use tx0_rule::Context;
use tx0_syntax::NodeId;

use super::regex_delimiter::PREG;
use crate::syntax::{calls, string_value};

pub(crate) use tx0_regex::{Group, Item, Mode, Node, Problem, consumes, items, matches_char, nullable, walk};

/// A regular expression found in the code.
pub(crate) struct Site {
    /// The argument that holds the pattern.
    pub(crate) node: NodeId,
    /// The function it is given to, lowercase.
    pub(crate) function: String,
    /// The pattern between the delimiters.
    pub(crate) body: String,
    /// The modifiers after the closing delimiter.
    pub(crate) modifiers: String,
    /// The replacement of `preg_replace`, when it is a string literal, with its node.
    pub(crate) replacement: Option<(NodeId, String)>,
    /// The pattern as read, or what makes it unreadable.
    pub(crate) parsed: Result<Node, Problem>,
}

impl Site {
    /// Whether a modifier is set after the delimiter or switched on inside the pattern, as
    /// `(?i)`.
    pub(crate) fn has(&self, modifier: char) -> bool {
        self.modifiers.contains(modifier) || inline_flags(&self.body).contains(modifier)
    }

    /// Whether the pattern works on characters rather than bytes: the `u` modifier or a
    /// leading `(*UTF)` or `(*UTF8)`.
    pub(crate) fn unicode(&self) -> bool {
        self.modifiers.contains('u') || self.body.starts_with("(*UTF")
    }

    /// The pattern, read without problems.
    pub(crate) fn tree(&self) -> Option<&Node> {
        self.parsed.as_ref().ok()
    }
}

/// The regular expressions of the file, read once for all rules.
pub(crate) struct Sites(pub(crate) Vec<Site>);

/// The letters of the flags switched on inside a pattern, as `(?i)` or `(?mi:`.
fn inline_flags(source: &str) -> String {
    let mut out = String::new();
    let mut rest = source;
    while let Some(i) = rest.find("(?") {
        let after = &rest[i + 2..];
        let flags: String = after.chars().take_while(char::is_ascii_alphabetic).collect();
        if after[flags.len()..].starts_with([')', ':', '-']) {
            out.push_str(&flags);
        }
        rest = after;
    }
    out
}

/// The pattern between the delimiters and the modifiers after them.
pub(crate) fn split_delimiters(text: &str) -> Option<(&str, &str)> {
    let first = text.chars().next()?;
    if first.is_ascii_alphanumeric() || first == '\\' || first.is_whitespace() {
        return None;
    }
    let closing = match first {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        other => other,
    };
    let body = &text[first.len_utf8()..];
    let end = body.rfind(closing)?;
    let modifiers = &body[end + closing.len_utf8()..];
    modifiers.chars().all(|c| c.is_ascii_alphabetic()).then_some((&body[..end], modifiers))
}

/// The regular expressions of the file, shared by the rules that ask.
pub(crate) fn sites(cx: &Context<'_>) -> std::rc::Rc<Sites> {
    let has_preg = cx.text_has("preg_");
    cx.shared(|_| {
        let mut out = Vec::new();
        if !has_preg {
            return Sites(out);
        }
        for call in calls(cx).filter(|c| PREG.contains(&c.name())) {
            let Some(pattern) = call.arg(0) else { continue };
            let Some(text) = string_value(pattern) else { continue };
            let Some((body, modifiers)) = split_delimiters(&text) else { continue };
            if modifiers.contains(['x', 'n', 'e']) || inline_flags(body).contains(['x', 'n']) {
                continue;
            }
            let replacement = if call.name() == "preg_replace" {
                call.arg(1).and_then(|r| Some((r.id(), string_value(r)?)))
            } else {
                None
            };
            out.push(Site {
                node: pattern.id(),
                function: call.name().to_owned(),
                body: body.to_owned(),
                modifiers: modifiers.to_owned(),
                replacement,
                parsed: tx0_regex::parse(body, tx0_regex::Dialect::Pcre),
            });
        }
        Sites(out)
    })
}

/// Reports `message` at the pattern of every site for which `find` gives `Some`, with
/// the message it gives.
pub(crate) fn report_each(cx: &mut Context<'_>, mut find: impl FnMut(&Site, &Node) -> Option<String>) {
    let sites = sites(cx);
    let mut found = Vec::new();
    for site in &sites.0 {
        let Some(root) = site.tree() else { continue };
        if let Some(message) = find(site, root) {
            found.push((site.node, message));
        }
    }
    let tree = cx.tree();
    for (node, message) in found {
        cx.report(tree.node(node), message).emit();
    }
}

/// Whether some part of a pattern satisfies `test`.
pub(crate) fn any(root: &Node, mut test: impl FnMut(&Node, &[&Node]) -> bool) -> bool {
    let mut hit = false;
    walk(root, &mut |node, path| hit = hit || test(node, path));
    hit
}

#[cfg(test)]
mod tests {
    use super::{inline_flags, split_delimiters};

    #[test]
    fn delimiters() {
        assert_eq!(split_delimiters("/a+/i"), Some(("a+", "i")));
        assert_eq!(split_delimiters("{a{2}}u"), Some(("a{2}", "u")));
        assert_eq!(split_delimiters("#a/b#"), Some(("a/b", "")));
        assert_eq!(split_delimiters("abc"), None);
        assert_eq!(split_delimiters("/a/ i"), None);
        assert_eq!(inline_flags("(?i)a(?m-s:b)(?-x)"), "im");
    }
}
