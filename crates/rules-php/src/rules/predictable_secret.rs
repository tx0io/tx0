use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{
    ARRAY_ELEMENT, ASSIGN_EXPR, BLOCK, ECHO_STMT, EXPR_STMT, FAT_ARROW, FOR_STMT, FOREACH_STMT, IF_STMT,
    INDEX_EXPR, PROPERTY_FETCH, RETURN_STMT, WHILE_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{
    Call, FUNCTIONS, calls, declared_name, enclosing_declaration, one_line, secret_name, string_value,
};

/// `$token = md5(uniqid())` or `$password = rand(1000, 9999)`: `rand`, `mt_rand`,
/// `uniqid`, `lcg_value` and `str_shuffle` are predictable, so tokens,
/// passwords, salts and keys made from them can be guessed. `random_bytes` and
/// `random_int` are made for secrets. A value counts as a secret when the variable,
/// property, key or function it goes to is named like one.
pub(crate) struct PredictableSecret(RuleInfo);

impl PredictableSecret {
    pub(crate) fn new() -> Self {
        Self(info(
            "predictable-secret",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-338"],
            "a token, password or key is made with a predictable random source",
        ))
    }
}

const PREDICTABLE: [&str; 6] = ["rand", "mt_rand", "uniqid", "lcg_value", "str_shuffle", "array_rand"];

/// The name of what the value at `node` is stored in or returned as.
fn destination(cx: &Context<'_>, node: SyntaxNode<'_>) -> Option<String> {
    let mut current = node;
    while let Some(parent) = current.parent() {
        match parent.kind() {
            ASSIGN_EXPR if parent.first_child() != Some(current) => {
                let target = parent.first_child()?;
                return Some(match target.kind() {
                    INDEX_EXPR => target
                        .children()
                        .nth(1)
                        .and_then(string_value)
                        .unwrap_or_else(|| one_line(cx, target)),
                    PROPERTY_FETCH => target
                        .child_tokens()
                        .last()
                        .map(|t| String::from_utf8_lossy(t.text()).into_owned())?,
                    _ => one_line(cx, target),
                });
            }
            ARRAY_ELEMENT
                if parent.child_token(FAT_ARROW).is_some() && parent.first_child() != Some(current) =>
            {
                return parent.first_child().and_then(string_value);
            }
            RETURN_STMT => {
                let function = enclosing_declaration(parent)?;
                return declared_name(function).map(|n| String::from_utf8_lossy(n.text()).into_owned());
            }
            EXPR_STMT | ECHO_STMT | BLOCK | IF_STMT | WHILE_STMT | FOR_STMT | FOREACH_STMT => return None,
            kind if FUNCTIONS.contains(&kind) => return None,
            _ => current = parent,
        }
    }
    None
}

impl Rule for PredictableSecret {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<Call<'_>> = calls(cx).filter(|c| PREDICTABLE.contains(&c.name())).collect();
        for call in found {
            let Some(name) = destination(cx, call.node) else { continue };
            let lower = name.to_ascii_lowercase();
            let seeded = call.name() == "uniqid"
                && call.args().any(|a| String::from_utf8_lossy(a.text()).contains("random_"));
            let time =
                ["time", "date", "last", "expire", "cache", "buster"].iter().any(|w| lower.contains(w));
            if !secret_name(&name) || time || seeded {
                continue;
            }
            let function = call.name().to_owned();
            cx.report(call.node, format!("`{name}` is made with `{function}`, which is predictable"))
                .note("use `random_bytes` or `random_int` for secrets")
                .emit();
        }
    }
}
