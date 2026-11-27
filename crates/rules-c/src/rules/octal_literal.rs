use tx0_c::kind::{ARG_LIST, ASSIGN_EXPR, INIT_DECLARATOR, INT_LITERAL, LITERAL, NAME_REF};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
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

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == INT_LITERAL) else { continue };
            let text = token.text();
            let digits: Vec<u8> =
                text.iter().copied().take_while(u8::is_ascii_alphanumeric).filter(|b| *b != b'\'').collect();
            let octal = digits.len() > 1
                && digits[0] == b'0'
                && digits[1..].iter().all(|b| (b'0'..=b'7').contains(b));
            if !octal || permission(literal) {
                continue;
            }
            let shown = String::from_utf8_lossy(text).into_owned();
            let value = i64::from_str_radix(&String::from_utf8_lossy(&digits[1..]), 8).unwrap_or(0);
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
        if kind == ASSIGN_EXPR || kind == INIT_DECLARATOR || kind == tx0_c::kind::BINARY_EXPR {
            let named = parent
                .descendants()
                .filter(|n| n.kind() == NAME_REF || n.kind() == tx0_c::kind::NAME)
                .any(|n| {
                    let name = String::from_utf8_lossy(n.text()).to_ascii_lowercase();
                    name.contains("mode") || name.contains("perm")
                });
            if named {
                return true;
            }
        }
        if crate::syntax::is_statement(kind) || kind == tx0_c::kind::DECLARATION {
            return false;
        }
        node = parent;
    }
    false
}
