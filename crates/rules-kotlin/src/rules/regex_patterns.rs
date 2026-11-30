//! Rules that read the regular expressions of a file: patterns that do not compile, and
//! parts of patterns that can never match or never matter.

use tx0_config::{Level, RuleInfo, Tier};
use tx0_regex::Dialect;
use tx0_regex::redos::{Growth, Options, Semantics, analyze};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Group, Mode, Node, consumes, items, matches_char, nullable, report_each, sites, walk};

/// `Regex("[a-z")`, `"(".toRegex()` and `Pattern.compile("{name}")` throw a
/// `PatternSyntaxException` the first time they run: the pattern is not valid in the syntax
/// of `java.util.regex.Pattern`, which Kotlin uses on the JVM. Common causes are unescaped
/// parentheses, brackets and braces, quantifiers with nothing to repeat, ranges that run
/// backwards and escapes that `Pattern` does not define.
///
/// Reported is a pattern written as a string literal without templates, or a concatenation
/// of such literals, given to `Regex`, `toRegex`, `toPattern` or `Pattern.compile`.
pub(crate) struct InvalidRegex(RuleInfo);

impl InvalidRegex {
    pub(crate) fn new() -> Self {
        Self(info(
            "invalid-regex",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a regular expression literal is malformed, so compiling it throws",
        ))
    }
}

impl Default for InvalidRegex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InvalidRegex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let sites = sites(cx);
        let tree = cx.tree();
        for site in sites.iter() {
            if let Err(problem) = &site.parsed {
                cx.report(
                    tree.node(site.node),
                    format!("this regular expression does not compile: {}", problem.0),
                )
                .emit();
            }
        }
    }
}

/// `(png|jpg|png)` lists `png` twice. The second copy can never be the alternative that
/// matches, since the first one is tried before it; it is usually a typo for another value
/// that is now missing.
///
/// Reported is an alternative that is the same as an earlier one of the same choice.
pub(crate) struct RegexDuplicateAlternative(RuleInfo);

impl RegexDuplicateAlternative {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-duplicate-alternative",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an alternative of a regular expression repeats an earlier one, so it can never be the one that matches",
        ))
    }
}

impl Default for RegexDuplicateAlternative {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexDuplicateAlternative {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        report_each(cx, |_, root| {
            let mut bad = false;
            walk(root, &mut |node, _| {
                if let Node::Alt(alternatives) = node {
                    bad |= alternatives.iter().enumerate().any(|(i, a)| alternatives[..i].contains(a));
                }
            });
            bad.then(|| "an alternative of this regular expression repeats an earlier one".to_owned())
        });
    }
}

/// `(a*)*` and `(x?)+` repeat a part that can match the empty string. The repetition adds
/// nothing that its body does not already match, and makes the matcher try the empty
/// match again and again; it usually means a `*` or `?` slipped into the body.
///
/// Reported is an unbounded repetition whose body can match the empty string but contains
/// something that matches characters.
pub(crate) struct RegexEmptyRepeat(RuleInfo);

impl RegexEmptyRepeat {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-empty-repeat",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an unbounded repetition in a regular expression repeats a part that can match nothing",
        ))
    }
}

impl Default for RegexEmptyRepeat {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexEmptyRepeat {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        report_each(cx, |_, root| {
            let mut bad = false;
            walk(root, &mut |node, _| {
                let Node::Repeat(body, _, None, _) = node else { return };
                let mut matches_text = false;
                walk(body, &mut |inner, _| {
                    matches_text |=
                        matches!(inner, Node::Char(_) | Node::Any | Node::Class(..) | Node::Set(_));
                });
                bad |= nullable(body) && matches_text;
            });
            bad.then(|| "a repetition repeats a part that can match nothing".to_owned())
        });
    }
}

/// `(a)\2` refers to a second group that does not exist, and `\1(a)` to a group that has
/// not matched yet when the reference is reached: such a reference never matches, so the
/// whole alternative never does. `Pattern` reads a back reference by number without
/// checking that the group exists before it.
///
/// Reported is a numbered back reference to a group that is not opened before it in the
/// pattern.
pub(crate) struct RegexUnmatchedBackreference(RuleInfo);

impl RegexUnmatchedBackreference {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-unmatched-backreference",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a pattern refers back to a capture that does not exist yet at that point",
        ))
    }
}

impl Default for RegexUnmatchedBackreference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexUnmatchedBackreference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        report_each(cx, |_, root| {
            let mut found = None;
            walk(root, &mut |node, _| {
                if let Node::Backref(number, before) = node
                    && number > before
                    && found.is_none()
                {
                    found = Some(format!(
                        "`\\{number}` refers to a group that is not defined before it, so it never matches"
                    ));
                }
            });
            found
        });
    }
}

/// `(?=a)b` asks for an `a` at the current position and then matches a `b` at the same
/// position, which cannot both hold; `(?!a)a` asks for the opposite of what follows. The
/// lookahead or the character after it is wrong.
///
/// Reported is a positive lookahead whose first character differs from the character that
/// follows the lookahead, and a negative lookahead of exactly the character that follows
/// it, unless the pattern ignores case.
pub(crate) struct RegexImpossibleLookahead(RuleInfo);

impl RegexImpossibleLookahead {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-impossible-lookahead",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a lookahead in a regular expression contradicts the character that follows it, so the pattern never matches",
        ))
    }
}

impl Default for RegexImpossibleLookahead {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexImpossibleLookahead {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        report_each(cx, |site, root| {
            if site.options.is_none() || site.has_option(&["IGNORE_CASE", "CASE_INSENSITIVE"], 'i') {
                return None;
            }
            let mut bad = false;
            walk(root, &mut |node, _| {
                for pair in items(node).windows(2) {
                    let (Node::Group(Group::Lookahead(negative), body), Node::Char(next)) =
                        (&pair[0], &pair[1])
                    else {
                        continue;
                    };
                    let first = items(body).first();
                    bad |= if *negative {
                        **body == Node::Char(*next)
                    } else {
                        matches!(first, Some(Node::Char(c)) if c != next)
                    };
                }
            });
            bad.then(|| "a lookahead contradicts the character after it, so this never matches".to_owned())
        });
    }
}

/// `a^b` can never match: `^` matches at the start of the input, where no `a` can come
/// before it. Likewise `$` matches only at the end, or before a final line terminator, so
/// `$b` followed by a character other than a line terminator never matches, and `\A` and
/// `\z` mark the very start and end. With the `MULTILINE` option `^` and `$` also match at
/// line breaks, and are left alone.
///
/// Reported is `^` or `\A` after something that always consumes a character, and `$`, `\Z`
/// or `\z` before something that always consumes a character other than a line
/// terminator, within one sequence of the pattern.
pub(crate) struct RegexUnmatchableAnchor(RuleInfo);

impl RegexUnmatchableAnchor {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-unmatchable-anchor",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a ^ or $ in a regular expression stands where it can never match, so the pattern never matches",
        ))
    }
}

impl Default for RegexUnmatchableAnchor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexUnmatchableAnchor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        report_each(cx, |site, root| {
            let multiline = site.options.is_none() || site.has_option(&["MULTILINE"], 'm');
            let mut bad = false;
            walk(root, &mut |node, _| {
                if !matches!(node, Node::Seq(_)) {
                    return;
                }
                let list = items(node);
                for (i, item) in list.iter().enumerate() {
                    let Node::Anchor(anchor) = item else { continue };
                    let before = list[..i].iter().any(consumes);
                    let after_any = list[i + 1..].iter().any(consumes);
                    let after_text = list[i + 1..].iter().any(|n| {
                        consumes(n)
                            && matches_char(n, '\n') == Some(false)
                            && matches_char(n, '\r') == Some(false)
                    });
                    bad |= match anchor {
                        '^' => before && !multiline,
                        'A' => before,
                        '$' => after_text && !multiline,
                        'Z' => after_text,
                        'z' => after_any,
                        _ => false,
                    };
                }
            });
            bad.then(|| "an anchor of this regular expression stands where it can never match".to_owned())
        });
    }
}

/// `^yes|no$` reads as `(^yes)|(no$)`: `|` binds more loosely than anything else, so the
/// `^` belongs to the first alternative only and the `$` to the last. A string that
/// contains `no` anywhere before its end, or starts with `yes`, matches. The anchors were
/// meant for the whole choice, as in `^(yes|no)$`.
///
/// Reported is a pattern whose top level is a choice of alternatives, when the first one
/// starts with `^` or the last one ends with `$` but not all of them do.
pub(crate) struct RegexAnchorBindsOneAlternative(RuleInfo);

impl RegexAnchorBindsOneAlternative {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-anchor-binds-one-alternative",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a ^ or $ in a regular expression applies only to the first or last alternative, not to all of them",
        ))
    }
}

impl Default for RegexAnchorBindsOneAlternative {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexAnchorBindsOneAlternative {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        report_each(cx, |_, root| {
            let Node::Alt(alternatives) = root else { return None };
            let starts = |a: &Node| items(a).first() == Some(&Node::Anchor('^'));
            let ends = |a: &Node| items(a).last() == Some(&Node::Anchor('$'));
            let first = alternatives.first().is_some_and(starts) && !alternatives.iter().all(starts);
            let last = alternatives.last().is_some_and(ends) && !alternatives.iter().all(ends);
            (first || last).then(|| {
                let anchor = if first { "`^`" } else { "`$`" };
                format!("{anchor} applies to one alternative only, since `|` binds more loosely")
            })
        });
    }
}

/// `.*+x` never matches: a possessive quantifier takes as much as it can and gives
/// nothing back, so `.*+` eats the `x` too and the pattern fails at the `x`. A possessive
/// quantifier is only safe when what follows cannot match what it repeats.
///
/// Reported is an unbounded possessive quantifier on a single character, class or `.`,
/// followed directly by a character that it also matches.
pub(crate) struct RegexPossessiveStarves(RuleInfo);

impl RegexPossessiveStarves {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-possessive-starves",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a possessive quantifier takes the characters that the next part of the regular expression needs, so it never matches",
        ))
    }
}

impl Default for RegexPossessiveStarves {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexPossessiveStarves {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        report_each(cx, |_, root| {
            let mut bad = false;
            walk(root, &mut |node, _| {
                for pair in items(node).windows(2) {
                    if let (Node::Repeat(body, _, None, Mode::Possessive), Node::Char(c)) =
                        (&pair[0], &pair[1])
                        && matches_char(body, *c) == Some(true)
                    {
                        bad = true;
                    }
                }
            });
            bad.then(|| {
                "a possessive quantifier takes the character that follows it, so this never matches"
                    .to_owned()
            })
        });
    }
}

/// `Regex("^(\\w+\\s?)*$")`: on an input that almost matches, such as a long run of letters
/// followed by `!`, the backtracking matcher of `java.util.regex` tries exponentially many
/// ways to split the letters between the inner and the outer repetition before it gives up.
/// A string of a few dozen characters can keep a thread busy for minutes (CWE-1333), which
/// is a denial of service when the string comes from a user.
///
/// The pattern is searched for ambiguity, and every candidate is confirmed by running the
/// input it suggests on a matcher that follows the pattern exactly, matching the whole
/// input. Patterns that match the empty string, which succeed at once when a `Regex` is
/// used to search, are left alone. The finding names the input.
pub(crate) struct RegexExponentialBacktracking(RuleInfo);

impl RegexExponentialBacktracking {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-exponential-backtracking",
            Tier::Recommended,
            Level::Warning,
            &["bug", "security", "cwe-1333"],
            "a regular expression takes exponential time on some inputs, confirmed with an input that shows it",
        ))
    }
}

impl Default for RegexExponentialBacktracking {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexExponentialBacktracking {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let sites = sites(cx);
        let tree = cx.tree();
        for site in sites.iter() {
            let Ok(root) = &site.parsed else { continue };
            if site.options.is_none() {
                continue;
            }
            let options = Options {
                ignore_case: site.has_option(&["IGNORE_CASE", "CASE_INSENSITIVE"], 'i'),
                dot_all: site.has_option(&["DOT_MATCHES_ALL", "DOTALL"], 's'),
                multiline: site.has_option(&["MULTILINE"], 'm'),
            };
            // A pattern that matches the empty string succeeds at once when it is used to
            // search, so only patterns that need text are judged, as matched in full.
            if nullable(root) {
                continue;
            }
            let Some(slow) = analyze(root, Dialect::Java, options, Semantics::Full) else { continue };
            if slow.growth != Growth::Exponential {
                continue;
            }
            cx.report(tree.node(site.node), slow.message()).note(slow.note()).emit();
        }
    }
}
