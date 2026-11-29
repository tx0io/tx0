//! The rules about request input reaching more kinds of dangerous calls.

mod common;

use common::{example, project_example};

#[test]
fn ldap_filter_from_request() {
    project_example(
        "ldap-filter-from-request",
        &[(
            "ldap.php",
            r#"<?php
function find($conn)
{
    $user = $_GET['user'];
    $a = ldap_search($conn, 'dc=example', "(uid=$user)"); // want "input reaches an LDAP filter through `ldap_search`"
    $b = ldap_search($conn, 'dc=example', '(uid=' . ldap_escape($user, '', LDAP_ESCAPE_FILTER) . ')');
    return [$a, $b];
}
"#,
        )],
    );
}

#[test]
fn xpath_from_request() {
    project_example(
        "xpath-from-request",
        &[(
            "xpath.php",
            r#"<?php
function find($doc)
{
    $xpath = new DOMXPath($doc);
    $a = $xpath->query("//user[name='" . $_GET['name'] . "']"); // want "input reaches an XPath expression through `domxpath.query`"
    $b = $xpath->query('//user');
    return [$a, $b];
}
"#,
        )],
    );
}

#[test]
fn mail_header_from_request() {
    example(
        "mail-header-from-request",
        r#"<?php
mail('a@example.com', 'Hi', 'Body', 'From: ' . $_POST['email']); // want "request input from `$_POST` reaches the mail headers"
mail($_POST['to'], 'Hi', 'Body', 'From: site@example.com');
"#,
    );
}

#[test]
fn fetch_url_from_request() {
    example(
        "fetch-url-from-request",
        r#"<?php
function fetch($ch)
{
    curl_setopt($ch, CURLOPT_URL, $_GET['url']); // want "request input from `$_GET` reaches the URL the server fetches"
    curl_setopt($ch, CURLOPT_TIMEOUT, $_GET['t']);
    $a = wp_remote_get($_POST['feed']); // want "request input from `$_POST` reaches the URL the server fetches"
    $b = wp_safe_remote_get($_POST['feed']);
    return [$a, $b];
}
"#,
    );
}

#[test]
fn upload_client_name() {
    example(
        "upload-client-name",
        r#"<?php
function store()
{
    move_uploaded_file($_FILES['f']['tmp_name'], 'uploads/' . $_FILES['f']['name']); // want "the stored file keeps the name the client sent"
    $name = $_FILES['f']['name'];
    move_uploaded_file($_FILES['f']['tmp_name'], "uploads/$name"); // want "the stored file keeps the name the client sent"
    move_uploaded_file($_FILES['f']['tmp_name'], 'uploads/' . bin2hex(random_bytes(8)) . '.png');
}
"#,
    );
}

#[test]
fn log_from_request() {
    example(
        "log-from-request",
        r#"<?php
function login($logger)
{
    error_log('login failed for ' . $_POST['user']); // want "request input from `$_POST` reaches the log"
    $logger->warning('login failed for ' . $_POST['user']); // want "request input from `$_POST` reaches the log"
    $logger->warning('login failed', ['user' => $_POST['user']]);
}
"#,
    );
}

#[test]
fn session_id_from_request() {
    example(
        "session-id-from-request",
        r#"<?php
session_id($_GET['sid']); // want "request input from `$_GET` reaches the session id"
session_start();
$id = session_id();
"#,
    );
}

#[test]
fn class_from_request() {
    example(
        "class-from-request",
        r#"<?php
function make()
{
    $type = $_GET['type'];
    $a = new $type(); // want "request input from `$_GET` reaches the class name"
    $b = $type::create(); // want "request input from `$_GET` reaches the class name"
    $map = ['csv' => CsvExport::class];
    $class = $map['csv'];
    $c = new $class();
    return [$a, $b, $c];
}
"#,
    );
}

#[test]
fn method_from_request() {
    example(
        "method-from-request",
        r#"<?php
function dispatch($controller)
{
    $action = $_GET['action'];
    $controller->$action(); // want "request input from `$_GET` reaches the method name"
    if (in_array($action, ['list', 'show'], true)) {
        $controller->$action();
    }
}
"#,
    );
}

#[test]
fn mass_assignment_from_request() {
    example(
        "mass-assignment-from-request",
        r#"<?php
function store($request, $post)
{
    $user = User::create($request->all()); // want "`create` receives every field of the request"
    $post->update($_POST); // want "`update` receives every field of the request"
    $post->update($request->validated());
    $post->fill($request->only(['title', 'body']));
    return $user;
}
"#,
    );
}

#[test]
fn column_name_from_request() {
    example(
        "column-name-from-request",
        r#"<?php
function index($request, $query)
{
    $a = $query->orderBy($request->input('sort')); // want "request input from `$request->input('sort')` reaches a column name in the query"
    $b = $query->orderBy('created_at', $request->input('dir'));
    $sort = $request->input('sort');
    if (in_array($sort, ['name', 'date'], true)) {
        $query->orderBy($sort);
    }
    return [$a, $b];
}
"#,
    );
}

#[test]
fn option_name_from_request() {
    example(
        "option-name-from-request",
        r#"<?php
update_option($_POST['name'], $_POST['value']); // want "request input from `$_POST` reaches the name of the setting"
update_option('my_plugin_color', sanitize_text_field($_POST['color']));
update_user_meta($user_id, $_POST['key'], 1); // want "request input from `$_POST` reaches the name of the setting"
"#,
    );
}

#[test]
fn response_from_request() {
    example(
        "response-from-request",
        r#"<?php
function hello($request)
{
    $a = new Response('Hello ' . $request->get('name')); // want "request input from `$request->get('name')` reaches the response body"
    $b = new Response('Hello ' . htmlspecialchars($request->get('name')));
    $c = new JsonResponse(['name' => $request->get('name')]);
    return [$a, $b, $c];
}
"#,
    );
}

#[test]
fn setting_from_request() {
    example(
        "setting-from-request",
        r#"<?php
ini_set($_GET['key'], '1'); // want "request input from `$_GET` reaches the setting"
putenv('LANG=' . $_POST['lang']); // want "request input from `$_POST` reaches the setting"
ini_set('memory_limit', '256M');
"#,
    );
}
