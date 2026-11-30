use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::{Kind, Node, parse, patterns};
use crate::syntax::recovered;

/// `/(a+)+$/`, `/(\w*)*x/`, `/(?:.*,)*end/`: a repetition with no upper bound around a
/// group that itself repeats without bound can match the same text in exponentially many
/// ways. On an input that almost matches, the backtracking engine of JavaScript tries all
/// of them, and a short string can block the event loop for minutes. Where the input comes
/// from users, this is a denial of service.
///
/// Reported are `*`, `+` and `{n,}` applied to a group that contains, at any depth, another
/// unbounded repetition. The pattern can usually be rewritten so that each part of the
/// input can be matched in one way only.
///
/// Many such patterns match each text in one way only, as `([a-z0-9-]+\.)+` does, where
/// every round of the outer repetition ends in a dot that the inner one does not match.
/// Where the automaton of the pattern shows that, the pattern is left alone; this is the
/// analysis that `regex-exponential-backtracking` confirms its findings with.
pub(crate) struct RegexNestedRepetition(RuleInfo);

impl RegexNestedRepetition {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-nested-repetition",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-1333"],
            "an unbounded repetition in a regular expression contains another one, which can backtrack exponentially",
        ))
    }
}

impl Default for RegexNestedRepetition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexNestedRepetition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter() {
            let flags = found.flags.as_deref().unwrap_or("");
            let Some(parsed) = parse(&found.text, flags.contains('u') || flags.contains('v')) else {
                continue;
            };
            let node = cx.tree().node(found.node);
            if parsed.iter().flatten().any(|n| nested(n, false))
                && !recovered(node)
                && !unambiguous(&found.text, flags)
            {
                cx.report(node, "a repeated group in this pattern contains another unbounded repetition")
                    .note("matching can take exponential time on inputs that almost match")
                    .emit();
            }
        }
    }
}

/// Whether a node has an unbounded repetition inside another one; `outer` says whether an
/// unbounded repetition encloses it.
fn nested(node: &Node, outer: bool) -> bool {
    match &node.kind {
        Kind::Quantified { atom, max: None, .. } => {
            if outer && can_repeat_text(atom) {
                return true;
            }
            nested(atom, true)
        }
        Kind::Quantified { atom, .. } => nested(atom, outer),
        Kind::Group { body, lookaround: false, .. } => body.iter().flatten().any(|n| nested(n, outer)),
        _ => false,
    }
}

/// Whether an atom matches at least one character, so that repeating it consumes text.
fn can_repeat_text(atom: &Node) -> bool {
    !matches!(atom.kind, Kind::Anchor(_)) && !matches!(&atom.kind, Kind::Escape(e) if e == "b" || e == "B")
}

/// Whether the automaton of a pattern shows that it matches each text in one way only.
fn unambiguous(text: &str, flags: &str) -> bool {
    if flags.chars().any(|c| !"dgimsuvy".contains(c)) {
        return false;
    }
    let unicode = flags.contains('u') || flags.contains('v');
    let dialect = tx0_regex::Dialect::JavaScript { unicode };
    let Ok(root) = tx0_regex::parse(text, dialect) else { return false };
    let options = tx0_regex::redos::Options {
        ignore_case: flags.contains('i'),
        dot_all: flags.contains('s'),
        multiline: flags.contains('m'),
    };
    tx0_regex::redos::free_of_exponential(&root, dialect, options)
}
