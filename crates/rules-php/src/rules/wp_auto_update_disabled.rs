use tx0_php::kind::{FALSE_KW, TRUE_KW};
use tx0_rule::Context;

use super::wordpress_config::defines;
use crate::syntax::literal_keyword;

rule! {
    /// `define('AUTOMATIC_UPDATER_DISABLED', true)` and `define('WP_AUTO_UPDATE_CORE',
    /// false)` stop `WordPress` from installing updates by itself, security releases
    /// included. A site whose updates come from a deployment can do this deliberately;
    /// otherwise known holes stay open until someone updates by hand.
    ///
    /// Reported is either `define`, as a statement at the top of a file outside tests.
    WpAutoUpdateDisabled,
    "wp-auto-update-disabled",
    Strict,
    Warning,
    ["security", "cwe-1104"],
    "automatic WordPress updates, security releases included, are turned off",
}

fn check(cx: &mut Context<'_>) {
    if cx.path().contains("test") {
        return;
    }
    let found: Vec<_> = defines(cx)
        .into_iter()
        .filter(super::wordpress_config::Define::top_level)
        .filter(|d| {
            let value = d.value().and_then(literal_keyword);
            match d.name.as_str() {
                "AUTOMATIC_UPDATER_DISABLED" => value == Some(TRUE_KW),
                "WP_AUTO_UPDATE_CORE" => value == Some(FALSE_KW),
                _ => false,
            }
        })
        .map(|d| (d.call.node, d.name))
        .collect();
    for (node, name) in found {
        cx.report(node, format!("`{name}` turns off automatic updates, security releases included")).emit();
    }
}
