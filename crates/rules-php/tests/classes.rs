//! The rules about declarations of classes and their members.

mod common;

use common::example;

#[test]
fn duplicate_parameter() {
    example(
        "duplicate-parameter",
        r#"<?php
function move($x, $y, $x) // want "the parameter `$x` is declared twice"
{
    return $y;
}
$f = fn($a, $b) => $a + $b;
"#,
    );
}

#[test]
fn duplicate_member() {
    example(
        "duplicate-member",
        r#"<?php
class Order
{
    const STATE = 1;
    const STATE = 2; // want "the constant `STATE` is declared twice in this class"
    private $total;
    private $total; // want "the property `total` is declared twice in this class"

    public function save() {}
    public function Save() {} // want "the method `save` is declared twice in this class"
    public function load() {}
}
"#,
    );
}

#[test]
fn duplicate_enum_value() {
    example(
        "duplicate-enum-value",
        r#"<?php
enum Status: string
{
    case Draft = 'd';
    case Done = 'd'; // want "another case already has the value 'd'"
    case Open = 'o';
}
"#,
    );
}

#[test]
fn magic_method_signature() {
    example(
        "magic-method-signature",
        r#"<?php
class Proxy
{
    private function __get($name) {} // want "`__get` must be public"
    public static function __call($name, $args) {} // want "`__call` cannot be static"
    public function __callStatic($name, $args) {} // want "`__callStatic` must be static"
    public function __set($name) {} // want "`__set` takes 2 parameters, not 1"
    public function __clone() {}
    public function __isset($name) {}
    public function __toString(): string { return ''; }
}
"#,
    );
}

#[test]
fn invalid_readonly_property() {
    example(
        "invalid-readonly-property",
        r#"<?php
class Point
{
    public readonly $x; // want "a readonly property needs a type"
    public readonly int $y = 0; // want "a readonly property cannot have a default value"
    public readonly int $z;
}
"#,
    );
}

#[test]
fn abstract_private_method() {
    example(
        "abstract-private-method",
        r#"<?php
abstract class Shape
{
    abstract private function area(); // want "`area` is abstract and private, so nothing can implement it"
    abstract protected function name();
}

trait Sized
{
    abstract private function size();
}
"#,
    );
}

#[test]
fn abstract_class_instantiated() {
    example(
        "abstract-class-instantiated",
        r#"<?php
abstract class Shape {}
interface Drawable {}
class Circle extends Shape {}

$a = new Shape(); // want "`Shape` is abstract and cannot be instantiated"
$b = new Drawable(); // want "`Drawable` is an interface and cannot be instantiated"
$c = new Circle();
"#,
    );
}

#[test]
fn parent_without_parent_class() {
    example(
        "parent-without-parent-class",
        r#"<?php
class Logger
{
    public function __construct()
    {
        parent::__construct(); // want "the class has no parent class"
    }
}

class FileLogger extends Logger
{
    public function __construct()
    {
        parent::__construct();
    }
}

trait Hooks
{
    public function boot()
    {
        parent::boot();
    }
}
"#,
    );
}

#[test]
fn value_returned_from_void() {
    example(
        "value-returned-from-void",
        r#"<?php
function save($id): void
{
    if (!$id) {
        return;
    }
    return $id; // want "a function declared `void` returns a value"
}

function fail(): never
{
    throw new RuntimeException('no');
}

function count_items(): int
{
    $f = function (): void {
        return;
    };
    return 1;
}
"#,
    );
}

#[test]
fn static_property_via_instance() {
    example(
        "static-property-via-instance",
        r#"<?php
class Counter
{
    private static $count = 0;
    private $step = 1;

    public function next()
    {
        $this->count += $this->step; // want "`count` is static; `$this->count` is another property"
        self::$count += $this->step;
        return self::$count;
    }
}
"#,
    );
}

#[test]
fn undefined_method_on_this() {
    example(
        "undefined-method-on-this",
        r#"<?php
class Mailer
{
    public function send($to)
    {
        $this->validate($to);
        $this->sendd($to); // want "the class has no method `sendd`"
        return self::format($to);
    }

    private function validate($to) {}

    private static function format($to)
    {
        return $to;
    }
}

class Child extends BaseMailer
{
    public function run()
    {
        $this->inherited();
    }
}

abstract class Base
{
    public function run()
    {
        $this->step();
    }
}

class Magic
{
    public function run()
    {
        $this->anything();
    }

    public function __call($name, $args) {}
}
"#,
    );
}

#[test]
fn undefined_class_constant() {
    example(
        "undefined-class-constant",
        r#"<?php
class Limits
{
    const MAX = 10;

    public function check($n)
    {
        return $n < self::MAX && $n > self::MIN; // want "the class has no constant `MIN`"
    }

    public function name()
    {
        return self::class;
    }
}

class Config implements HasDefaults
{
    public function get()
    {
        return self::DEFAULTS;
    }
}
"#,
    );
}

#[test]
fn undeclared_property_read() {
    example(
        "undeclared-property-read",
        r#"<?php
class Invoice
{
    private $total = 0;

    public function add($n)
    {
        $this->total += $n;
        $this->cache = null;
        return $this->totl; // want "the class never declares or assigns a property `totl`"
    }

    public function cached()
    {
        return $this->cache ?? isset($this->other);
    }
}

abstract class Curve
{
    public function field()
    {
        // Every subclass declares `$factory`.
        return $this->factory;
    }
}
"#,
    );
}

#[test]
fn this_in_static_closure() {
    example(
        "this-in-static-closure",
        r#"<?php
class Job
{
    public $id;

    public function handlers()
    {
        $a = static function () {
            return $this->id; // want "`$this` is used in a static closure"
        };
        $b = function () {
            return $this->id;
        };
        $c = static fn() => $this->id; // want "`$this` is used in a static closure"
        $d = fn() => $this->id;
        return [$a, $b, $c, $d];
    }
}
"#,
    );
}

#[test]
fn nested_named_function() {
    example(
        "nested-named-function",
        r#"<?php
function setup()
{
    function helper() // want "`helper` is declared inside another function"
    {
        return 1;
    }
    if (!function_exists('other')) {
        function other()
        {
            return 2;
        }
    }
    return helper();
}

function top()
{
    return 3;
}
"#,
    );
}

#[test]
fn exception_class_without_base() {
    example(
        "exception-class-without-base",
        r#"<?php
class PaymentException // want "`PaymentException` extends nothing, so it cannot be thrown"
{
}

class RefundException extends RuntimeException
{
}

class ExceptionHandler
{
}

class JobFailedException
{
}

function pay($ok)
{
    if (!$ok) {
        throw new PaymentException();
    }
    throw new RefundException();
}
"#,
    );
}

#[test]
fn throw_in_destructor() {
    example(
        "throw-in-destructor",
        r#"<?php
class Connection
{
    public function __destruct()
    {
        if (!$this->close()) {
            throw new RuntimeException('could not close'); // want "this destructor throws an exception"
        }
        try {
            throw new LogicException('x');
        } catch (LogicException $e) {
        }
    }

    public function close()
    {
        throw new RuntimeException('closed');
    }
}
"#,
    );
}

#[test]
fn override_only_calls_parent() {
    example(
        "override-only-calls-parent",
        r#"<?php
class Child extends Base
{
    public function save($id, $force) // want "`save` only calls the parent method"
    {
        return parent::save($id, $force);
    }

    public function load($id)
    {
        return parent::load($id, true);
    }

    /**
     * @return Child
     */
    public function find($id)
    {
        return parent::find($id);
    }

    public function boot()
    {
        parent::boot();
        $this->ready = true;
    }

    public function __construct(private readonly Album $album)
    {
        parent::__construct($album);
    }

    public function message($text = 'Koel Plus is required')
    {
        return parent::message($text);
    }

    public function request(string $message, RequestInterface $request, int $code = 0, ?\Throwable $previous = null) // want "`request` only calls the parent method"
    {
        return parent::request($message, $request, $code, $previous);
    }
}
"#,
    );
}

#[test]
fn unused_private_constant() {
    example(
        "unused-private-constant",
        r#"<?php
class Retry
{
    private const LIMIT = 3;
    private const DELAY = 10; // want "the private constant `DELAY` is never used"
    public const NAME = 'retry';

    public function limit()
    {
        return self::LIMIT;
    }
}
"#,
    );
}

#[test]
fn unused_parameter() {
    example(
        "unused-parameter",
        r#"<?php
function area($width, $height, $unit) // want "the parameter `$unit` is never used"
{
    return $width * $height;
}

class Shape
{
    public function draw($canvas)
    {
        return 1;
    }

    private function scale($factor, $origin) // want "the parameter `$origin` is never used"
    {
        return $factor;
    }

    public function __construct(private $name)
    {
    }
}

$sorted = array_filter($items, function ($value, $key) { // want "the parameter `$key` is never used"
    return $value > 1;
}, ARRAY_FILTER_USE_BOTH);
$mapped = array_map(function ($unusedKey, $value) {
    return $value;
}, $items);
"#,
    );
}

#[test]
fn unused_captured_variable() {
    example(
        "unused-captured-variable",
        r#"<?php
function build($config, $logger)
{
    return function ($x) use ($config, $logger) { // want "`$logger` is captured but never used"
        return $x + $config;
    };
}
"#,
    );
}

#[test]
fn captured_variable_modified() {
    example(
        "captured-variable-modified",
        r#"<?php
function total($rows)
{
    $sum = 0;
    $names = [];
    array_walk($rows, function ($row) use ($sum, $names) {
        $sum += $row['n']; // want "`$sum` is captured by value, so this update is lost"
        $names[] = $row['name']; // want "`$names` is captured by value, so this update is lost"
    });
    $count = 0;
    array_walk($rows, function ($row) use (&$count) {
        $count++;
    });
    $f = function ($x) use ($sum) {
        $sum += $x;
        return $sum;
    };
    return [$sum, $names, $count, $f];
}
"#,
    );
}

#[test]
fn more_declarations() {
    example(
        "abstract-and-final",
        r#"<?php
abstract final class Shape {} // want "`Shape` cannot be both abstract and final"
abstract class Base {}
"#,
    );
    example(
        "enum-property",
        r#"<?php
enum Suit
{
    case Hearts;
    public $color; // want "enums cannot have properties"
}
"#,
    );
    example(
        "invalid-interface-method",
        r#"<?php
interface Repo
{
    private function load(); // want "interface methods must be public"
    public function save();
}
"#,
    );
}
