use std::collections::HashMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxKind, SyntaxNode, SyntaxToken};
use tx0_ts::kind::{
    GET_ACCESSOR, METHOD, OBJECT_EXPR, PROPERTY, SET_ACCESSOR, SHORTHAND_PROPERTY, SPREAD_ELEMENT,
};

use super::info;
use crate::scope::access;
use crate::syntax::{key_text, member_name_token, recovered};

/// `{ a: 1, a: 2 }`: when an object literal gives the same key twice, the later value
/// replaces the earlier one, which is then written for nothing.
///
/// Keys are compared as JavaScript compares them: names and strings by their text, so `a`,
/// `'a'` and `"\x61"` are the same key, and numbers by the string they convert to, so `1`,
/// `1.0` and `'1'` are too. A getter and a setter of the same name make one property and
/// are not a repetition. Computed keys are not compared, and a spread between two equal
/// keys starts over, since what it copies may already replace the first. `__proto__` sets
/// the prototype rather than a property and is left alone. An object literal that is the
/// target of a destructuring assignment reads properties rather than giving them, and may
/// read one twice.
pub(crate) struct DuplicateKey(RuleInfo);

impl DuplicateKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-key",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an object literal gives the same key twice",
        ))
    }
}

impl Default for DuplicateKey {
    fn default() -> Self {
        Self::new()
    }
}

/// What a member of an object literal defines under its key.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Value,
    Getter,
    Setter,
}

impl Rule for DuplicateKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let objects = cx.nodes_of(OBJECT_EXPR);
        // A key can repeat only among two members or more.
        for object in objects.filter(|o| o.children().nth(1).is_some() && !access(*o).writes()) {
            // By key, the first member that defines each part, with its place among the
            // members: a member conflicts with the earliest of the parts it cannot pair with.
            // A map rather than a list of the members seen, since data-like literals have
            // thousands of keys.
            let mut seen: HashMap<String, [Option<(usize, SyntaxNode<'_>)>; 3]> = HashMap::new();
            for (place, member) in object.children().enumerate() {
                if member.kind() == SPREAD_ELEMENT {
                    seen.clear();
                    continue;
                }
                let Some((key, token, part)) = key(member) else { continue };
                if key == "__proto__" {
                    continue;
                }
                let firsts = seen.entry(key).or_default();
                let accessor_pair = |p: Part| {
                    (part == Part::Getter && p == Part::Setter) || (part == Part::Setter && p == Part::Getter)
                };
                let first = [Part::Value, Part::Getter, Part::Setter]
                    .into_iter()
                    .filter(|p| !accessor_pair(*p))
                    .filter_map(|p| firsts[p as usize])
                    .min_by_key(|(place, _)| *place)
                    .map(|(_, node)| node);
                if let Some(first) = first.filter(|_| !recovered(member)) {
                    let text = String::from_utf8_lossy(token.text()).into_owned();
                    let range = token.text_range();
                    cx.report_span(
                        Span::new(range.start, range.end),
                        crate::symbol(member),
                        format!("the key `{text}` is given again, so its earlier value is lost"),
                    )
                    .label(first, "first given here")
                    .emit();
                }
                firsts[part as usize].get_or_insert((place, member));
            }
        }
    }
}

/// The key of a member of an object literal as a string, its token, and what it defines.
fn key(member: SyntaxNode<'_>) -> Option<(String, SyntaxToken<'_>, Part)> {
    let kind: SyntaxKind = member.kind();
    let part = match kind {
        k if k == GET_ACCESSOR => Part::Getter,
        k if k == SET_ACCESSOR => Part::Setter,
        k if k == PROPERTY || k == SHORTHAND_PROPERTY || k == METHOD => Part::Value,
        _ => return None,
    };
    let token = if kind == SHORTHAND_PROPERTY { member.first_token()? } else { member_name_token(member)? };
    Some((key_text(token)?, token, part))
}
