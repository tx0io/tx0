//! The rules about operands, conditions and control flow.

mod common;

use common::{example, example_where_comments_matter};

#[test]
fn self_assignment() {
    example(
        "self-assignment",
        r#"<?php
class Point
{
    private $x;
    private $cells = [];

    public function __construct($x, $yValue)
    {
        $this->x = $this->x; // want "`$this->x` is assigned to itself"
        $x = $x; // want "`$x` is assigned to itself"
        $this->cells[$x] = $this->cells[$x];
        $this->x = $x;
        $this->next()->x = $this->next()->x;
        $yValue = &$yValue;
    }
}
"#,
    );
}

#[test]
fn identical_operands() {
    example(
        "identical-operands",
        r#"<?php
function compare($a, $b, $items)
{
    if ($a == $a) { // want "both operands of `==` are `$a`"
        return 1;
    }
    $ok = $a['k'] && $a['k']; // want "both operands of `&&` are `$a['k']`"
    $zero = $b - $b; // want "both operands of `-` are `$b`"
    $square = $b * $b;
    $twice = $a . $a;
    $random = rand() == rand();
    return $a === $b || count($items) > 0;
}
"#,
    );
}

#[test]
fn duplicate_condition() {
    example(
        "duplicate-condition",
        r#"<?php
function classify($n, $s)
{
    if ($n > 10) {
        return 'big';
    } elseif ($n > 5) {
        return 'medium';
    } elseif ($n > 10) { // want "the condition `$n > 10` was already checked above"
        return 'huge';
    } else if ($s === 'x') {
        return 'x';
    } else if ($s === 'x') { // want "the condition `$s === 'x'` was already checked above"
        return 'y';
    }
    if (next_token()) {
        return 1;
    } elseif (next_token()) {
        return 2;
    }
    return 'small';
}
"#,
    );
}

#[test]
fn identical_branches() {
    example(
        "identical-branches",
        r#"<?php
function pick($flag, $a, $b)
{
    if ($flag) { // want "every branch of this `if` does the same"
        log_it($a);
    } else {
        log_it($a);
    }
    if ($flag) {
        log_it($a);
    } else {
        log_it($b);
    }
    if ($flag) {
    } else {
    }
    $x = $flag ? $a : $a; // want "both results of the conditional are `$a`"
    $y = $flag ?: $a;
    return $flag ? $a : $b;
}
"#,
    );
}

#[test]
fn duplicate_array_key() {
    example(
        "duplicate-array-key",
        r#"<?php
$config = [
    'host' => 'localhost',
    'port' => 3306,
    'host' => '127.0.0.1', // want "the key 'host' is given twice in this array"
];
$numbers = array(1 => 'a', '1' => 'b'); // want "the key '1' is given twice in this array"
$quoted = ['it\'s' => 1, "it's" => 2]; // want "is given twice in this array"
$fine = ['a' => 1, 'b' => 2, $key => 3, $key => 4, '01' => 5, 1 => 6, '-0' => 7, 0 => 8];
['x' => $first, 'x' => $again] = $pair;
"#,
    );
}

#[test]
fn duplicate_case() {
    example(
        "duplicate-case",
        r#"<?php
function label($status)
{
    switch ($status) {
        case 'open':
            return 1;
        case 'closed':
            return 2;
        case 'open': // want "`'open'` is listed twice"
            return 3;
    }
    return match ($status) {
        1, 2 => 'low',
        3 => 'mid',
        2 => 'again', // want "`2` is listed twice"
        default => 'other',
    };
}
"#,
    );
}

#[test]
fn constant_assignment_condition() {
    example(
        "constant-assignment-condition",
        r#"<?php
function check($status, $db)
{
    if ($status = 'done') { // want "the condition `$status = 'done'` assigns instead of comparing"
        return true;
    }
    while ($row = $db->fetch()) {
        handle($row);
    }
    if ($status == 'done') {
        return false;
    }
    return null;
}
"#,
    );
}

#[test]
fn unreachable_code() {
    example(
        "unreachable-code",
        r#"<?php
function first($items)
{
    foreach ($items as $item) {
        if ($item) {
            continue;
            log_it($item); // want "this statement can never run"
        }
    }
    return 1;
    cleanup(); // want "this statement can never run"
}

function second($x)
{
    switch ($x) {
        case 1:
            return 1;
            break;
        case 2:
            break;
            $x++; // want "this statement can never run"
        default:
            return 2;
    }
    throw new RuntimeException('no');
    function helper() {}
}
"#,
    );
}

#[test]
fn stray_semicolon_body() {
    example(
        "stray-semicolon-body",
        r#"<?php
function start($ready, $items)
{
    if ($ready); // want "the body of this `if` is an empty statement"
    {
        go();
    }
    foreach ($items as $item); // want "the body of this `foreach` is an empty statement"
    while (step());
    for ($i = 0; $i < 3; $i++);
    if ($ready) {
        go();
    }
}
"#,
    );
}

#[test]
fn wrong_loop_direction() {
    example(
        "wrong-loop-direction",
        r#"<?php
function walk($n)
{
    for ($i = 0; $i < $n; $i--) { // want "`$i` counts down, away from the bound of the condition"
        step($i);
    }
    for ($j = $n; $j > 0; $j += 1) { // want "`$j` counts up, away from the bound of the condition"
        step($j);
    }
    for ($k = 0; $k < $n; $k++) {
        step($k);
    }
    for ($m = $n; $m >= 0; $m--) {
        step($m);
    }
}
"#,
    );
}

#[test]
fn low_precedence_assignment() {
    example(
        "low-precedence-assignment",
        r#"<?php
function flags($a, $b, $path)
{
    $both = $a and $b; // want "`$both` gets only the left operand of `and`"
    $either = $a or $b > 1; // want "`$either` gets only the left operand of `or`"
    $file = fopen($path, 'r') or die('cannot open');
    $ok = ($a and $b);
    $fine = $a && $b;
    return [$both, $either, $file, $ok, $fine];
}
"#,
    );
}

#[test]
fn string_arithmetic() {
    example(
        "string-arithmetic",
        r#"<?php
function total($sum, $label)
{
    $text = 'Total: ' + $sum; // want "the string 'Total: ' is added with `+`"
    $label += ' items'; // want "the string ' items' is added with `+`"
    $n = '1.5' + $sum;
    return $text . $label . $n;
}
"#,
    );
}

#[test]
fn switch_fallthrough() {
    example_where_comments_matter(
        "switch-fallthrough",
        r#"<?php
function handle($kind)
{
    switch ($kind) {
        case 'a': // want "this case falls through into the next one"
            prepare();
        case 'b':
            run();
            break;
        case 'c':
        case 'd':
            other();
            // falls through
        case 'e':
            last();
            break;
        case 'f':
            if ($kind) {
                return 1;
            } else {
                return 2;
            }
        default:
            nothing();
    }
}
"#,
    );
}

#[test]
fn case_equal_to_earlier_case() {
    example(
        "case-equal-to-earlier-case",
        r#"<?php
switch ($code) {
    case 1:
        $a = 'one';
        break;
    case '1': // want "`'1'` equals the earlier case `1` under `==`"
        $a = 'text one';
        break;
    case '01': // want "`'01'` equals the earlier case `1`"
        $a = 'padded';
        break;
    case 'abc':
    case 'ABC':
    case '1a':
    case 2.5:
    case '2.50': // want "equals the earlier case `2.5`"
        break;
}
switch ($flag) {
    case false:
        break;
    case null: // want "`null` equals the earlier case `false`"
        break;
    case 0: // want "`0` equals the earlier case `false`"
        break;
}
switch ($name) {
    case 0:
    case 'a':
    case '':
    case 'b':
    case 'b':
        break;
}
"#,
    );
}
