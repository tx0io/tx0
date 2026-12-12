//! The rules about comparisons, conversions and library calls that do not do what they
//! seem to.

mod common;

use common::example;

#[test]
fn nan_comparison() {
    example(
        "nan-comparison",
        r#"<?php
$a = $x == NAN; // want "a comparison with `NAN` is always false"
$b = $x !== NAN; // want "a comparison with `NAN` is always true"
$c = is_nan($x);
"#,
    );
}

#[test]
fn float_equality() {
    example(
        "float-equality",
        r#"<?php
$a = $total == 0.3; // want "a float is compared for exact equality"
$b = abs($total - 0.3) < 0.0001;
$c = $count == 3;
"#,
    );
}

#[test]
fn negation_before_comparison() {
    example(
        "negation-before-comparison",
        r#"<?php
if (!$count == 0) { // want "`!` negates only the left operand of this comparison"
    $a = 1;
}
if (!($count == 0) || $count != 0 || !$done === true) {
    $b = 2;
}
"#,
    );
}

#[test]
fn concatenation_with_arithmetic() {
    example(
        "concatenation-with-arithmetic",
        r#"<?php
$a = 'Total: ' . $x + $y; // want "this mixes `.` with `+` or `-` without parentheses"
$b = 'Total: ' . ($x + $y);
$c = $x + $y;
"#,
    );
}

#[test]
fn loose_hash_comparison() {
    example(
        "loose-hash-comparison",
        r#"<?php
if (md5($password) == $stored) { // want "a hash is compared loosely"
    $ok = true;
}
$same = hash_equals($stored, md5($password));
$strict = sha1($a) === $b;

function verify($payload, $signature, $other)
{
    $expected = md5($payload . 'secret');
    if ($expected == $signature) { // want "a hash is compared loosely"
        return true;
    }
    $digest = md5($payload);
    $digest = strtoupper($digest);
    $counted = count($other);
    return $digest == $signature || $counted == 2 || $expected === $signature;
}

function rebound($s, $a, $rows)
{
    $key = md5($s);
    foreach ($a as $key => $v) {
        $x = $key == 0;
    }
    $item = sha1($s);
    foreach ($a as $item) {
        $y = $item == 'x';
    }
    $one = md5($s);
    [$one, $two] = $rows;
    $z = $one == 1;
    $three = md5($s);
    list($three) = $rows;
    $w = $three == 1;
    $four = md5($s);
    foreach ($a as &$four) {
        $q = $four == 1;
    }
    return [$x, $y, $z, $w, $q];
}
"#,
    );
}

#[test]
fn loose_null_comparison() {
    example(
        "loose-null-comparison",
        r#"<?php
$a = $x == null; // want "a loose comparison with `null` also matches `false`, `0` and `''`"
$b = $x === null;
"#,
    );
}

#[test]
fn haystack_not_array() {
    example(
        "haystack-not-array",
        r#"<?php
$a = in_array($roles, 'admin'); // want "`in_array` searches in a scalar, not an array"
$b = in_array('admin', $roles);
$c = array_key_exists($options, 'debug'); // want "`array_key_exists` searches in a scalar, not an array"
"#,
    );
}

#[test]
fn iso_year_with_month() {
    example(
        "iso-year-with-month",
        r#"<?php
$a = date('o-m-d'); // want "`o` in `o-m-d` is the ISO week year, not the calendar year"
$b = date('o-\WW');
$c = $date->format('Y-m-d');
$d = date('\o\n Y-m-d');
"#,
    );
}

#[test]
fn twelve_hour_without_meridiem() {
    example(
        "twelve-hour-without-meridiem",
        r#"<?php
$a = date('Y-m-d h:i:s'); // want "`Y-m-d h:i:s` shows a 12-hour clock without am or pm"
$b = date('Y-m-d H:i:s');
$c = $when->format('g:i A');
$d = $image->format('gif');
"#,
    );
}

#[test]
fn preg_quote_without_delimiter() {
    example(
        "preg_quote-without-delimiter".replace('_', "-").as_str(),
        r#"<?php
$a = preg_match('/' . preg_quote($word) . '/i', $text); // want "`preg_quote` does not escape `/` without a delimiter argument"
$b = preg_match('/' . preg_quote($word, '/') . '/i', $text);
$c = preg_match('#' . preg_quote($word) . '#', $text);
"#,
    );
}

#[test]
fn identical_replacement() {
    example(
        "identical-replacement",
        r#"<?php
$a = str_replace('-', '-', $slug); // want "`str_replace` replaces the text with itself"
$b = str_replace('-', '_', $slug);
$c = str_replace($x, $x, $slug);
"#,
    );
}

#[test]
fn check_result_ignored() {
    example(
        "check-result-ignored",
        r#"<?php
function save($input, $hash, $nonce)
{
    password_verify($input, $hash); // want "the result of `password_verify` is not used"
    wp_verify_nonce($nonce, 'save'); // want "the result of `wp_verify_nonce` is not used"
    check_ajax_referer('save', 'nonce', false); // want "the result of `check_ajax_referer` is not used"
    check_ajax_referer('save', 'nonce');
    if (!current_user_can('edit_posts')) {
        return false;
    }
    return password_verify($input, $hash);
}
"#,
    );
}

#[test]
fn regex_for_literal() {
    example(
        "regex-for-literal",
        r#"<?php
$a = preg_match('/admin/', $path); // want "the pattern only matches the text `admin`"
$b = preg_replace('/-/', '_', $s); // want "the pattern only matches the text `-`"
$c = preg_match('/^admin/', $path);
$d = preg_match('/admin/i', $path);
"#,
    );
}

#[test]
fn format_without_placeholder() {
    example(
        "format-without-placeholder",
        r#"<?php
$a = sprintf('Saved.'); // want "this `sprintf` has nothing to format"
$b = sprintf('%d saved', $n);
"#,
    );
}

#[test]
fn array_push_single() {
    example(
        "array-push-single",
        r#"<?php
array_push($items, $item); // want "`array_push` appends a single value"
array_push($items, $a, $b);
$n = array_push($items, $c);
"#,
    );
}

#[test]
fn search_in_array_keys() {
    example(
        "search-in-array-keys",
        r#"<?php
$a = in_array($key, array_keys($map)); // want "`in_array` searches a list built only for the search"
$b = array_key_exists($key, $map);
$c = in_array($key, array_keys($map, 'x'));
"#,
    );
}

#[test]
fn literal_concatenation() {
    example(
        "literal-concatenation",
        r#"<?php
$a = 'Hello ' . 'world'; // want "two string literals are joined with `.`"
$b = 'Hello ' . $name;
$c = 'A long text '
    . 'continued here';
"#,
    );
}

#[test]
fn more_values() {
    example(
        "invalid-literal-argument",
        r#"<?php
$a = explode('', $s); // want "`explode` always fails here: the separator is empty"
$b = random_int(10, 1); // want "`random_int` always fails here: the minimum is greater than the maximum"
$c = explode(',', $s);
$d = str_split($s, 0); // want "`str_split` always fails here: the length is less than 1"
"#,
    );
    example(
        "duplicate-match-arm",
        r#"<?php
$label = match ($status) {
    'a' => 'active',
    'b' => 'blocked',
    'a' => 'archived', // want "an earlier arm already matches `'a'`"
    default => 'unknown',
};
"#,
    );
    example(
        "unconditional-recursion",
        r#"<?php
function total($items)
{
    return total($items) + 1; // want "`total` calls itself on every path"
}

function chmod($path, $mode)
{
    return \chmod($path, $mode);
}

function walk($node)
{
    if (!$node) {
        return 0;
    }
    return walk($node->next) + 1;
}
"#,
    );
}
