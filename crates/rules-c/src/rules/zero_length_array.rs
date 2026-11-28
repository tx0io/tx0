use tx0_c::kind::{ARRAY_DECLARATOR, LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `char data[0];` at the end of a struct is the GNU spelling of a flexible array
/// member; standard C rejects a zero length and spells it `char data[];`.
pub(crate) struct ZeroLengthArray(RuleInfo);

impl ZeroLengthArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "zero-length-array",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an array is declared with length zero, an extension of GNU C",
        ))
    }
}

impl Default for ZeroLengthArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ZeroLengthArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(ARRAY_DECLARATOR)
            .filter(|a| a.children().any(|c| c.kind() == LITERAL && crate::facts::constant(c) == Some(0)))
            .collect();
        for array in found {
            cx.report(array, "an array of length zero is an extension of GNU C")
                .note("write a flexible array member, `[]`")
                .emit();
        }
    }
}
