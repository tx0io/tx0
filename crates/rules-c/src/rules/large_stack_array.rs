use tx0_c::kind::{
    ARRAY_DECLARATOR, CHAR_KW, DECLARATION, DOUBLE_KW, FLOAT_KW, INIT_DECLARATOR, LONG_KW, NAME, SPECIFIERS,
};
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info_with;
use super::parts::in_block;
use crate::syntax::{int_literal, literal_token};
use crate::types::{Derived, derivations, specifiers_width};

/// `char buffer[1 << 20];` in a function: a large array with automatic storage lives on
/// the stack, which is often 8 MiB for the main thread, less for other threads and much
/// less in kernels and embedded systems. Overflowing it crashes without a diagnosis, or
/// worse, runs into other memory. A large buffer belongs on the heap or in static storage.
///
/// The size is computed from literal dimensions and the element types whose size is
/// certain: the character types, `short`, `int`, `long`, `float`, `double`, the
/// fixed-width types, and pointers, counted as 8 bytes. The limit is the parameter
/// `max_bytes`, 65536 by default.
pub(crate) struct LargeStackArray(RuleInfo);

impl LargeStackArray {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "large-stack-array",
            Tier::Recommended,
            &["bug", "cwe-770"],
            "a local array is larger than the configured number of bytes, so it may overflow the stack",
            &[("max_bytes", 65536, "the largest size in bytes of an array with automatic storage")],
        ))
    }
}

impl Default for LargeStackArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LargeStackArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECLARATION])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = u64::try_from(cx.integer("max_bytes")).unwrap_or(u64::MAX);
        for declaration in cx.nodes_of(DECLARATION) {
            if !in_block(declaration) {
                continue;
            }
            let Some(specifiers) = declaration.child(SPECIFIERS) else { continue };
            if specifiers.child_tokens().any(|t| {
                tx0_c::kind::STORAGE.contains(t.kind())
                    && t.kind() != tx0_c::kind::REGISTER_KW
                    && t.kind() != tx0_c::kind::AUTO_KW
            }) {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                let Some(declarator) = init.first_child() else { continue };
                let Some(bytes) = size(specifiers, declarator) else { continue };
                if bytes <= max {
                    continue;
                }
                let name = crate::syntax::declarator_name(declarator)
                    .map(|n| String::from_utf8_lossy(n.text()).into_owned())
                    .unwrap_or_default();
                cx.report(declarator, format!("`{name}` takes {bytes} bytes of stack, more than {max}"))
                    .note("allocate it on the heap or give it static storage")
                    .emit();
            }
        }
    }
}

/// The size in bytes of an array declarator with literal dimensions and an element type
/// of known size.
fn size(specifiers: SyntaxNode<'_>, declarator: SyntaxNode<'_>) -> Option<u64> {
    let derived = derivations(declarator)?;
    let arrays = derived.iter().take_while(|d| **d == Derived::Array).count();
    if arrays == 0 {
        return None;
    }
    let element = match derived.get(arrays) {
        Some(Derived::Pointer { .. }) => 8,
        Some(_) => return None,
        None => element_size(specifiers)?,
    };
    let mut total: u64 = element;
    let mut node = crate::syntax::declarator_name_node(declarator)?;
    for _ in 0..arrays {
        let array = node.parent().filter(|p| p.kind() == ARRAY_DECLARATOR)?;
        let length = array.children().find(|c| *c != node && c.kind() != NAME)?;
        let (value, _, _) = int_literal(literal_token(length)?.text())?;
        total = total.checked_mul(value)?;
        node = array;
    }
    Some(total)
}

fn element_size(specifiers: SyntaxNode<'_>) -> Option<u64> {
    if let Some(width) = specifiers_width(specifiers) {
        return Some(if width.long && width.bits == 32 { 8 } else { u64::from(width.bits / 8) });
    }
    let tokens: Vec<_> = specifiers
        .child_tokens()
        .map(tx0_syntax::SyntaxToken::kind)
        .filter(|k| !tx0_c::kind::QUALIFIERS.contains(*k) && !tx0_c::kind::STORAGE.contains(*k))
        .collect();
    if specifiers.children().next().is_some() {
        return None;
    }
    match tokens.as_slice() {
        [k] if *k == FLOAT_KW => Some(4),
        [k] if *k == DOUBLE_KW => Some(8),
        [a, b] if *a == LONG_KW && *b == DOUBLE_KW => Some(16),
        [k] if *k == CHAR_KW => Some(1),
        _ => None,
    }
}
