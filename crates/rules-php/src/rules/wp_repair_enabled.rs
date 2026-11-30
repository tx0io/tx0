use tx0_php::kind::TRUE_KW;
use tx0_rule::Context;

use super::wordpress_config::defines;
use crate::syntax::literal_keyword;

rule! {
    /// `define('WP_ALLOW_REPAIR', true)` turns on `wp-admin/maint/repair.php`, which
    /// repairs and optimizes the database tables for anyone who opens it, without a login.
    /// Strangers can then start heavy table work at will. Set the constant only for the
    /// moment of a repair and remove it afterwards.
    WpRepairEnabled,
    "wp-repair-enabled",
    Recommended,
    Warning,
    ["security", "cwe-306"],
    "the WordPress database repair page is turned on, and it needs no login",
}

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = defines(cx)
        .into_iter()
        .filter(|d| d.name == "WP_ALLOW_REPAIR" && d.value().and_then(literal_keyword) == Some(TRUE_KW))
        .map(|d| d.call.node)
        .collect();
    for node in found {
        cx.report(node, "the database repair page is open to everyone while `WP_ALLOW_REPAIR` is true")
            .emit();
    }
}
