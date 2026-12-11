//! The rules about request input reaching dangerous calls and about weak settings.

mod common;

use common::example;

#[test]
fn sql_from_request() {
    example(
        "sql-from-request",
        r#"<?php
function find($db, $pdo, $wpdb)
{
    $a = mysqli_query($db, "SELECT * FROM users WHERE id = $_GET[id]"); // want "request input from `$_GET` reaches the SQL query"
    $name = $_POST['name'];
    $sql = 'SELECT * FROM users WHERE name = \'' . $name . '\'';
    $b = $pdo->query($sql); // want "request input from `$_POST` reaches the SQL query"
    $c = $wpdb->get_results($wpdb->prepare('SELECT * FROM t WHERE id = %d', $_GET['id']));
    $id = (int) $_GET['id'];
    $d = $pdo->query("SELECT * FROM t WHERE id = $id");
    $e = $pdo->query('SELECT 1');
    return [$a, $b, $c, $d, $e];
}

function remote($host, $pdo, $handle)
{
    $ssh = new \phpseclib3\Net\SSH2($host);
    $ssh->exec('deploy ' . $_GET['branch']);
    $pdo->exec('DELETE FROM t WHERE id = ' . $_GET['id']); // want "request input from `$_GET` reaches the SQL query"
    $handle->exec("UPDATE t SET a = '{$_GET['a']}'"); // want "request input from `$_GET` reaches the SQL query"
    $sql = 'DELETE FROM t WHERE id = ' . $_GET['id'];
    return $handle->exec($sql); // want "request input from `$_GET` reaches the SQL query"
}

function framework($request, $db)
{
    return $db->whereRaw('name = ' . $request->input('name')); // want "request input from `$request->input('name')` reaches the SQL query"
}
"#,
    );
}

#[test]
fn sql_from_request_in_controllers() {
    example(
        "sql-from-request",
        r#"<?php
class Controller
{
    public function laravel()
    {
        $this->pdo->query('SELECT ' . $this->request->input('g')); // want "request input from `$this->request->input('g')` reaches the SQL query"
        $this->pdo->query('SELECT ' . $this->request->query->get('g')); // want "request input from `$this->request->query->get('g')` reaches the SQL query"
    }

    public function codeigniter()
    {
        $this->pdo->query('SELECT ' . $this->request->getGet('g')); // want "request input from `$this->request->getGet('g')` reaches the SQL query"
        $this->pdo->query('SELECT ' . $this->request->getPost('g')); // want "request input from `$this->request->getPost('g')` reaches the SQL query"
        $this->pdo->query('SELECT ' . $this->request->getVar('g')); // want "request input from `$this->request->getVar('g')` reaches the SQL query"
        $json = $this->request->getJSON(true);
        $this->pdo->query('SELECT ' . $json['g']); // want "request input from `$this->request->getJSON(true)` reaches the SQL query"
        $this->pdo->query('SELECT ' . service('request')->getGet('g')); // want "request input from `service('request')->getGet('g')` reaches the SQL query"
    }

    public function cakephp()
    {
        $this->pdo->query('SELECT ' . $this->request->getQuery('g')); // want "request input from `$this->request->getQuery('g')` reaches the SQL query"
        $this->pdo->query('SELECT ' . $this->request->getData('g')); // want "request input from `$this->request->getData('g')` reaches the SQL query"
        $this->pdo->query('SELECT ' . $this->getRequest()->getParam('g')); // want "request input from `$this->getRequest()->getParam('g')` reaches the SQL query"
    }

    public function yii()
    {
        $this->pdo->query('SELECT ' . \Yii::$app->request->get('g')); // want "request input from `\Yii::$app->request->get('g')` reaches the SQL query"
        $this->pdo->query('SELECT ' . Yii::$app->request->post('g')); // want "request input from `Yii::$app->request->post('g')` reaches the SQL query"
        $this->pdo->query('SELECT ' . Yii::$app->getRequest()->getBodyParam('g')); // want "request input from `Yii::$app->getRequest()->getBodyParam('g')` reaches the SQL query"
    }

    public function notInput()
    {
        $this->pdo->query('SELECT ' . $this->request->getMethod());
        $this->pdo->query('SELECT ' . $this->requests->get('g'));
        $this->pdo->query('SELECT ' . $this->cache->get('g'));
        $this->pdo->query('SELECT ' . $this->other->request->get('g'));
        $this->pdo->query('SELECT ' . Yii::$app->cache->get('g'));
    }
}
"#,
    );
}

#[test]
fn sql_from_request_after_checks() {
    example(
        "sql-from-request",
        r#"<?php
function checked($db, $wpdb)
{
    $prefix = $_POST['prefix'];
    if (preg_match('|[^a-z0-9_]|i', $prefix)) {
        die('bad prefix');
    }
    $db->query("SELECT * FROM {$prefix}posts");
    $id = $_GET['id'];
    if (!is_numeric($id)) {
        return null;
    }
    $db->query("DELETE FROM t WHERE id = $id");
    $sort = $_GET['sort'];
    if (in_array($sort, ['name', 'date'], true)) {
        $db->query("SELECT * FROM t ORDER BY $sort");
    }
    $db->query("SELECT * FROM t ORDER BY $sort"); // want "request input from `$_GET` reaches the SQL query"
    $db->query(sprintf('SELECT * FROM t WHERE id = %d LIMIT %d', $_GET['id'], $_GET['n']));
    $db->query(sprintf('SELECT * FROM %s WHERE id = %d', $_GET['table'], 1)); // want "request input from `$_GET` reaches the SQL query"
    $mode = $_GET['mode'];
    if ('fast' === $mode) {
        $db->query("SELECT $mode");
    }
    $key = $_GET['key'];
    if (!isset($allowed[$key])) {
        return null;
    }
    return $db->query("SELECT $key");
}
"#,
    );
}

#[test]
fn command_from_request() {
    example(
        "command-from-request",
        r#"<?php
function convert()
{
    system('convert ' . $_GET['file']); // want "request input from `$_GET` reaches the shell command"
    $out = `ls {$_POST['dir']}`; // want "request input from `$_POST` reaches the shell command"
    exec('convert ' . escapeshellarg($_GET['file']));
    return $out;
}
"#,
    );
}

#[test]
fn code_from_request() {
    example(
        "code-from-request",
        r#"<?php
function run()
{
    eval($_POST['code']); // want "request input from `$_POST` reaches the code to run"
    $action = $_GET['action'];
    call_user_func($action); // want "request input from `$_GET` reaches the code to run"
    $_REQUEST['f'](); // want "request input from `$_REQUEST` reaches the code to run"
    $allowed = ['a' => 'list_items'];
    call_user_func($allowed['a']);
}
"#,
    );
}

#[test]
fn include_from_request() {
    example(
        "include-from-request",
        r#"<?php
$page = $_GET['page'];
include $page . '.php'; // want "request input from `$_GET` reaches the included file"
require __DIR__ . '/config.php';
include_once basename($_GET['page']) . '.php';
"#,
    );
}

#[test]
fn unserialize_from_request() {
    example(
        "unserialize-from-request",
        r#"<?php
function cart()
{
    $items = unserialize($_COOKIE['cart']); // want "request input from `$_COOKIE` reaches the unserialized data"
    $saved = unserialize(file_get_contents('cache.dat'));
    $plain = unserialize(base64_decode($_COOKIE['queue']), ['allowed_classes' => false]);
    $listed = unserialize($_COOKIE['cart'], ['allowed_classes' => [Cart::class]]);
    $open = unserialize($_COOKIE['cart'], ['allowed_classes' => true]); // want "request input from `$_COOKIE` reaches the unserialized data"
    return [$items, $saved, $plain, $listed, $open];
}
"#,
    );
}

/// Data whose `hash_hmac` signature matched the one the request sent was signed with the
/// key, in each form of the check; a hash of other data, or a check that does not leave,
/// verifies nothing.
#[test]
fn unserialize_after_a_signature_check() {
    example(
        "unserialize-from-request",
        r#"<?php
const KEY = 'k';
function resume($request)
{
    $payload = (string) $request->input('state');
    if (!hash_equals(hash_hmac('sha256', $payload, config('app.key')), (string) $request->input('mac'))) {
        abort(403);
    }
    return unserialize($payload);
}
function thrown()
{
    $blob = base64_decode($_POST['state']);
    $expected = hash_hmac('sha256', $blob, KEY);
    if (!hash_equals($expected, $_POST['sig'])) {
        throw new RuntimeException('bad signature');
    }
    return unserialize($blob);
}
function positive()
{
    $blob = $_COOKIE['state'];
    if (hash_equals(hash_hmac('sha256', $blob, KEY), $_COOKIE['sig'])) {
        return unserialize($blob);
    }
    return null;
}
function compared()
{
    $blob = $_COOKIE['state'];
    if (hash_hmac('sha256', $blob, KEY) !== $_COOKIE['sig']) {
        exit;
    }
    return unserialize($blob);
}
function other_data()
{
    $blob = $_COOKIE['state'];
    if (!hash_equals(hash_hmac('sha256', $_COOKIE['id'], KEY), $_COOKIE['sig'])) {
        exit;
    }
    return unserialize($blob); // want "request input from `$_COOKIE` reaches the unserialized data"
}
function not_left()
{
    $blob = $_COOKIE['state'];
    if (!hash_equals(hash_hmac('sha256', $blob, KEY), $_COOKIE['sig'])) {
        error_log('bad signature');
    }
    return unserialize($blob); // want "request input from `$_COOKIE` reaches the unserialized data"
}
"#,
    );
}

#[test]
fn echo_request_input() {
    example(
        "echo-request-input",
        r#"<?php
function greet()
{
    echo 'Hello ' . $_GET['name']; // want "request input from `$_GET` reaches the page"
    echo htmlspecialchars($_GET['name']);
    print $_SERVER['PHP_SELF']; // want "request input from `$_SERVER['PHP_SELF']` reaches the page"
    echo $_SERVER['DOCUMENT_ROOT'];
    $q = $_REQUEST['q'] ?? '';
    echo "You searched for $q"; // want "request input from `$_REQUEST` reaches the page"
    echo intval($_GET['n']);
}
?>
<p><?= $_POST['comment'] ?></p> // want "request input from `$_POST` reaches the page"
"#,
    );
}

#[test]
fn redirect_from_request() {
    example(
        "redirect-from-request",
        r#"<?php
function back()
{
    header('Location: ' . $_GET['next']); // want "request input from `$_GET` reaches the redirect"
    header('Location: /home');
    header('Location: /' . $_GET['path']); // want "request input from `$_GET` reaches the redirect"
    header("Location: http://{$_GET['host']}/"); // want "request input from `$_GET` reaches the redirect"
    header('Location: /profile/' . $_GET['id']);
    header("Location: /search?q={$_GET['q']}");
    header('Location: https://example.com/' . $_GET['page']);
    header('location:' . 'myapp://open/' . $_GET['id']);
    header('Location: ' . shop_domain() . $_SERVER['REQUEST_URI']);
    $to = 'myapp://open/' . $_GET['id'];
    header('Location: ' . $to);
    $back = $_GET['back'];
    header('Location: ' . $back); // want "request input from `$_GET` reaches the redirect"
    exit;
}
"#,
    );
}

#[test]
fn checks_for_emptiness_do_not_clean_input() {
    example(
        "redirect-from-request",
        r#"<?php
if (array_key_exists('redirect', $_GET) && $_GET['redirect'] != "") {
    header('location: ' . $_GET['redirect']); // want "request input from `$_GET` reaches the redirect"
}
if ($_GET['next'] !== '' && $_GET['next'] !== null) {
    header('Location: ' . $_GET['next']); // want "request input from `$_GET` reaches the redirect"
}
$to = $_GET['to'];
if ($to == '' || $to == false) {
    exit;
}
header('Location: ' . $to); // want "request input from `$_GET` reaches the redirect"
$page = $_GET['page'];
if ($page !== 'home') {
    exit;
}
header('Location: /' . $page);
if ($_GET['back'] === 'home') {
    header('Location: /' . $_GET['back']);
}
if ($_GET['back'] != 'home') {
    header('Location: /' . $_GET['back']); // want "request input from `$_GET` reaches the redirect"
}
"#,
    );
    example(
        "echo-request-input",
        r#"<?php
if ($_GET['q'] != NULL) {
    echo 'Hello ' . $_GET['q']; // want "request input from `$_GET` reaches the page"
}
if (ctype_alnum($_GET['q'])) {
    echo 'Hello ' . $_GET['q'];
}
"#,
    );
    example(
        "command-from-request",
        r#"<?php
if ($_GET['c'] !== "") {
    system('ping ' . $_GET['c']); // want "request input from `$_GET` reaches the shell command"
}
if (filter_var($_GET['c'], FILTER_VALIDATE_IP)) {
    system('ping ' . $_GET['c']);
}
"#,
    );
    example(
        "sql-from-request",
        r#"<?php
function find($db)
{
    $id = $_GET['id'];
    if ($id != "") {
        mysqli_query($db, "SELECT * FROM users WHERE id = " . $id); // want "request input from `$_GET` reaches the SQL query"
    }
    if (is_numeric($id)) {
        mysqli_query($db, "SELECT * FROM users WHERE id = " . $id);
    }
    if ($id === '0') {
        mysqli_query($db, "SELECT * FROM users WHERE id = " . $id);
    }
}
"#,
    );
}

#[test]
fn the_temporary_path_of_an_upload_is_not_input() {
    example(
        "path-from-request",
        r#"<?php
function upload()
{
    $logo = $_FILES['logo'];
    if ($logo['error'] == 0 && is_uploaded_file($logo['tmp_name'])) {
        $data = file_get_contents($logo['tmp_name']);
        unlink($_FILES['logo']['tmp_name']);
        file_put_contents('uploads/' . $logo['name'], $data); // want "request input from `$_FILES` reaches the file path or URL"
    }
    return fopen('uploads/' . $_FILES['logo']['full_path'], 'r'); // want "request input from `$_FILES` reaches the file path or URL"
}
"#,
    );
}

#[test]
fn path_from_request() {
    example(
        "path-from-request",
        r#"<?php
function download()
{
    readfile('uploads/' . $_GET['file']); // want "request input from `$_GET` reaches the file path or URL"
    readfile('uploads/' . basename($_GET['file']));
    $ch = curl_init($_POST['url']); // want "request input from `$_POST` reaches the file path or URL"
    return $ch;
}
"#,
    );
}

#[test]
fn regex_from_request() {
    example(
        "regex-from-request",
        r#"<?php
function search($text)
{
    $a = preg_match('/' . $_GET['q'] . '/', $text); // want "request input from `$_GET` reaches the pattern"
    $b = preg_match('/' . preg_quote($_GET['q'], '/') . '/', $text);
    return $a + $b;
}
"#,
    );
}

#[test]
fn variables_from_request() {
    example(
        "variables-from-request",
        r#"<?php
function setup($defaults)
{
    extract($_POST); // want "request input from `$_POST` reaches variable names"
    extract($defaults);
    $$_GET['name'] = 1; // want "request input from `$_GET` reaches variable names"
}
"#,
    );
}

#[test]
fn tls_verification_disabled() {
    example(
        "tls-verification-disabled",
        r#"<?php
function fetch($url)
{
    $ch = curl_init($url);
    curl_setopt($ch, CURLOPT_SSL_VERIFYPEER, false); // want "`CURLOPT_SSL_VERIFYPEER` turns off certificate verification"
    curl_setopt($ch, CURLOPT_SSL_VERIFYHOST, 0); // want "`CURLOPT_SSL_VERIFYHOST` turns off certificate verification"
    curl_setopt($ch, CURLOPT_SSL_VERIFYPEER, true);
    $context = stream_context_create(['ssl' => [
        'verify_peer' => false, // want "`verify_peer` turns off certificate verification"
        'verify_peer_name' => true,
    ]]);
    $client = new Client(['verify' => false]); // want "`verify` turns off certificate verification"
    return [$ch, $context, $client];
}
"#,
    );
}

#[test]
fn weak_password_hash() {
    example(
        "weak-password-hash",
        r#"<?php
function store($password, $file)
{
    $a = md5($password); // want "a password is hashed with md5"
    $b = hash('sha1', $password . 'salt'); // want "a password is hashed with sha1"
    $c = md5_file($file);
    $d = sha1($file);
    $e = password_hash($password, PASSWORD_DEFAULT);
    return [$a, $b, $c, $d, $e];
}
"#,
    );
}

#[test]
fn weak_cipher() {
    example(
        "weak-cipher",
        r#"<?php
function seal($data, $key, $iv)
{
    $a = openssl_encrypt($data, 'des-ede3-cbc', $key, 0, $iv); // want "the cipher `des-ede3-cbc` is weak"
    $b = openssl_encrypt($data, 'aes-128-ecb', $key); // want "the cipher `aes-128-ecb` is weak"
    $c = openssl_encrypt($data, 'aes-256-gcm', $key, 0, $iv, $tag);
    return [$a, $b, $c];
}
"#,
    );
}

#[test]
fn predictable_secret() {
    example(
        "predictable-secret",
        r#"<?php
function tokens($user)
{
    $token = md5(uniqid()); // want "`$token` is made with `uniqid`, which is predictable"
    $user->password = rand(100000, 999999); // want "`password` is made with `rand`, which is predictable"
    $row = ['csrf_token' => mt_rand()]; // want "`csrf_token` is made with `mt_rand`, which is predictable"
    $id = uniqid();
    $safe = bin2hex(random_bytes(16));
    return [$token, $row, $id, $safe];
}
"#,
    );
}

#[test]
fn hardcoded_credential() {
    example(
        "hardcoded-credential",
        r#"<?php
define('DB_PASSWORD', 'Xk9!p2Lq'); // want "`DB_PASSWORD` is set to a literal secret"
$config = [
    'api_key' => 'sk_live_51Hx', // want "`api_key` is set to a literal secret"
    'password' => '',
    'password_field' => 'pass',
];
$password = getenv('APP_PASSWORD');
$db_password = 'hunter22'; // want "`db_password` is set to a literal secret"
$secret = 'changeme';
"#,
    );
}

#[test]
fn translation_files_name_passwords_without_holding_them() {
    use tx0_rule::testing::{Setup, check_example_as};
    let pack = tx0_php_rules::pack_with(Vec::new());
    let rule = common::rule("hardcoded-credential");
    let text = "<?php\nreturn [\n    'password' => 'Lösenord',\n];\n";
    check_example_as(
        &pack,
        rule.as_ref(),
        text,
        &Setup { path: "resources/lang/sv/auth.php", ..Setup::default() },
    );
    let config = "<?php\nreturn [\n    'password' => 'Mail2024x', // want \"`password` is set to a literal secret\"\n];\n";
    check_example_as(&pack, rule.as_ref(), config, &Setup { path: "config/mail.php", ..Setup::default() });
}

#[test]
fn xml_external_entities() {
    example(
        "xml-external-entities",
        r#"<?php
function parse($xml)
{
    $doc = new DOMDocument();
    $doc->loadXML($xml, LIBXML_NOENT | LIBXML_DTDLOAD); // want "`LIBXML_NOENT` substitutes external entities"
    libxml_disable_entity_loader(false); // want "this turns the loading of external entities on"
    return simplexml_load_string($xml);
}
"#,
    );
}

#[test]
fn world_writable_permission() {
    example(
        "world-writable-permission",
        r#"<?php
function prepare($file)
{
    chmod($file, 0777); // want "`chmod` sets the mode 777, which every user can write"
    umask(0); // want "this `umask` lets new files be written by every user"
    chmod($file, 0644);
    umask(022);
}
"#,
    );
}

#[test]
fn debug_output() {
    example(
        "debug-output",
        r#"<?php
function show($user)
{
    var_dump($user); // want "`var_dump` prints debugging output"
    print_r($user); // want "`print_r` prints debugging output"
    $text = print_r($user, true);
    phpinfo(); // want "`phpinfo` prints debugging output"
    return $text;
}
"#,
    );
}

#[test]
fn errors_displayed() {
    example(
        "errors-displayed",
        r#"<?php
ini_set('display_errors', '1'); // want "error messages are printed into the page"
ini_set('display_errors', '0');
ini_set('log_errors', '1');
"#,
    );
}

#[test]
fn any_origin_allowed() {
    example(
        "any-origin-allowed",
        r#"<?php
header('Access-Control-Allow-Origin: *'); // want "every origin may read this response"
header('Access-Control-Allow-Origin: https://example.com');
"#,
    );
}

#[test]
fn eval_call() {
    example(
        "eval-call",
        r#"<?php
function run($code)
{
    eval($code); // want "a string built at run time is run as PHP code"
    eval('return 1;');
}
"#,
    );
}

#[test]
fn cookie_without_protection() {
    example(
        "cookie-without-protection",
        r#"<?php
setcookie('session', $id); // want "this cookie is set without both `secure` and `httponly`"
setcookie('session', $id, ['secure' => true, 'httponly' => true, 'samesite' => 'Lax']);
setcookie('session', $id, 0, '/', '', true, true);
setcookie('theme', 'dark', ['expires' => 0]); // want "this cookie is set without both `secure` and `httponly`"
"#,
    );
}
