//! The rules about calls of PHP's own functions.

mod common;

use common::example;

#[test]
fn position_as_boolean() {
    example(
        "position-as-boolean",
        r#"<?php
function find($haystack, $needle, $list)
{
    if (strpos($haystack, $needle)) { // want "the result of `strpos` is used as a condition"
        return 1;
    }
    if (!stripos($haystack, 'x')) { // want "the result of `stripos` is negated with `!`"
        return 2;
    }
    if (array_search($needle, $list) == false) { // want "the result of `array_search` is compared loosely with a falsy value"
        return 3;
    }
    if (strpos($haystack, $needle) !== false) {
        return 4;
    }
    $at = strpos($haystack, $needle);
    return $at === false ? 0 : $at;
}
"#,
    );
}

#[test]
fn comparison_result_as_one() {
    example(
        "comparison-result-as-one",
        r#"<?php
function order($a, $b)
{
    if (strcmp($a, $b) == 1) { // want "`strcmp` is compared with 1"
        return 'after';
    }
    if (strcasecmp($a, $b) === -1) { // want "`strcasecmp` is compared with -1"
        return 'before';
    }
    return strcmp($a, $b) > 0 ? 'after' : 'same';
}
"#,
    );
}

#[test]
fn impossible_length_check() {
    example(
        "impossible-length-check",
        r#"<?php
function check($items, $name)
{
    if (count($items) < 0) { // want "this comparison of `count` with 0 is always false"
        return 1;
    }
    if (strlen($name) >= 0) { // want "this comparison of `strlen` with 0 is always true"
        return 2;
    }
    if (0 > sizeof($items)) { // want "this comparison of `sizeof` with 0 is always false"
        return 3;
    }
    return count($items) > 0;
}
"#,
    );
}

#[test]
fn ignored_result() {
    example(
        "ignored-result",
        r#"<?php
function clean($name, $list)
{
    trim($name); // want "the result of `trim` is dropped"
    str_replace('a', 'b', $name); // want "the result of `str_replace` is dropped"
    array_merge($list, [1]); // want "the result of `array_merge` is dropped"
    $name = trim($name);
    sort($list);
    return $name;
}
"#,
    );
}

#[test]
fn sort_result_used() {
    example(
        "sort-result-used",
        r#"<?php
function ordered($items)
{
    $sorted = sort($items); // want "the result of `sort` is assigned, but it is a boolean"
    foreach (ksort($items) as $item) { // want "the result of `ksort` is iterated, but it is a boolean"
        echo $item;
    }
    usort($items, fn($a, $b) => $a <=> $b);
    return asort($items); // want "the result of `asort` is returned, but it is a boolean"
}
"#,
    );
}

#[test]
fn removed_function() {
    example(
        "removed-function",
        r#"<?php
function legacy($array, $db)
{
    while (list($k, $v) = each($array)) { // want "`each` was removed in PHP 8.0"
        echo $k, $v;
    }
    $r = mysql_query('SELECT 1', $db); // want "`mysql_query` was removed in PHP 7.0"
    if (function_exists('money_format')) {
        echo money_format('%i', 3);
    }
    return $r;
}

function create_function_like()
{
    return create_function('$a', 'return $a;'); // want "`create_function` was removed in PHP 8.0"
}
"#,
    );
}

#[test]
fn parse_str_without_result() {
    example(
        "parse-str-without-result",
        r#"<?php
function query($q)
{
    parse_str($q); // want "`parse_str` is called without a result array"
    parse_str($q, $values);
    return $values;
}
"#,
    );
}

#[test]
fn implode_argument_order() {
    example(
        "implode-argument-order",
        r#"<?php
function join_all($parts)
{
    $a = implode($parts, ', '); // want "`implode` gets the separator as its second argument"
    $b = implode(', ', $parts);
    $c = join(['x', 'y'], '-'); // want "`join` gets the separator as its second argument"
    return $a . $b . $c;
}
"#,
    );
}

#[test]
fn format_arguments() {
    example(
        "format-arguments",
        r#"<?php
function show($done, $total, $name)
{
    $a = sprintf('%s of %s', $done); // want "the format of `sprintf` takes 2 values, but 1 are given"
    printf('%d%% done', $done, $total); // want "the format of `printf` takes 1 values, but 2 are given"
    $b = sprintf('%1$s and %1$s', $name);
    $c = sprintf("%'.10d|%-5s", $done, $name);
    $d = sprintf($name, $done);
    return $a . $b . $c . $d;
}
"#,
    );
}

#[test]
fn regex_delimiter() {
    example(
        "regex-delimiter",
        r#"<?php
function valid($s)
{
    $a = preg_match('\d+$', $s); // want "the pattern of `preg_match` starts with a letter, digit or backslash instead of a delimiter"
    $b = preg_match('/^\d+$', $s); // want "the pattern of `preg_match` has no closing delimiter"
    $c = preg_replace('#a#i', 'b', $s);
    $d = preg_split('{\s+}', $s);
    $e = preg_match('/x/u', $s);
    return [$a, $b, $c, $d, $e];
}
"#,
    );
}

#[test]
fn regex_eval_modifier() {
    example(
        "regex-eval-modifier",
        r#"<?php
function upper($s)
{
    $a = preg_replace('/(\w+)/e', 'strtoupper("$1")', $s); // want "this pattern uses the `e` modifier"
    $b = preg_replace('/(\w+)/i', '$1', $s);
    return $a . $b;
}
"#,
    );
}

#[test]
fn assert_string_code() {
    example(
        "assert-string-code",
        r#"<?php
function check($x)
{
    assert('$x > 0'); // want "`assert` is given a string"
    assert($x > 0);
    assert($x > 0, 'x must be positive');
}
"#,
    );
}

#[test]
fn builtin_argument_count() {
    example(
        "builtin-argument-count",
        r#"<?php
$a = str_replace('a', 'b'); // want "`str_replace` takes at least 3 arguments, but is given 2"
$b = array_key_exists($key); // want "`array_key_exists` takes 2 arguments, but is given 1"
$c = strlen($s, 'utf-8'); // want "`strlen` takes 1 argument, but is given 2"
$d = in_array($needle, $haystack, true, 1); // want "`in_array` takes at most 3 arguments, but is given 4"
$e = str_replace('a', 'b', $s);
$f = max(...$values);
$g = json_decode(json: $text);
$h = sprintf('%s %s', $a, $b);
$i = $object->strlen($a, $b);
$j = App\strlen($a, $b);
$k = implode($parts);
"#,
    );
}

#[test]
fn builtin_argument_count_with_own_function() {
    example(
        "builtin-argument-count",
        r"<?php
namespace Legacy;

function strlen($a, $b) { return 0; }
$n = strlen($s, 'x');
",
    );
}
