//! The rules about misuse of `WordPress`, Laravel and Symfony APIs.

mod common;

use common::example;
use tx0_php_rules::pack_with;
use tx0_rule::testing::run;

#[test]
fn env_outside_config() {
    let pack = pack_with(Vec::new());
    let rule = common::rule("env-outside-config");
    let text = "<?php\nnamespace App\\Services;\n\nclass Mailer\n{\n    public function host()\n    {\n        return env('MAIL_HOST');\n    }\n}\n";
    assert_eq!(run(&pack, rule.as_ref(), text).findings.len(), 1);
    example(
        "env-outside-config",
        r#"<?php
namespace App\Services;

class Mailer
{
    public function host()
    {
        return env('MAIL_HOST'); // want "`env()` returns `null` here once the configuration is cached"
    }
}
"#,
    );
}

#[test]
fn model_unguarded() {
    example(
        "model-unguarded",
        r#"<?php
class Post extends Model
{
    protected $guarded = []; // want "every attribute of the model can be mass assigned"
}

class Comment extends Model
{
    protected $fillable = ['body'];
}

Model::unguard(); // want "every attribute of the model can be mass assigned"
"#,
    );
}

#[test]
fn prepare_without_placeholders() {
    example(
        "prepare-without-placeholders",
        r#"<?php
function find($wpdb, $id)
{
    $a = $wpdb->prepare("SELECT * FROM t WHERE id = $id"); // want "`prepare` has no values to put into the query"
    $b = $wpdb->prepare('SELECT * FROM t WHERE id = %d', $id);
    return [$a, $b];
}
"#,
    );
}

#[test]
fn rest_route_without_permission() {
    example(
        "rest-route-without-permission",
        r#"<?php
register_rest_route('shop/v1', '/orders', [ // want "this REST route has no `permission_callback`"
    'methods' => 'GET',
    'callback' => 'list_orders',
]);
register_rest_route('shop/v1', '/status', [
    'methods' => 'GET',
    'callback' => 'status',
    'permission_callback' => '__return_true',
]);
register_rest_route('shop/v1', '/items', [
    ['methods' => 'GET', 'callback' => 'items', 'permission_callback' => 'can_read'],
    ['methods' => 'POST', 'callback' => 'add', 'permission_callback' => 'can_edit'],
]);
"#,
    );
}

#[test]
fn main_query_replaced() {
    example(
        "main-query-replaced",
        r#"<?php
query_posts('cat=3'); // want "`query_posts` replaces the main query after it ran"
$q = new WP_Query(['cat' => 3]);
"#,
    );
}

#[test]
fn unbounded_posts_query() {
    example(
        "unbounded-posts-query",
        r#"<?php
$all = new WP_Query([
    'post_type' => 'product',
    'posts_per_page' => -1, // want "this query loads all matching posts"
]);
$page = new WP_Query(['posts_per_page' => 20]);
"#,
    );
}

#[test]
fn redirect_without_exit() {
    example(
        "redirect-without-exit",
        r#"<?php
function guard($user)
{
    if (!$user) {
        wp_redirect('/login'); // want "the script goes on after this redirect"
    }
    if (!$user->can('edit')) {
        wp_safe_redirect('/denied');
        exit;
    }
    header('Location: /home'); // want "the script goes on after this redirect"
    echo 'done';
}
"#,
    );
}

#[test]
fn all_proxies_trusted() {
    example(
        "all-proxies-trusted",
        r#"<?php
Request::setTrustedProxies(['0.0.0.0/0'], Request::HEADER_X_FORWARDED_FOR); // want "every address is trusted as a proxy"
Request::setTrustedProxies(['10.0.0.0/8'], Request::HEADER_X_FORWARDED_FOR);
"#,
    );
}

#[test]
fn raw_query_fragment_concatenation() {
    example(
        "raw-query-fragment-concatenation",
        r#"<?php
function search($query, $name, $limit, $order, $alias, $a, $b)
{
    $query->whereRaw("name = '$name'"); // want "this value is pasted into a raw query fragment"
    $query->whereRaw('name = ?', [$name]);
    $query->orderByRaw('score * ' . (int) $limit);
    $query->whereRaw("($order > ? OR ($order = ? AND id > ?))", [$a, $a, $b]);
    $query->selectRaw("count(*) as $alias");
    $query->whereRaw("$order > $name", [$a]); // want "this value is pasted into a raw query fragment"
    Mail::raw("Your login code is $name", fn ($m) => $m->to($a));
    return DB::raw('price * ' . $limit); // want "this value is pasted into a raw query fragment"
}
"#,
    );
}

#[test]
fn ajax_handler_without_nonce() {
    example(
        "ajax-handler-without-nonce",
        r#"<?php
add_action('wp_ajax_save_settings', 'save_settings'); // want "the handler `save_settings` never checks a nonce"
add_action('wp_ajax_load_settings', 'load_settings');
add_action('wp_ajax_nopriv_ping', 'ping');

function save_settings()
{
    if (!current_user_can('manage_options')) {
        wp_die();
    }
    update_option('color', sanitize_text_field($_POST['color']));
}

function load_settings()
{
    check_ajax_referer('settings');
    wp_send_json(get_option('color'));
}

function ping()
{
    wp_send_json('pong');
}
"#,
    );
}

#[test]
fn ajax_handler_without_capability() {
    example(
        "ajax-handler-without-capability",
        r#"<?php
add_action('wp_ajax_delete_item', 'delete_item'); // want "the handler `delete_item` never checks the user's capabilities"
add_action('wp_ajax_edit_item', 'edit_item');

function delete_item()
{
    check_ajax_referer('items');
    wp_delete_post((int) $_POST['id']);
}

function edit_item()
{
    check_ajax_referer('items');
    if (!current_user_can('edit_posts')) {
        wp_die();
    }
}
"#,
    );
}

#[test]
fn wp_repair_enabled() {
    example(
        "wp-repair-enabled",
        r#"<?php
define('WP_ALLOW_REPAIR', true); // want "repair page is open to everyone"
define('WP_ALLOW_REPAIR', false);
define('WP_ALLOW_REPAIR', getenv('WP_ALLOW_REPAIR'));
$config->define('WP_ALLOW_REPAIR', true);
"#,
    );
}

#[test]
fn wp_unfiltered_uploads() {
    example(
        "wp-unfiltered-uploads",
        r#"<?php
define('ALLOW_UNFILTERED_UPLOADS', true); // want "uploads of any file type"
define('ALLOW_UNFILTERED_UPLOADS', false);
define('ALLOW_UNFILTERED_HTML', true);
"#,
    );
}

#[test]
fn wp_hardening_disabled() {
    example(
        "wp-hardening-disabled",
        r#"<?php
define('DISALLOW_FILE_EDIT', false); // want "`DISALLOW_FILE_EDIT` is false, so the theme and plugin editors stay on"
define('FORCE_SSL_ADMIN', false); // want "plain HTTP"
define('DISALLOW_FILE_EDIT', true);
define('DISALLOW_FILE_MODS', true);
define('DISALLOW_UNFILTERED_HTML', $is_single_admin);
define('WP_DEBUG', false);
if (!defined('FORCE_SSL_ADMIN')) {
    define('FORCE_SSL_ADMIN', false);
}
"#,
    );
}

#[test]
fn wp_auto_update_disabled() {
    example(
        "wp-auto-update-disabled",
        r#"<?php
define('AUTOMATIC_UPDATER_DISABLED', true); // want "`AUTOMATIC_UPDATER_DISABLED` turns off automatic updates"
define('WP_AUTO_UPDATE_CORE', false); // want "`WP_AUTO_UPDATE_CORE` turns off automatic updates"
define('WP_AUTO_UPDATE_CORE', 'minor');
define('WP_AUTO_UPDATE_CORE', true);
define('AUTOMATIC_UPDATER_DISABLED', false);
"#,
    );
}

#[test]
fn wp_weak_secret_key() {
    example(
        "wp-weak-secret-key",
        r#"<?php
define('AUTH_KEY', 'put your unique phrase here'); // want "`AUTH_KEY` still has the text of the sample configuration"
define('NONCE_SALT', ''); // want "`NONCE_SALT` is empty"
define('LOGGED_IN_KEY', 'changeme'); // want "`LOGGED_IN_KEY` is too short"
define('SECURE_AUTH_KEY', 'n#5W]x~4@?Kz0+L$wq|Yp7^aM2!dC9&bR6*eT3%gU8(hJ1)iO_vF<sE>yN/kG.lH');
define('AUTH_SALT', getenv('AUTH_SALT'));
define('MY_PLUGIN_KEY', 'x');
"#,
    );
    let pack = pack_with(Vec::new());
    let rule = common::rule("wp-weak-secret-key");
    let text = "<?php\ndefine('AUTH_KEY', 'put your unique phrase here');\n";
    let setup = tx0_rule::testing::Setup { path: "wp-config-sample.php", ..Default::default() };
    assert!(tx0_rule::testing::run_as(&pack, rule.as_ref(), text, &setup).findings.is_empty());
}

#[test]
fn wp_constant_after_settings() {
    example(
        "wp-constant-after-settings",
        r#"<?php
define('WP_DEBUG', false);
if (!defined('ABSPATH')) {
    define('ABSPATH', __DIR__ . '/');
}
require_once ABSPATH . 'wp-settings.php';
define('WP_MEMORY_LIMIT', '256M'); // want "`WP_MEMORY_LIMIT` is defined after `wp-settings.php`"
define('MY_PLUGIN_FLAG', true);
function later() {
    define('WP_CACHE', true);
}
switch ($step) {
    case 2:
        define('DB_NAME', $name);
        break;
}
"#,
    );
}

#[test]
fn wp_misspelled_constant() {
    example(
        "wp-misspelled-constant",
        r#"<?php
define('DB_NAME', 'site');
define('WP_DEBUG_LOGS', true); // want "WordPress does not read `WP_DEBUG_LOGS`; the setting is `WP_DEBUG_LOG`"
define('wp_debug', true); // want "the setting is `WP_DEBUG`"
define('WP_DEBUG_LOG', true);
define('WP_REDIS_HOST', '127.0.0.1');
define('WP_HOMES', 'x');
"#,
    );
}
