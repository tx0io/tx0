use tx0_php::kind::INCLUDE_EXPR;
use tx0_rule::Context;

use super::wordpress_config::{CONSTANTS, defines};
use crate::syntax::enclosing_function;

rule! {
    /// `require_once ABSPATH . 'wp-settings.php';` loads `WordPress`, which reads the
    /// configuration constants while it starts. A `define('WP_DEBUG', true)` after that line
    /// comes too late: `WordPress` has already read the constant, or defined it with its
    /// default, and the setting has no effect. Move it above the line that loads
    /// `wp-settings.php`.
    ///
    /// Reported is the `define` of a constant that `WordPress` reads, below the `require` or
    /// `include` of `wp-settings.php` in the same file, both at the top of the file. A
    /// `define` inside a condition or a function may serve code that runs later, as the
    /// installer does with the database settings.
    WpConstantAfterSettings,
    "wp-constant-after-settings",
    Recommended,
    Warning,
    ["bug"],
    "a WordPress setting is defined after wp-settings.php is loaded, when it no longer has an effect",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("wp-settings.php") {
        return;
    }
    let Some(loaded) = cx
        .nodes_of(INCLUDE_EXPR)
        .filter(|inc| enclosing_function(*inc).is_none())
        .filter(|inc| String::from_utf8_lossy(inc.text()).contains("wp-settings.php"))
        .map(|inc| inc.text_range().end)
        .min()
    else {
        return;
    };
    let found: Vec<_> = defines(cx)
        .into_iter()
        .filter(|d| d.call.node.text_range().start > loaded && d.top_level())
        .filter(|d| CONSTANTS.contains(&d.name.as_str()) && d.name != "ABSPATH")
        .map(|d| (d.call.node, d.name))
        .collect();
    for (node, name) in found {
        cx.report(
            node,
            format!(
                "`{name}` is defined after `wp-settings.php` has loaded WordPress, too late to take effect"
            ),
        )
        .emit();
    }
}
