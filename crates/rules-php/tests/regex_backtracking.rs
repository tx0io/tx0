mod common;

use common::example;

#[test]
fn regex_exponential_backtracking() {
    example(
        "regex-exponential-backtracking",
        r#"<?php
function check($s)
{
    $a = preg_match('/^(\w+\s?)*$/', $s); // want "exponential time"
    $b = preg_match('/^(\w+\s?)*$/x', $s);
    $c = preg_match('/^(\S+\s+)*x$/', $s);
    $d = preg_match('/^(\w++\s?)*$/', $s);
    return $a;
}
"#,
    );
}

#[test]
fn regex_backtracking_on_input() {
    example(
        "regex-backtracking-on-input",
        r#"<?php
function check()
{
    return preg_match('/^(\w+\s?)*$/', $_GET['name']); // want "request input from"
}
"#,
    );
}
