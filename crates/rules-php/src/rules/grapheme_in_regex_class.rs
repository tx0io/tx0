use tx0_rule::Context;

use super::regex::{Item, Node, any, report_each};

rule! {
    /// `preg_replace('/[é]/u', 'e', $s)` written with a combining accent is a class of two
    /// code points, `e` and the accent, and matches either alone. The same holds for emoji
    /// joined with U+200D and for variation selectors. Such characters belong outside
    /// classes, as alternatives.
    ///
    /// Reported is a class that contains a combining mark (U+0300 to U+036F), a variation
    /// selector or U+200D, written as itself right after a letter or symbol. Escapes such
    /// as `\x{FE0F}` are left alone: classes that strip these code points list them on
    /// purpose.
    GraphemeInRegexClass,
    "grapheme-in-regex-class",
    Recommended,
    Warning,
    ["bug"],
    "a character class of a regular expression contains a combining mark or joiner, so it matches the parts of a character separately",
}

fn check(cx: &mut Context<'_>) {
    let joiner = |c: char| {
        ('\u{300}'..='\u{36f}').contains(&c) || ('\u{fe00}'..='\u{fe0f}').contains(&c) || c == '\u{200d}'
    };
    report_each(cx, |site, root| {
        // A joiner written right after the character it belongs to, rather than as an escape
        // such as `\x{200D}`, which classes that strip these code points list on purpose.
        let attached: Vec<char> = site
            .body
            .chars()
            .zip(site.body.chars().skip(1))
            .filter(|&(before, c)| joiner(c) && (before.is_alphanumeric() || !before.is_ascii()))
            .map(|(_, c)| c)
            .collect();
        if attached.is_empty() {
            return None;
        }
        any(root, |node, _| {
            matches!(node, Node::Class(_, items, _)
                if items.iter().any(|i| matches!(i, Item::Char(c) if attached.contains(c))))
        })
        .then(|| "this class splits a character into its parts".to_owned())
    });
}
