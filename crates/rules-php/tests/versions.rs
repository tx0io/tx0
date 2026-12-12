//! The rules about functions, constants and syntax that PHP versions deprecated or removed.

mod common;

use common::{example, example_from, fixed};
use tx0_diagnostics::Applicability;

#[test]
fn deprecated_function() {
    example(
        "deprecated-function",
        r#"<?php
function label($s, $ch)
{
    $a = utf8_encode($s); // want "`utf8_encode` is deprecated since PHP 8.2"
    $b = strftime('%Y'); // want "`strftime` is deprecated since PHP 8.1"
    curl_close($ch); // want "`curl_close` is deprecated since PHP 8.5"
    $c = mb_convert_encoding($s, 'UTF-8', 'ISO-8859-1');
    return [$a, $b, $c, $ch->strftime()];
}
"#,
    );
    example(
        "deprecated-function",
        r"<?php
if (!function_exists('utf8_decode')) {
    function utf8_decode($s)
    {
        return $s;
    }
}
$x = utf8_decode('a');
",
    );
}

#[test]
fn deprecated_constant() {
    example(
        "deprecated-constant",
        r#"<?php
$name = filter_input(INPUT_GET, 'name', FILTER_SANITIZE_STRING); // want "`FILTER_SANITIZE_STRING` is deprecated in PHP 8.1"
error_reporting(E_ALL & ~E_STRICT); // want "`E_STRICT` is deprecated in PHP 8.4"
$ok = filter_var($url, FILTER_VALIDATE_URL, FILTER_FLAG_HOST_REQUIRED); // want "`FILTER_FLAG_HOST_REQUIRED` is removed in PHP 8.0"
if (defined('E_STRICT') && constant('E_STRICT')) {
    $level = E_ALL;
}
"#,
    );
}

#[test]
fn removed_cast() {
    example(
        "removed-cast",
        r#"<?php
$a = (real) $x; // want "the `(real)` cast was removed in PHP 8.0"
$b = (unset) $x; // want "the `(unset)` cast was removed in PHP 8.0"
$c = (float) $x;
"#,
    );
    let (text, applicabilities) = fixed("removed-cast", "<?php\n$a = (real) $x;\n");
    assert_eq!(text, "<?php\n$a = (float) $x;\n");
    assert_eq!(applicabilities, [Applicability::Safe]);
}

#[test]
fn non_canonical_cast() {
    example(
        "non-canonical-cast",
        r#"<?php
$a = (integer) $x; // want "`(integer)` is deprecated since PHP 8.5"
$b = (boolean) $x; // want "`(boolean)` is deprecated since PHP 8.5"
$c = (int) $x;
$d = (bool) $x;
"#,
    );
}

#[test]
fn autoload_function() {
    example(
        "autoload-function",
        r#"<?php
function __autoload($class) // want "`__autoload` is no longer supported since PHP 8.0"
{
    require $class . '.php';
}
spl_autoload_register(function ($class) {
    require $class . '.php';
});
"#,
    );
}

#[test]
fn implicit_nullable_parameter() {
    example(
        "implicit-nullable-parameter",
        r#"<?php
function find(
    Query $query = null, // want "the type `Query` is made nullable by the default `null`"
    ?Logger $log = null,
    int|string $id = null, // want "the type `int|string` is made nullable by the default `null`"
    $any = null,
    mixed $m = null,
    Logger|null $other = null,
    string $name = 'x'
) {
    return [$query, $log, $id, $any, $m];
}
"#,
    );
    // Before a required parameter, `?Query $q = null` would be deprecated too: no fix there.
    let (text, applicabilities) = fixed(
        "implicit-nullable-parameter",
        "<?php\nfunction f(Query $q = null, $id, Query $r = null, ...$rest) {}\n",
    );
    assert_eq!(text, "<?php\nfunction f(Query $q = null, $id, ?Query $r = null, ...$rest) {}\n");
    assert_eq!(applicabilities, [Applicability::Safe]);
}

#[test]
fn serializable_without_magic_methods() {
    example(
        "serializable-without-magic-methods",
        r#"<?php
class Token implements Serializable // want "this class implements `Serializable` but lacks `__serialize` or `__unserialize`"
{
    public function serialize() { return ''; }
    public function unserialize($data) {}
}

class Point implements \Serializable
{
    public function serialize() { return ''; }
    public function unserialize($data) {}
    public function __serialize(): array { return []; }
    public function __unserialize(array $data): void {}
}
"#,
    );
}

#[test]
fn backtick_shell_operator() {
    example(
        "backtick-shell-operator",
        r#"<?php
$files = `ls -l`; // want "backticks run a shell command"
$same = shell_exec('ls -l');
"#,
    );
}

#[test]
fn case_terminated_by_semicolon() {
    example(
        "case-terminated-by-semicolon",
        r#"<?php
switch ($x) {
    case 1; // want "this case label ends with `;`"
        $y = 1;
        break;
    case 2:
        $y = 2;
        break;
}
"#,
    );
}

#[test]
fn mktime_without_arguments() {
    example(
        "mktime-without-arguments",
        r#"<?php
$now = mktime(); // want "`mktime()` without arguments fails on PHP 8"
$noon = mktime(12, 0, 0);
"#,
    );
    let (text, applicabilities) = fixed("mktime-without-arguments", "<?php\n$now = mktime();\n");
    assert_eq!(text, "<?php\n$now = time();\n");
    assert_eq!(applicabilities, [Applicability::Safe]);
}

#[test]
fn crypt_without_salt() {
    example(
        "crypt-without-salt",
        r#"<?php
$hash = crypt($password); // want "`crypt` without a salt fails on PHP 8"
$ok = crypt($password, $stored);
"#,
    );
}

#[test]
fn class_name_without_argument() {
    example(
        "class-name-without-argument",
        r#"<?php
class Repository
{
    public function name()
    {
        $own = get_class(); // want "`get_class()` without an argument is deprecated since PHP 8.3"
        $parent = get_parent_class(); // want "`get_parent_class()` without an argument is deprecated since PHP 8.3"
        return [$own, $parent, get_class($this)];
    }
}
"#,
    );
}

#[test]
fn continue_targets_switch() {
    example(
        "continue-targets-switch",
        r#"<?php
foreach ($items as $item) {
    switch ($item->type) {
        case 'skip':
            continue; // want "this `continue` leaves the switch like `break`"
        case 'next':
            continue 2;
        case 'loop':
            foreach ($item->parts as $part) {
                continue;
            }
            break;
    }
}
"#,
    );
}

#[test]
fn final_private_method() {
    example(
        "final-private-method",
        r#"<?php
class Cache
{
    final private function key($id) // want "the private method `key` is declared `final`"
    {
        return $id;
    }

    final private function __construct()
    {
    }

    final protected function size()
    {
        return 0;
    }
}
"#,
    );
}

#[test]
fn fatal_user_error() {
    example(
        "fatal-user-error",
        r#"<?php
trigger_error('missing config', E_USER_ERROR); // want "`E_USER_ERROR` ends the script and is deprecated since PHP 8.4"
trigger_error('old option', E_USER_DEPRECATED);
"#,
    );
}

#[test]
fn dynamic_property_creation() {
    example(
        "dynamic-property-creation",
        r#"<?php
class Cart
{
    private $items = [];

    public function __construct(private int $limit)
    {
        $this->total = 0; // want "the class declares no property `total`"
    }

    public function add($item)
    {
        $this->items[] = $item;
        $this->limit = 3;
        $this->total = 1;
    }
}

class Child extends BaseCart
{
    public function reset()
    {
        $this->count = 0;
    }
}

#[\AllowDynamicProperties]
class Bag
{
    public function set()
    {
        $this->anything = 1;
    }
}

abstract class Engine
{
    public function set($v)
    {
        // The subclasses declare `$value`.
        $this->value = $v;
    }
}
"#,
    );
}

#[test]
fn instance_method_called_statically() {
    example(
        "instance-method-called-statically",
        r#"<?php
class Report
{
    public function render()
    {
        return self::header();
    }

    public function header()
    {
        return '';
    }

    public static function make()
    {
        $a = self::render(); // want "`render` is not static but is called from a static method"
        $b = static::create();
        $c = Report::render(); // want "`render` is not static but is called from a static method"
        return [$a, $b, $c];
    }

    public static function create()
    {
        return new static();
    }
}
"#,
    );
}

#[test]
fn legacy_octal_literal() {
    example_from(
        "legacy-octal-literal",
        "8.1",
        "8.0",
        r#"<?php
chmod($file, 0755); // want "`0755` is octal"
chmod($file, 0o755);
$zero = 0;
$ten = 10;
"#,
    );
}

#[test]
fn unused_catch_variable() {
    example_from(
        "unused-catch-variable",
        "8.0",
        "7.4",
        r#"<?php
try {
    load();
} catch (NotFound $e) { // want "`$e` is never used"
    $value = null;
} catch (Failed $f) {
    report($f);
}
"#,
    );
}

#[test]
fn list_syntax() {
    example_from(
        "list-syntax",
        "7.1",
        "7.0",
        r#"<?php
list($a, $b) = $pair; // want "`list()` is the long form of `[...]`"
[$c, $d] = $pair;
"#,
    );
}

#[test]
fn position_check_for_contains() {
    example_from(
        "position-check-for-contains",
        "8.0",
        "7.4",
        r#"<?php
$a = strpos($s, 'x') !== false; // want "this is `str_contains` written with `strpos`"
$b = strpos($s, 'x') === 0; // want "this is `str_starts_with` written with `strpos`"
$c = strpos($s, 'x');
"#,
    );
}

#[test]
fn missing_property_type() {
    example_from(
        "missing-property-type",
        "7.4",
        "7.3",
        r#"<?php
class Cart
{
    private $items; // want "the property `$items` has no type"
    private array $lines;
}
"#,
    );
}
