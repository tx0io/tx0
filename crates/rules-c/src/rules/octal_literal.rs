use tx0_c::kind::{ARG_LIST, ASSIGN_EXPR, INIT_DECLARATOR, INT_LITERAL, LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::Call;

/// `int codes[] = { 010, 020, 100 };`: a leading zero makes an integer literal octal, so
/// `010` is eight. Written among decimal numbers, as padding, it is a different value
/// than it looks.
///
/// File permissions are octal by convention and are left alone: literals given to
/// functions whose name holds `mod`, `open`, `mkdir`, `umask`, `creat`, `mkfifo` or
/// `mknod`, and literals stored in or compared with names that hold `mode` or `perm`.
/// Literals from `00` to `07` mean the same in decimal and are left alone too.
pub(crate) struct OctalLiteral(RuleInfo);

impl OctalLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "octal-literal",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an integer literal starts with 0 and is octal, which reads like a decimal number",
        ))
    }
}

impl Default for OctalLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OctalLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == INT_LITERAL) else { continue };
            let text = token.text();
            let digits: Vec<u8> =
                text.iter().copied().take_while(u8::is_ascii_alphanumeric).filter(|b| *b != b'\'').collect();
            let octal = digits.len() > 1
                && digits[0] == b'0'
                && digits[1..].iter().all(|b| (b'0'..=b'7').contains(b));
            let value =
                i64::from_str_radix(&String::from_utf8_lossy(digits.get(1..).unwrap_or(&[])), 8).unwrap_or(0);
            // `00` to `07` mean the same in octal and decimal.
            if !octal || value < 8 || permission(literal) {
                continue;
            }
            let shown = String::from_utf8_lossy(text).into_owned();
            cx.report(literal, format!("`{shown}` is octal, the number {value}")).emit();
        }
    }
}

/// Whether a literal stands where file permissions do.
fn permission(literal: SyntaxNode<'_>) -> bool {
    let mut node = literal;
    while let Some(parent) = node.parent() {
        let kind = parent.kind();
        if kind == ARG_LIST {
            let call = parent.parent().and_then(Call::of);
            let name =
                call.map(|c| String::from_utf8_lossy(c.name()).to_ascii_lowercase()).unwrap_or_default();
            return ["mod", "open", "mkdir", "umask", "creat", "mkfifo", "mknod", "perm"]
                .iter()
                .any(|w| name.contains(w));
        }
        // The name the value is stored in or compared with: the left side of an
        // assignment, the declared name, or the other operand.
        let other = if kind == ASSIGN_EXPR || kind == INIT_DECLARATOR {
            parent.first_child().filter(|c| *c != node)
        } else if kind == tx0_c::kind::BINARY_EXPR {
            parent.children().find(|c| *c != node)
        } else {
            None
        };
        if other.is_some_and(|o| {
            o.tokens().filter(|t| t.kind() == tx0_c::kind::IDENT).any(|t| {
                let name = String::from_utf8_lossy(t.text()).to_ascii_lowercase();
                name.contains("mode") || name.contains("perm")
            })
        }) {
            return true;
        }
        if crate::syntax::is_statement(kind) || kind == tx0_c::kind::DECLARATION {
            return false;
        }
        node = parent;
    }
    false
}
