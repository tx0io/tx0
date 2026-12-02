//! The rules about naming, layout and idioms, and the extra maintainability metrics.

mod common;

use std::fmt::Write as _;

use common::{example, example_where_comments_matter};
use tx0_php_rules::pack_with;
use tx0_rule::testing::run;

fn count(name: &str, text: &str) -> usize {
    run(&pack_with(Vec::new()), common::rule(name).as_ref(), text).findings.len()
}

#[test]
fn member_without_visibility() {
    example(
        "member-without-visibility",
        r#"<?php
class Cart
{
    const LIMIT = 3; // want "this constant has no visibility"
    public const NAME = 'cart';

    function total() // want "this method has no visibility"
    {
        return 0;
    }

    static function make() // want "this method has no visibility"
    {
        return new self();
    }

    private function sum()
    {
        return 1;
    }
}

interface Shape
{
    function area();
}
"#,
    );
}

#[test]
fn naming() {
    example(
        "class-name-case",
        r#"<?php
class order_item {} // want "`order_item` is not written in StudlyCaps"
class OrderItem {}
"#,
    );
    example(
        "method-name-case",
        r#"<?php
class Order
{
    public function get_total() {} // want "`get_total` is not written in camelCase"
    public function getTotal() {}
    public function __toString() { return ''; }
}
"#,
    );
    example(
        "constant-name-case",
        r#"<?php
class Order
{
    const maxItems = 3; // want "`maxItems` is not written in uppercase"
    const MAX_ITEMS = 3;
}
"#,
    );
}

#[test]
fn files() {
    example(
        "multiple-classes-per-file",
        r#"<?php
class Order {}
class OrderLine {} // want "`OrderLine` is another class in this file"
"#,
    );
    assert_eq!(count("class-file-name-mismatch", "<?php\nclass Order {}\n"), 0);
    assert_eq!(count("missing-final-newline", "<?php\necho 1;"), 1);
    assert_eq!(count("missing-final-newline", "<?php\necho 1;\n"), 0);
    assert_eq!(count("trailing-whitespace", "<?php\n$a = 1;  \n$b = 'x  \ny';\n"), 1);
    assert_eq!(count("tab-indentation", "<?php\nif ($a) {\n\t$b = 1;\n\t$c = 2;\n}\n"), 1);
    assert_eq!(count("tab-indentation", "<?php\nif ($a) {\n    $b = 1;\n}\n"), 0);
    let long = format!("<?php\n$a = '{}';\n$b = 1;\n", "x".repeat(130));
    assert_eq!(count("line-length", &long), 1);
    assert_eq!(count("missing-strict-types", "<?php\nclass Order {}\n"), 1);
    assert_eq!(count("missing-strict-types", "<?php\ndeclare(strict_types=1);\nclass Order {}\n"), 0);
}

#[test]
fn multiple_statements_per_line() {
    example(
        "multiple-statements-per-line",
        r#"<?php
$a = 1; $b = 2; // want "this statement shares a line with the one before"
$c = 3;
?>
<p><?php echo $a; ?></p>
"#,
    );
}

#[test]
fn control_without_braces() {
    example(
        "control-without-braces",
        r#"<?php
if ($ok) return; // want "this body is not in braces"
if ($ok) {
    return;
} else if ($other) {
    return;
}
foreach ($items as $item) echo $item; // want "this body is not in braces"
"#,
    );
}

#[test]
fn keyword_case() {
    example(
        "keyword-case",
        r#"<?php
IF ($ok) { // want "`IF` is not written in lowercase"
    echo 1;
}
if ($ok) {
    echo 2;
}
"#,
    );
}

#[test]
fn empty_statement() {
    example(
        "empty-statement",
        r#"<?php
function f()
{
    g();
    ; // want "this statement is empty"
}
"#,
    );
}

#[test]
fn short_ternary() {
    example(
        "short-ternary",
        r#"<?php
$name = $input ?: 'guest'; // want "`?:` falls back for every falsy value"
$other = $input ?? 'guest';
"#,
    );
}

#[test]
fn useless_return() {
    example(
        "useless-return",
        r#"<?php
function log_it($m)
{
    echo $m;
    return; // want "this `return` is the end of the function anyway"
}
"#,
    );
}

#[test]
fn function_alias() {
    example(
        "function-alias",
        r#"<?php
$n = sizeof($items); // want "`sizeof` is an alias of `count`"
$s = join(',', $items); // want "`join` is an alias of `implode`"
$m = count($items);
"#,
    );
}

#[test]
fn isset_ternary() {
    example(
        "isset-ternary",
        r#"<?php
$color = isset($opts['color']) ? $opts['color'] : 'red'; // want "this is `??` written out"
$size = isset($opts['size']) ? $opts['width'] : 1;
"#,
    );
}

#[test]
fn compound_assignment() {
    example(
        "compound-assignment",
        r#"<?php
$total = $total + $price; // want "this can be written with `+=`"
$name = $name ?? 'x'; // want "this can be written with `??=`"
$items[f()] = $items[f()] + 1;
$total = $price + $total;
$temp[$i] = $temp[$i] | chr(0x80);
$bits[$i] = $bits[$i] ^ $key[$i];
$counts[$k] = $counts[$k] + 1; // want "this can be written with `+=`"
"#,
    );
}

#[test]
fn is_null_call() {
    example(
        "is-null-call",
        r#"<?php
if (is_null($user)) { // want "`is_null` can be written as `=== null`"
    return;
}
$missing = $user === null;
"#,
    );
}

#[test]
fn call_user_func_literal() {
    example(
        "call-user-func-literal",
        r#"<?php
$a = call_user_func('strtolower', $s); // want "`strtolower` can be called directly"
$b = call_user_func($callback, $s);
"#,
    );
}

#[test]
fn func_get_args_call() {
    example(
        "func-get-args-call",
        r#"<?php
function sum()
{
    return array_sum(func_get_args()); // want "`func_get_args` hides the arguments from the signature"
}
"#,
    );
}

#[test]
fn list_syntax() {
    example(
        "list-syntax",
        r#"<?php
list($a, $b) = $pair; // want "`list()` is the long form of `[...]`"
[$c, $d] = $pair;
"#,
    );
}

#[test]
fn position_check_for_contains() {
    example(
        "position-check-for-contains",
        r#"<?php
$a = strpos($s, 'x') !== false; // want "this is `str_contains` written with `strpos`"
$b = strpos($s, 'x') === 0; // want "this is `str_starts_with` written with `strpos`"
$c = strpos($s, 'x');
"#,
    );
}

#[test]
fn globals_array_access() {
    example(
        "globals-array-access",
        r#"<?php
$config = $GLOBALS['config']; // want "`$GLOBALS` reaches global variables from anywhere"
"#,
    );
}

#[test]
fn switch_too_few_cases() {
    example(
        "switch-too-few-cases",
        r#"<?php
switch ($x) { // want "this `switch` has fewer than three labels"
    case 1:
        $y = 1;
        break;
    default:
        $y = 0;
}
"#,
    );
}

#[test]
fn else_if_spacing() {
    example(
        "else-if-spacing",
        r#"<?php
if ($a) {
    $x = 1;
} else if ($b) { // want "`else if` is written as two words"
    $x = 2;
} elseif ($c) {
    $x = 3;
}
"#,
    );
}

#[test]
fn types() {
    let text = "<?php\nfunction total($a)\n{\n    return $a;\n}\nfunction name(int $n): string\n{\n    return '';\n}\nclass Cart\n{\n    private $items;\n    private array $lines;\n}\n";
    assert_eq!(count("missing-return-type", text), 1);
    assert_eq!(count("missing-parameter-type", text), 1);
    assert_eq!(count("missing-property-type", text), 1);
}

#[test]
fn properties_that_may_redeclare_a_parent_property() {
    example(
        "missing-property-type",
        r#"<?php
class Song extends Model
{
    protected $fillable = ['title'];
    protected $casts = ['length' => 'float'];
    private $cache; // want "the property `$cache` has no type"
}

class Plain
{
    protected $items; // want "the property `$items` has no type"
}
"#,
    );
}

#[test]
fn boolean_flag_parameter() {
    example(
        "boolean-flag-parameter",
        r#"<?php
function render($view, $html = false) // want "`$html` is a boolean flag"
{
    return $view;
}
"#,
    );
}

#[test]
fn yoda_condition() {
    example(
        "yoda-condition",
        r#"<?php
$a = 'admin' === $role; // want "the literal comes before the variable"
$b = $role === 'admin';
"#,
    );
}

#[test]
fn magic_number() {
    example(
        "magic-number",
        r#"<?php
const RETRIES = 7;
function retry($attempts, $limit = 5)
{
    if ($attempts > 7) { // want "`7` has no name"
        return $limit * 1;
    }
    return $attempts[3] ?? 0;
}
$sbox = [0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01];
$short = [7]; // want "`7` has no name"
"#,
    );
}

#[test]
fn repeated_string_literal() {
    example(
        "repeated-string-literal",
        r#"<?php
$a = translate('Settings saved');  // want "'Settings saved' is written 3 times in this file"
$b = translate('Settings saved');
$c = translate('Settings saved');
$d = ['Settings saved' => 1];
"#,
    );
}

#[test]
fn parameter_reassigned() {
    example(
        "parameter-reassigned",
        r#"<?php
function save($name)
{
    $name = trim($name); // want "the parameter `$name` is assigned a new value"
    return $name;
}
"#,
    );
}

#[test]
fn missing_parent_constructor_call() {
    example(
        "missing-parent-constructor-call",
        r#"<?php
class Base
{
    public function __construct()
    {
        $this->started = time();
    }
}

class Child extends Base
{
    public function __construct() // want "this constructor does not call `parent::__construct()`"
    {
        $this->ready = true;
    }
}

abstract class Grant
{
    protected function issue()
    {
    }
}

class PasswordGrant extends Grant
{
    public function __construct()
    {
        $this->ttl = 3600;
    }
}

class Service extends \Model\Element\Service
{
    public function __construct()
    {
        $this->ready = true;
    }
}

class Extension extends \Twig\Extension\AbstractExtension
{
    public function __construct()
    {
        $this->ready = true;
    }
}

class Other extends Base
{
    public function __construct()
    {
        parent::__construct();
    }
}

class Legacy extends Base
{
    public function __construct()
    {
        parent::Base();
    }
}
"#,
    );
}

#[test]
fn empty_function_body() {
    example_where_comments_matter(
        "empty-function-body",
        r#"<?php
function noop() // want "`noop` has an empty body"
{
}
function documented()
{
    // Nothing to do: the cache is cleared elsewhere.
}
"#,
    );
}

#[test]
fn double_quotes_without_interpolation() {
    example(
        "double-quotes-without-interpolation",
        r#"<?php
$a = "Saved"; // want "this string has nothing to interpolate"
$b = "Line\n";
$c = 'Saved';
"#,
    );
}

#[test]
fn double_quotes_without_interpolation_on_a_string_cut_off() {
    // Damaged input can end in a string without its closing quote, even a lone `"`.
    let rule = common::rule("double-quotes-without-interpolation");
    for text in ["<?php\n$d = \"", "<?php\n$d = \"Saved"] {
        let report = run(&pack_with(Vec::new()), rule.as_ref(), text);
        assert!(report.findings.is_empty(), "{text:?}: {:?}", report.findings);
    }
}

#[test]
fn sizes() {
    let class = |n: usize| {
        let mut s = String::from("<?php\nclass Big\n{\n");
        for i in 0..n {
            let _ = writeln!(s, "    public $p{i};");
        }
        s.push_str("}\n");
        s
    };
    assert_eq!(count("property-count", &class(16)), 1);
    assert_eq!(count("property-count", &class(15)), 0);
    assert_eq!(count("class-length", &class(600)), 1);
    let nested = "<?php\nfunction f($a, $b, $c)\n{\n    if ($a) {\n        foreach ($b as $x) {\n            if ($x && $c || $a) {\n                while ($c) {\n                    if ($x) {\n                        return 1;\n                    } elseif ($a) {\n                        return 2;\n                    } else {\n                        return 3;\n                    }\n                }\n            }\n        }\n    }\n    return 0;\n}\n";
    assert_eq!(count("cognitive-complexity", nested), 1);
    let mut uses = String::from("<?php\nclass Hub\n{\n    public function run()\n    {\n");
    for i in 0..21 {
        let _ = writeln!(uses, "        new Dep{i}();");
    }
    uses.push_str("    }\n}\n");
    assert_eq!(count("class-dependency-count", &uses), 1);
}
