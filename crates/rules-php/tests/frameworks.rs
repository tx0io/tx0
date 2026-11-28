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
function search($query, $name, $limit)
{
    $query->whereRaw("name = '$name'"); // want "this value is pasted into a raw query fragment"
    $query->whereRaw('name = ?', [$name]);
    $query->orderByRaw('score * ' . (int) $limit);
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
