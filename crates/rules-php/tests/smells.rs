//! The rules about code that works but is harder to read, change or trust than needed.

mod common;

use common::{example, example_where_comments_matter};

#[test]
fn error_suppression() {
    example(
        "error-suppression",
        r#"<?php
function read($path)
{
    $text = @file_get_contents($path); // want "the errors of `file_get_contents($path)` are silenced"
    return $text === false ? '' : $text;
}
"#,
    );
}

#[test]
fn switch_without_default() {
    example(
        "switch-without-default",
        r#"<?php
function name($n)
{
    switch ($n) { // want "this switch has no default case"
        case 1:
            return 'one';
    }
    switch ($n) {
        case 1:
            return 'one';
        default:
            return 'many';
    }
}
"#,
    );
}

#[test]
fn empty_catch() {
    example_where_comments_matter(
        "empty-catch",
        r#"<?php
function run()
{
    try {
        work();
    } catch (RuntimeException $e) {} // want "this catch of `RuntimeException` swallows the error"
    try {
        work();
    } catch (LogicException $e) {
        // Nothing to do: the work is optional.
    }
}
"#,
    );
}

#[test]
fn rethrow_only_catch() {
    example(
        "rethrow-only-catch",
        r#"<?php
function run()
{
    try {
        work();
    } catch (RuntimeException $e) { throw $e; } // want "this catch only rethrows the exception"
    try {
        work();
    } catch (LogicException $e) {
        throw $e;
    } catch (Exception $e) {
        log_it($e);
    }
}
"#,
    );
}

#[test]
fn redundant_boolean_conditional() {
    example(
        "redundant-boolean-conditional",
        r#"<?php
function flags($a, $b)
{
    $x = $a > $b ? true : false; // want "this conditional picks between `true` and `false`"
    $y = $a ? false : true; // want "this conditional picks between `true` and `false`"
    $z = $a ? 'yes' : 'no';
    return [$x, $y, $z];
}
"#,
    );
}

#[test]
fn boolean_literal_comparison() {
    example(
        "boolean-literal-comparison",
        r#"<?php
function check($done, $pos)
{
    if ($done == true) { // want "a value is compared with a boolean literal"
        return 1;
    }
    if ($done === true) { // want "a value is compared with a boolean literal"
        return 2;
    }
    return $pos === false;
}
"#,
    );
}

#[test]
fn collapsible_if() {
    example(
        "collapsible-if",
        r#"<?php
function check($a, $b)
{
    if ($a) {
        if ($b) { // want "this if could be joined with the if around it"
            go();
        }
    }
    if ($a) {
        if ($b) {
            go();
        }
        stop();
    }
}
"#,
    );
}

#[test]
fn else_after_jump() {
    example(
        "else-after-jump",
        r#"<?php
function sign($n)
{
    if ($n < 0) {
        return -1;
    } else { // want "this else follows a branch that always leaves"
        $n = abs($n);
    }
    if ($n > 9) {
        $n = 9;
    } else {
        $n = 0;
    }
    return $n;
}
"#,
    );
}

#[test]
fn nested_conditional() {
    example(
        "nested-conditional",
        r#"<?php
function size($n)
{
    return $n > 10 ? 'big' : ($n > 5 ? 'medium' : 'small'); // want "this conditional expression is nested in another"
}
"#,
    );
}

#[test]
fn loose_equality() {
    example(
        "loose-equality",
        r#"<?php
function same($a, $b)
{
    if ($a == $b) { // want "`==` converts types before comparing"
        return true;
    }
    return $a !== $b;
}
"#,
    );
}

#[test]
fn loose_search() {
    example(
        "loose-search",
        r#"<?php
function has($value, $list)
{
    $a = in_array($value, $list); // want "`in_array` compares loosely"
    $b = in_array($value, $list, true);
    $c = array_search($value, $list); // want "`array_search` compares loosely"
    return [$a, $b, $c];
}
"#,
    );
}

#[test]
fn global_statement() {
    example(
        "global-statement",
        r#"<?php
global $setup;

function connect()
{
    global $db; // want "this function uses global variables"
    return $db;
}
"#,
    );
}

#[test]
fn goto_statement() {
    example(
        "goto-statement",
        r#"<?php
function retry()
{
    start:
    if (attempt()) {
        goto start; // want "`goto` jumps to a label"
    }
}
"#,
    );
}

#[test]
fn exit_in_function() {
    example(
        "exit-in-function",
        r#"<?php
function fail($message)
{
    echo $message;
    exit(1); // want "this function ends the whole program"
}

if (!$ok) {
    die('stopped');
}
"#,
    );
}

#[test]
fn var_property() {
    example(
        "var-property",
        r#"<?php
class Legacy
{
    var $name; // want "this property is declared with `var`"
    public $size;
}
"#,
    );
}

#[test]
fn long_array_syntax() {
    example(
        "long-array-syntax",
        r#"<?php
$a = array(1, 2, 3); // want "this array uses the long syntax"
$b = [1, 2, 3];
"#,
    );
}

#[test]
fn uppercase_literal() {
    example(
        "uppercase-literal",
        r#"<?php
$a = TRUE; // want "`TRUE` is written in uppercase"
$b = Null; // want "`Null` is written in uppercase"
$c = false;
"#,
    );
}

#[test]
fn closing_tag_at_end() {
    let pack = tx0_php_rules::pack_with(Vec::new());
    let rule = common::rule("closing-tag-at-end");
    let count = |text: &str| tx0_rule::testing::run(&pack, rule.as_ref(), text).findings.len();
    assert_eq!(count("<?php\nfunction helper()\n{\n    return 1;\n}\n?>\n"), 1);
    assert_eq!(count("<?php\nfunction helper()\n{\n    return 1;\n}\n"), 0);
    assert_eq!(count("<?php $title = 'x'; ?>\n<h1><?= $title ?></h1>\n"), 0);
}

#[test]
fn dollar_brace_interpolation() {
    example(
        "dollar-brace-interpolation",
        r#"<?php
function greet($name)
{
    $a = "Hello ${name}"; // want "`${...}` interpolation is deprecated"
    $b = "Hello {$name}";
    return $a . $b;
}
"#,
    );
}

#[test]
fn count_in_loop_condition() {
    example(
        "count-in-loop-condition",
        r#"<?php
function walk($items)
{
    for ($i = 0; $i < count($items); $i++) { // want "`count` runs again before every iteration"
        echo $items[$i];
    }
    for ($i = 0, $n = count($items); $i < $n; $i++) {
        echo $items[$i];
    }
}
"#,
    );
}

#[test]
fn empty_block() {
    example_where_comments_matter(
        "empty-block",
        r#"<?php
function check($a, $items)
{
    if ($a) {} // want "this body is empty"
    foreach ($items as $item) {} // want "this body is empty"
    if ($a) {
        // Waiting for the new API.
    }
    while (next_item()) {
        work();
    }
}
"#,
    );
}

#[test]
fn constant_condition() {
    example(
        "constant-condition",
        r#"<?php
function debug($x)
{
    if (false) { // want "the condition is the literal `false`"
        dump($x);
    }
    while (true) {
        break;
    }
    if ($x) {
        return 1;
    }
}
"#,
    );
}

#[test]
fn todo_comment() {
    example_where_comments_matter(
        "todo-comment",
        r#"<?php
function work()
{
    // TODO: handle the empty case // want "this comment marks unfinished work with TODO"
    return 1;
}
"#,
    );
}

#[test]
fn commented_out_code() {
    example_where_comments_matter(
        "commented-out-code",
        r#"<?php
function total($items)
{
    // $sum = compute($items); // want "this comment holds code"
    // Count what is left.
    return count($items);
}
"#,
    );
}
