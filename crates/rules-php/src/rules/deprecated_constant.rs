use tx0_php::kind::{CONDITIONAL_EXPR, ELSEIF_CLAUSE, IF_STMT, NAME_EXPR};
use tx0_rule::Context;

use crate::syntax::{Call, plain_name};

rule! {
    /// `FILTER_SANITIZE_STRING`, `E_STRICT`, `FILTER_FLAG_HOST_REQUIRED`: PHP deprecated or
    /// removed these constants. A deprecated one prints a notice when used and goes away
    /// later; a removed one is an undefined constant and an error on PHP 8. The message
    /// names the version and the replacement. A constant named inside `defined()` is a
    /// check for it and is left alone.
    DeprecatedConstant,
    "deprecated-constant",
    Recommended,
    Warning,
    ["maintainability"],
    "a constant is used that PHP has deprecated or removed",
}

/// Constants: name, what happened in which version, and what to use instead.
const CONSTANTS: [(&str, &str, &str); 16] = [
    ("FILTER_SANITIZE_STRING", "deprecated in PHP 8.1", "`htmlspecialchars` when printing the value"),
    ("FILTER_SANITIZE_STRIPPED", "deprecated in PHP 8.1", "`htmlspecialchars` when printing the value"),
    ("FILTER_SANITIZE_MAGIC_QUOTES", "removed in PHP 8.0", "`FILTER_SANITIZE_ADD_SLASHES`"),
    (
        "FILTER_FLAG_SCHEME_REQUIRED",
        "removed in PHP 8.0",
        "nothing: `FILTER_VALIDATE_URL` always requires it",
    ),
    ("FILTER_FLAG_HOST_REQUIRED", "removed in PHP 8.0", "nothing: `FILTER_VALIDATE_URL` always requires it"),
    ("INTL_IDNA_VARIANT_2003", "removed in PHP 8.0", "`INTL_IDNA_VARIANT_UTS46`"),
    ("FILE_BINARY", "deprecated in PHP 8.1", "nothing: the flag has no effect"),
    ("FILE_TEXT", "deprecated in PHP 8.1", "nothing: the flag has no effect"),
    ("MT_RAND_PHP", "deprecated in PHP 8.3", "`MT_RAND_MT19937`"),
    ("ASSERT_ACTIVE", "deprecated in PHP 8.3", "the `zend.assertions` setting"),
    ("ASSERT_BAIL", "deprecated in PHP 8.3", "exceptions from `assert`"),
    ("ASSERT_CALLBACK", "deprecated in PHP 8.3", "exceptions from `assert`"),
    ("ASSERT_WARNING", "deprecated in PHP 8.3", "the `assert.exception` setting"),
    ("E_STRICT", "deprecated in PHP 8.4", "nothing: no error has this level since PHP 8.0"),
    ("DATE_RFC7231", "deprecated in PHP 8.5", "a format that states its time zone, such as `DATE_RFC2822`"),
    ("MB_OVERLOAD_STRING", "removed in PHP 8.0", "calls of the `mb_` functions"),
];

fn check(cx: &mut Context<'_>) {
    if !CONSTANTS.iter().any(|(name, _, _)| cx.text().contains(name)) {
        return;
    }
    let mut found = Vec::new();
    for node in cx.nodes_of(NAME_EXPR) {
        let Some(name) = plain_name(node) else { continue };
        let Some(&(name, what, instead)) = CONSTANTS.iter().find(|(c, _, _)| c.eq_ignore_ascii_case(&name))
        else {
            continue;
        };
        // A call's name, not a constant.
        if node
            .parent()
            .is_some_and(|p| p.kind() == tx0_php::kind::CALL_EXPR && p.first_child() == Some(node))
        {
            continue;
        }
        let in_defined =
            node.ancestors().filter_map(Call::of).any(|c| matches!(c.name(), "defined" | "constant"));
        // Inside `if (defined('NAME'))`, the code is ready for the constant to be missing.
        let guarded = node
            .ancestors()
            .filter(|a| matches!(a.kind(), IF_STMT | ELSEIF_CLAUSE | CONDITIONAL_EXPR))
            .any(|a| a.first_child().is_some_and(|c| String::from_utf8_lossy(c.text()).contains(name)));
        if in_defined || guarded {
            continue;
        }
        found.push((node, name, what, instead));
    }
    for (node, name, what, instead) in found {
        cx.report(node, format!("`{name}` is {what}")).note(format!("use {instead}")).emit();
    }
}
