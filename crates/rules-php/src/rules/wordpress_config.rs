//! What the rules about `wp-config.php` share: the constants `WordPress` reads from it and
//! the `define` calls of a file.

use tx0_php::kind::{EXPR_STMT, SOURCE_FILE};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, calls, string_value};

/// The constants that `WordPress` core reads, which a site sets in `wp-config.php`.
pub(crate) const CONSTANTS: &[&str] = &[
    "ABSPATH",
    "ADMIN_COOKIE_PATH",
    "ALLOW_UNFILTERED_UPLOADS",
    "ALTERNATE_WP_CRON",
    "AUTH_KEY",
    "AUTH_SALT",
    "AUTOMATIC_UPDATER_DISABLED",
    "AUTOSAVE_INTERVAL",
    "BLOG_ID_CURRENT_SITE",
    "COMPRESS_CSS",
    "COMPRESS_SCRIPTS",
    "CONCATENATE_SCRIPTS",
    "COOKIEHASH",
    "COOKIEPATH",
    "COOKIE_DOMAIN",
    "CORE_UPGRADE_SKIP_NEW_BUNDLED",
    "CUSTOM_USER_META_TABLE",
    "CUSTOM_USER_TABLE",
    "DB_CHARSET",
    "DB_COLLATE",
    "DB_HOST",
    "DB_NAME",
    "DB_PASSWORD",
    "DB_USER",
    "DISABLE_WP_CRON",
    "DISALLOW_FILE_EDIT",
    "DISALLOW_FILE_MODS",
    "DISALLOW_UNFILTERED_HTML",
    "DOMAIN_CURRENT_SITE",
    "DO_NOT_UPGRADE_GLOBAL_TABLES",
    "EMPTY_TRASH_DAYS",
    "ENFORCE_GZIP",
    "FORCE_SSL_ADMIN",
    "FS_CHMOD_DIR",
    "FS_CHMOD_FILE",
    "FS_METHOD",
    "FTP_BASE",
    "FTP_CONTENT_DIR",
    "FTP_HOST",
    "FTP_PASS",
    "FTP_PLUGIN_DIR",
    "FTP_PRIKEY",
    "FTP_PUBKEY",
    "FTP_SSL",
    "FTP_USER",
    "IMAGE_EDIT_OVERWRITE",
    "LOGGED_IN_KEY",
    "LOGGED_IN_SALT",
    "MEDIA_TRASH",
    "MULTISITE",
    "NOBLOGREDIRECT",
    "NONCE_KEY",
    "NONCE_SALT",
    "PATH_CURRENT_SITE",
    "PLUGINS_COOKIE_PATH",
    "RECOVERY_MODE_EMAIL",
    "SAVEQUERIES",
    "SCRIPT_DEBUG",
    "SECURE_AUTH_KEY",
    "SECURE_AUTH_SALT",
    "SITECOOKIEPATH",
    "SITE_ID_CURRENT_SITE",
    "SUBDOMAIN_INSTALL",
    "UPLOADS",
    "WPLANG",
    "WP_ACCESSIBLE_HOSTS",
    "WP_ALLOW_MULTISITE",
    "WP_ALLOW_REPAIR",
    "WP_AUTO_UPDATE_CORE",
    "WP_CACHE",
    "WP_CONTENT_DIR",
    "WP_CONTENT_URL",
    "WP_CRON_LOCK_TIMEOUT",
    "WP_DEBUG",
    "WP_DEBUG_DISPLAY",
    "WP_DEBUG_LOG",
    "WP_DEFAULT_THEME",
    "WP_DEVELOPMENT_MODE",
    "WP_DISABLE_FATAL_ERROR_HANDLER",
    "WP_ENVIRONMENT_TYPE",
    "WP_HOME",
    "WP_HTTP_BLOCK_EXTERNAL",
    "WP_LANG_DIR",
    "WP_MAX_MEMORY_LIMIT",
    "WP_MEMORY_LIMIT",
    "WP_PLUGIN_DIR",
    "WP_PLUGIN_URL",
    "WP_POST_REVISIONS",
    "WP_PROXY_BYPASS_HOSTS",
    "WP_PROXY_HOST",
    "WP_PROXY_PASSWORD",
    "WP_PROXY_PORT",
    "WP_PROXY_USERNAME",
    "WP_SITEURL",
    "WP_TEMP_DIR",
];

/// The keys and salts that sign the cookies and nonces of a site.
pub(crate) const SECRETS: &[&str] = &[
    "AUTH_KEY",
    "SECURE_AUTH_KEY",
    "LOGGED_IN_KEY",
    "NONCE_KEY",
    "AUTH_SALT",
    "SECURE_AUTH_SALT",
    "LOGGED_IN_SALT",
    "NONCE_SALT",
];

/// A `define` call with a literal name.
pub(crate) struct Define<'a> {
    pub(crate) call: Call<'a>,
    /// The name of the constant, as written.
    pub(crate) name: String,
}

impl<'a> Define<'a> {
    /// The value given to the constant.
    pub(crate) fn value(&self) -> Option<SyntaxNode<'a>> {
        self.call.arg(1)
    }

    /// Whether the `define` is a statement of its own at the top of the file, as the
    /// settings of `wp-config.php` are, rather than inside a condition, a loop or a
    /// function, where it sets a default or reacts to a case.
    pub(crate) fn top_level(&self) -> bool {
        self.call
            .node
            .parent()
            .filter(|p| p.kind() == EXPR_STMT)
            .and_then(SyntaxNode::parent)
            .is_some_and(|p| p.kind() == SOURCE_FILE)
    }
}

/// The `define` calls of the file that name their constant with a literal.
pub(crate) fn defines<'a>(cx: &Context<'a>) -> Vec<Define<'a>> {
    if !cx.text_has("define") {
        return Vec::new();
    }
    calls(cx)
        .filter(|c| c.name() == "define")
        .filter_map(|call| {
            let name = string_value(call.arg(0)?)?;
            Some(Define { call, name })
        })
        .collect()
}
