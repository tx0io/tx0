//! The rules about classes, functions and their variables.

mod common;

use common::example;

#[test]
fn this_in_static_method() {
    example(
        "this-in-static-method",
        r#"<?php
class Repo
{
    private $items = [];

    public static function create()
    {
        $count = count($this->items); // want "`$this` is used in a static method"
        $f = function () {
            return $this->items;
        };
        return new static($count, $f);
    }

    public function all()
    {
        return $this->items;
    }
}
"#,
    );
}

#[test]
fn abstract_method_in_concrete_class() {
    example(
        "abstract-method-in-concrete-class",
        r#"<?php
class Shape
{
    abstract public function area(); // want "`area` is abstract, but the class `Shape` is not"
}

abstract class Base
{
    abstract protected function run();
}
"#,
    );
}

#[test]
fn unthrown_exception() {
    example(
        "unthrown-exception",
        r#"<?php
function check($x)
{
    if ($x < 0) {
        new InvalidArgumentException('negative'); // want "a `InvalidArgumentException` is created but not thrown"
    }
    if ($x > 9) {
        throw new \RangeException('too big');
    }
    new Widget();
}
"#,
    );
}

#[test]
fn finally_jump() {
    example(
        "finally-jump",
        r#"<?php
function load($file)
{
    try {
        return read($file);
    } finally {
        foreach ([1, 2] as $i) {
            if ($i) {
                break;
            }
        }
        return null; // want "`return` in a finally block"
    }
}
"#,
    );
}

#[test]
fn unreachable_catch() {
    example(
        "unreachable-catch",
        r#"<?php
function run()
{
    try {
        work();
    } catch (Exception $e) {
        log_it($e);
    } catch (RuntimeException $e) { // want "`RuntimeException` is already caught by an earlier clause"
        retry();
    } catch (TypeError $e) {
        fail();
    }
}
"#,
    );
}

#[test]
fn constructor_return_value() {
    example(
        "constructor-return-value",
        r#"<?php
class Service
{
    private $db;

    public function __construct($db)
    {
        if (!$db) {
            return false; // want "the constructor returns a value"
        }
        $this->db = $db;
        return;
    }

    public function get()
    {
        return $this->db;
    }
}
"#,
    );
}

#[test]
fn class_named_method() {
    example(
        "class-named-method",
        r#"<?php
class Widget
{
    private $size;

    public function Widget($size) // want "`Widget` is named like its class but is not a constructor"
    {
        $this->size = $size;
    }
}

class Gadget
{
    public function __construct()
    {
    }

    public function gadget()
    {
    }
}
"#,
    );
}

#[test]
fn optional_before_required() {
    example(
        "optional-before-required",
        r#"<?php
function make($name = 'x', $size) // want "the default of `$name` can never be used"
{
    return [$name, $size];
}

function fine(?Widget $w = null, $size, ...$rest)
{
    return [$w, $size, $rest];
}

function last($a, $b = 1, $c = 2)
{
    return $a + $b + $c;
}
"#,
    );
}

#[test]
fn undefined_variable() {
    example(
        "undefined-variable",
        r#"<?php
function total($items)
{
    $sum = 0;
    foreach ($items as $item) {
        $sum += $item->price;
    }
    return $sum + $tax; // want "`$tax` is never given a value in this function"
}

function defined_in_many_ways($text, $list)
{
    global $config;
    static $calls = 0;
    preg_match('/x/', $text, $matches);
    [$a, $b] = $list;
    try {
        work();
    } catch (Exception $e) {
        log_it($e);
    }
    $f = function () use ($config) {
        return $config;
    };
    $g = fn($x) => $x + $calls;
    if (isset($maybe)) {
        echo $maybe;
    }
    return [$matches, $a, $b, $f, $g, $other ?? null];
}

function dynamic($vars)
{
    extract($vars);
    return $anything;
}
"#,
    );
}

#[test]
fn unused_variable() {
    example(
        "unused-variable",
        r#"<?php
function compute($items)
{
    $result = []; // want "`$result` is assigned but never read"
    $count = count($items);
    foreach ($items as $key => $item) {
        echo $item;
    }
    [$first, $second] = $items;
    $_ignored = 1;
    $total = 0;
    $total += $count;
    return $first . $total;
}

function by_reference(&$list)
{
    $alias = &$list;
    $alias[] = 1;
}
"#,
    );
}

#[test]
fn unused_private_method() {
    example(
        "unused-private-method",
        r#"<?php
class Report
{
    public function render()
    {
        return $this->header() . array_map([$this, 'row'], [1]);
    }

    private function header()
    {
        return 'h';
    }

    private function row($r)
    {
        return $r;
    }

    private function footer() // want "the private method `footer` is never called"
    {
        return 'f';
    }

    private function __clone()
    {
    }
}
"#,
    );
}

#[test]
fn unused_private_property() {
    example(
        "unused-private-property",
        r#"<?php
class Account
{
    private $balance = 0;
    private $history = []; // want "the private property `$history` is never used"
    #[Column]
    private $mapped;
    private static $instances = 0;

    public function __construct(private string $owner, private int $limit) // want "the private property `$limit` is never used"
    {
        self::$instances++;
    }

    public function deposit($amount)
    {
        $this->balance += $amount;
        return $this->owner;
    }
}
"#,
    );
}

#[test]
fn duplicate_import() {
    example(
        "duplicate-import",
        r#"<?php
namespace App;

use App\Models\User;
use App\Models\Post;
use App\Models\User; // want "`app\models\user` is already imported"
use function App\Support\helper;

function make()
{
    return [new User(), new Post(), helper()];
}
"#,
    );
}

#[test]
fn unused_import() {
    example(
        "unused-import",
        r#"<?php
namespace App;

use App\Models\User;
use App\Models\Post; // want "`Post` is imported but never used"
use App\Contracts\{Repository, Cache as Store};
use App\Docs\Documented;

/**
 * @param Documented $d
 */
function make(Repository $r, Store $s, $d)
{
    return new User($r, $s, $d);
}
"#,
    );
}
