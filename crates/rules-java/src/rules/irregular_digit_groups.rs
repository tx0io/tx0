use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{FLOAT_LITERAL, INT_LITERAL, LITERAL};

/// Underscores in `1_000_000` show the thousands; in `1_000_00` they suggest a value the
/// literal does not have, often because a digit was lost or added.
///
/// Reported is an integer literal, or the integer part of a decimal one, whose groups of
/// digits after the first are not all of one size, or whose first group is longer than the
/// others.
pub(crate) struct IrregularDigitGroups(RuleInfo);

impl IrregularDigitGroups {
    pub(crate) fn new() -> Self {
        Self(info(
            "irregular-digit-groups",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "the underscores of a number literal split its digits into groups of different sizes",
        ))
    }
}

impl Default for IrregularDigitGroups {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IrregularDigitGroups {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token() else { continue };
            if (token.kind() != INT_LITERAL && token.kind() != FLOAT_LITERAL) || !token.text().contains(&b'_')
            {
                continue;
            }
            if irregular(token.text(), token.kind() == FLOAT_LITERAL) {
                found.push(literal);
            }
        }
        for literal in found {
            cx.report(literal, "the digit groups of this number have different sizes").emit();
        }
    }
}

/// Whether the groups of digits of a literal are irregular.
fn irregular(text: &[u8], floating: bool) -> bool {
    let lower = text.to_ascii_lowercase();
    let (digits, hex) = if let Some(rest) = lower.strip_prefix(b"0x") {
        (rest.to_vec(), true)
    } else if let Some(rest) = lower.strip_prefix(b"0b") {
        (rest.to_vec(), false)
    } else {
        (lower.clone(), false)
    };
    let part: Vec<u8> = if floating && !hex {
        digits.iter().copied().take_while(|b| b.is_ascii_digit() || *b == b'_').collect()
    } else {
        digits.iter().copied().take_while(|b| b.is_ascii_hexdigit() || *b == b'_').collect()
    };
    let groups: Vec<&[u8]> = part.split(|b| *b == b'_').collect();
    if groups.len() < 2 {
        return false;
    }
    let size = groups[1].len();
    groups[1..].iter().any(|g| g.len() != size) || groups[0].len() > size || groups[0].is_empty()
}
