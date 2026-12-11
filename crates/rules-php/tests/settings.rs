//! The rules about cryptography, sessions, cookies and settings that weaken security.

mod common;

use common::example;

#[test]
fn session_cookie_flag_disabled() {
    example(
        "session-cookie-flag-disabled",
        r#"<?php
ini_set('session.cookie_httponly', 0); // want "the session cookie is set without `httponly`"
ini_set('session.cookie_secure', '1');
session_set_cookie_params(['lifetime' => 0, 'secure' => false]); // want "the session cookie is set without `secure`"
session_set_cookie_params(['secure' => true, 'httponly' => true]);
"#,
    );
}

#[test]
fn session_id_in_url() {
    example(
        "session-id-in-url",
        r#"<?php
ini_set('session.use_trans_sid', 1); // want "`session.use_trans_sid` lets session ids travel in URLs"
ini_set('session.use_only_cookies', '0'); // want "`session.use_only_cookies` lets session ids travel in URLs"
ini_set('session.use_only_cookies', 1);
"#,
    );
}

#[test]
fn remote_include_enabled() {
    example(
        "remote-include-enabled",
        r#"<?php
ini_set('allow_url_include', '1'); // want "`allow_url_include` lets `include` run code from URLs"
ini_set('allow_url_include', '0');
"#,
    );
}

#[test]
fn errors_silenced_globally() {
    example(
        "errors-silenced-globally",
        r#"<?php
error_reporting(0); // want "errors are no longer reported or logged"
ini_set('log_errors', 'off'); // want "errors are no longer reported or logged"
error_reporting(E_ALL);
ini_set('display_errors', '0');
"#,
    );
}

#[test]
fn weak_hash_function() {
    example(
        "weak-hash-function",
        r#"<?php
$a = md5($data); // want "`md5` is broken for security purposes"
$b = hash('sha1', $data); // want "`sha1` is broken for security purposes"
$c = hash('sha256', $data);
"#,
    );
}

#[test]
fn static_initialization_vector() {
    example(
        "static-initialization-vector",
        r#"<?php
$a = openssl_encrypt($data, 'aes-256-cbc', $key, 0, '1234567890123456'); // want "the initialization vector is the same for every message"
$b = openssl_encrypt($data, 'aes-256-cbc', $key, 0, str_repeat("\0", 16)); // want "the initialization vector is the same for every message"
$iv = random_bytes(openssl_cipher_iv_length('aes-256-cbc'));
$c = openssl_encrypt($data, 'aes-256-cbc', $key, 0, $iv);
"#,
    );
}

#[test]
fn hardcoded_encryption_key() {
    example(
        "hardcoded-encryption-key",
        r#"<?php
$a = openssl_encrypt($data, 'aes-256-gcm', 'my-secret-key', 0, $iv, $tag); // want "the key is written in the code"
$b = openssl_encrypt($data, 'aes-256-gcm', getenv('APP_KEY'), 0, $iv, $tag);
$c = hash_hmac('sha256', $data, 'domain-label');
"#,
    );
}

#[test]
fn weak_rsa_key() {
    example(
        "weak-rsa-key",
        r#"<?php
$a = openssl_pkey_new(['private_key_bits' => 1024]); // want "a 1024-bit key is too short"
$b = openssl_pkey_new(['private_key_bits' => 4096]);
"#,
    );
}

#[test]
fn rsa_without_oaep() {
    example(
        "rsa-without-oaep",
        r#"<?php
openssl_public_encrypt($data, $out, $key); // want "`openssl_public_encrypt` uses a padding open to oracle attacks"
openssl_public_encrypt($data, $out, $key, OPENSSL_PKCS1_PADDING); // want "`openssl_public_encrypt` uses a padding open to oracle attacks"
openssl_public_encrypt($data, $out, $key, OPENSSL_PKCS1_OAEP_PADDING);
"#,
    );
}

#[test]
fn weak_tls_version() {
    example(
        "weak-tls-version",
        r#"<?php
curl_setopt($ch, CURLOPT_SSLVERSION, CURL_SSLVERSION_TLSv1_0); // want "`CURL_SSLVERSION_TLSv1_0` selects an outdated protocol version"
curl_setopt($ch, CURLOPT_SSLVERSION, CURL_SSLVERSION_TLSv1_2);
$ctx = stream_context_create(['ssl' => ['crypto_method' => STREAM_CRYPTO_METHOD_SSLv3_CLIENT]]); // want "`STREAM_CRYPTO_METHOD_SSLv3_CLIENT` selects an outdated protocol version"
"#,
    );
}

#[test]
fn weak_password_cost() {
    example(
        "weak-password-cost",
        r#"<?php
$a = password_hash($p, PASSWORD_BCRYPT, ['cost' => 4]); // want "a bcrypt cost of 4 is too low"
$b = password_hash($p, PASSWORD_BCRYPT, ['cost' => 12]);
$c = hash_pbkdf2('sha256', $p, $salt, 1000); // want "1000 iterations are too few"
$d = hash_pbkdf2('sha256', $p, $salt, 600000);
"#,
    );
}

#[test]
fn cleartext_url_fetch() {
    example(
        "cleartext-url-fetch",
        r#"<?php
$a = file_get_contents('http://api.rates.io/today'); // want "this URL is fetched over plain HTTP"
$b = file_get_contents('https://api.rates.io/today');
$c = file_get_contents('http://localhost:8080/health');
"#,
    );
}

#[test]
fn cleartext_ftp() {
    example(
        "cleartext-ftp",
        r#"<?php
$a = ftp_connect($host); // want "FTP sends the password and data unencrypted"
$b = ftp_ssl_connect($host);
"#,
    );
}

#[test]
fn ldap_anonymous_bind() {
    example(
        "ldap-anonymous-bind",
        r#"<?php
$a = ldap_bind($conn); // want "this LDAP bind has no password"
$b = ldap_bind($conn, $dn, ''); // want "this LDAP bind has no password"
$c = ldap_bind($conn, $dn, $password);
"#,
    );
}

#[test]
fn csrf_protection_disabled() {
    example(
        "csrf-protection-disabled",
        r#"<?php
class TaskType
{
    public function configureOptions($resolver)
    {
        $resolver->setDefaults(['csrf_protection' => false]); // want "CSRF protection is turned off here"
        $resolver->setDefaults(['csrf_protection' => true]);
    }
}
"#,
    );
}

#[test]
fn permissive_umask() {
    example(
        "permissive-umask",
        r#"<?php
umask(0); // want "the mask 000 lets other users write new files"
umask(0022);
"#,
    );
}

#[test]
fn predictable_temp_file() {
    example(
        "predictable-temp-file",
        r#"<?php
file_put_contents('/tmp/report.csv', $data); // want "this name in the shared temporary directory can be guessed"
$path = tempnam(sys_get_temp_dir(), 'report');
file_put_contents($path, $data);
"#,
    );
}

#[test]
fn unrestricted_unserialize() {
    example(
        "unrestricted-unserialize",
        r#"<?php
$a = unserialize($cached); // want "any class named in the data can be created here"
$b = unserialize($cached, ['allowed_classes' => false]);
"#,
    );
}

#[test]
fn dynamic_include() {
    example(
        "dynamic-include",
        r#"<?php
include $page; // want "the included path depends on a variable"
require __DIR__ . '/config.php';
require_once dirname(__DIR__) . '/vendor/autoload.php';
include ABSPATH . WPINC . '/version.php';
require base_path('routes/web.php');
require base_path('routes/' . $name . '.php'); // want "the included path depends on a variable"
"#,
    );
}

#[test]
fn shell_command_call() {
    example(
        "shell-command-call",
        r#"<?php
exec('ls', $out); // want "`exec` runs a shell command"
$files = scandir('.');
"#,
    );
}

#[test]
fn unescaped_shell_argument() {
    example(
        "unescaped-shell-argument",
        r#"<?php
function convert($file, $width)
{
    exec('convert ' . $file . ' out.png'); // want "this value goes into the shell command unescaped"
    exec('convert ' . escapeshellarg($file) . ' -resize ' . (int) $width . ' out.png');
    exec("convert {$file} out.png"); // want "this value goes into the shell command unescaped"
    exec($file);
}
"#,
    );
}

#[test]
fn sql_built_by_concatenation() {
    example(
        "sql-built-by-concatenation",
        r#"<?php
function find($db, $name, $id)
{
    $a = $db->query("SELECT * FROM users WHERE name = '$name'"); // want "this value is pasted into the SQL text"
    $b = $db->query('SELECT * FROM users WHERE id = ' . (int) $id);
    $c = $db->query('SELECT * FROM users WHERE name = ' . $db->quote($name));
    $d = $db->query('SELECT * FROM users WHERE name = ' . $name); // want "this value is pasted into the SQL text"
    return [$a, $b, $c, $d];
}

function wordpress($id, $name)
{
    global $wpdb;
    $wpdb->query($wpdb->prepare("DELETE FROM {$wpdb->posts} WHERE ID = %d", $id));
    $wpdb->get_results("SELECT * FROM {$wpdb->prefix}options WHERE autoload = 'yes'");
    $wpdb->get_results('SELECT * FROM ' . $wpdb->prefix . 'options');
    $wpdb->get_results("SELECT * FROM $wpdb->term_taxonomy WHERE count > 0");
    $wpdb->get_results('SELECT * FROM ' . $wpdb->users . ' WHERE ID > 1');
    $wpdb->get_results('SELECT * FROM ' . _DB_PREFIX_ . 'orders');
    $wpdb->get_results("SELECT * FROM {$this->table} WHERE id = 1");
    $wpdb->get_results("SELECT * FROM {$wpdb->posts} WHERE ID = $id"); // want "this value is pasted into the SQL text"
    $wpdb->get_results("SELECT * FROM t WHERE name = '{$this->name}'"); // want "this value is pasted into the SQL text"
}
"#,
    );
}

#[test]
fn secret_compared_with_equals() {
    example(
        "secret-compared-with-equals",
        r#"<?php
function verify($token, $expected)
{
    if ($token === $_POST['token']) { // want "`token` is compared in time that depends on the input"
        return true;
    }
    if ($token === null || $token === '') {
        return false;
    }
    return hash_equals($expected, $token);
}

function admin($request)
{
    if ($request->header('X-Token') === config('app.admin_token')) { // want "`X-Token` is compared in time that depends on the input"
        return true;
    }
    if ($request->bearerToken() == env('API_KEY')) { // want "`bearerToken` is compared in time that depends on the input"
        return true;
    }
    return $request->input('token_type') === config('auth.type');
}
"#,
    );
}

#[test]
fn constant_random_seed() {
    example(
        "constant-random-seed",
        r#"<?php
mt_srand(42); // want "`mt_srand` is seeded with a constant, so the sequence repeats"
mt_srand();
"#,
    );
}

#[test]
fn forwarded_ip_trusted() {
    example(
        "forwarded-ip-trusted",
        r#"<?php
$ip = $_SERVER['HTTP_X_FORWARDED_FOR'] ?? $_SERVER['REMOTE_ADDR']; // want "`HTTP_X_FORWARDED_FOR` is set by the client"
"#,
    );
}

#[test]
fn extract_call() {
    example(
        "extract-call",
        r#"<?php
extract($data); // want "`extract` creates and overwrites local variables from array keys"
extract($data, EXTR_SKIP);
"#,
    );
}

#[test]
fn variable_variable() {
    example(
        "variable-variable",
        r#"<?php
$$name = 1; // want "the name of this variable is computed at run time"
$values[$name] = 1;
"#,
    );
}

#[test]
fn hardcoded_ip_address() {
    example(
        "hardcoded-ip-address",
        r#"<?php
$db = '10.0.4.17'; // want "the address `10.0.4.17` is written in the code"
$local = '127.0.0.1';
$version = '1.2.3.4.5';
$dns = '1.1.1.1'; // want "the address `1.1.1.1` is written in the code"
$keyUsage = '2.5.29.15';
$ed25519 = '1.3.101.112';
"#,
    );
}

#[test]
fn debug_mode_enabled() {
    example(
        "debug-mode-enabled",
        r#"<?php
define('WP_DEBUG', true); // want "debug mode is turned on"
$debug = env('APP_DEBUG', true); // want "debug mode is turned on"
$off = env('APP_DEBUG', false);
"#,
    );
}

#[test]
fn cors_origin_from_request() {
    example(
        "cors-origin-from-request",
        r#"<?php
header('Access-Control-Allow-Origin: ' . $_SERVER['HTTP_ORIGIN']); // want "request input from `$_SERVER['HTTP_ORIGIN']` reaches the allowed CORS origin"
if (in_array($_SERVER['HTTP_ORIGIN'], ['https://app.example.com'], true)) {
    header('Access-Control-Allow-Origin: ' . $_SERVER['HTTP_ORIGIN']);
}
header('Access-Control-Allow-Origin: https://app.example.com');
"#,
    );
}
