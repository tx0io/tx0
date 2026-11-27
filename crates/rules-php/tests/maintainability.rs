//! The maintainability metrics, with their maximums lowered by configuration where the
//! default would need a long example.

mod common;

use std::collections::BTreeMap;

use tx0_config::{Effective, Level, ParamValue};
use tx0_diagnostics::suppress::Date;
use tx0_php_rules::pack_with;
use tx0_rule::check_file;

/// The messages of `rule` on `text` with the integer parameter `max` set.
fn findings(name: &str, max: i64, text: &str) -> Vec<String> {
    let rule = common::rule(name);
    let pack = pack_with(Vec::new());
    let effective = Effective {
        rule: rule.info().id.clone(),
        level: Level::Warning,
        params: BTreeMap::from([("max".to_owned(), ParamValue::Integer(max))]),
        because: Vec::new(),
    };
    let report = check_file(
        &pack,
        &[(rule.as_ref(), &effective)],
        "example.php",
        text,
        Date { year: 2026, month: 1, day: 1 },
    );
    report.findings.into_iter().map(|f| f.message).collect()
}

const CODE: &str = r"<?php
function short($a)
{
    return $a;
}

function busy($a, $b, $c, $d)
{
    if ($a && $b || $c) {
        foreach ($d as $x) {
            while ($x > 0) {
                if ($x % 2) {
                    return 1;
                }
                $x--;
            }
        }
    } elseif ($b) {
        return 2;
    }
    $f = fn($y) => $y ?? 0;
    return $a ? 3 : 4;
}

class Small
{
    public function one() {}
    public function two() {}
    public function three() {}
}
";

#[test]
fn function_length() {
    assert_eq!(findings("function-length", 5, CODE), ["`busy` has 16 lines of code, more than 5"]);
    assert!(findings("function-length", 100, CODE).is_empty());
}

#[test]
fn parameter_count() {
    assert_eq!(findings("parameter-count", 3, CODE), ["`busy` has 4 parameters, more than 3"]);
    let promoted =
        "<?php\nclass A\n{\n    public function __construct(private $a, private $b, private $c, $d) {}\n}\n";
    assert!(findings("parameter-count", 3, promoted).is_empty());
}

#[test]
fn nesting_depth() {
    assert_eq!(
        findings("nesting-depth", 3, CODE),
        ["control structures in `busy` are nested 4 deep, more than 3"]
    );
    assert!(findings("nesting-depth", 4, CODE).is_empty());
}

#[test]
fn cyclomatic_complexity() {
    // if, &&, ||, foreach, while, if, elseif, conditional: 1 + 8.
    assert_eq!(findings("cyclomatic-complexity", 5, CODE), ["`busy` has 9 paths, more than 5"]);
    assert!(findings("cyclomatic-complexity", 15, CODE).is_empty());
}

#[test]
fn boolean_expression_complexity() {
    assert_eq!(
        findings("boolean-expression-complexity", 1, CODE),
        ["this expression has 2 logical operators, more than 1"]
    );
    assert!(findings("boolean-expression-complexity", 4, CODE).is_empty());
}

#[test]
fn file_length() {
    assert_eq!(findings("file-length", 10, CODE), ["the file has 28 lines of code, more than 10"]);
    assert!(findings("file-length", 1000, CODE).is_empty());
}

#[test]
fn return_count() {
    assert_eq!(findings("return-count", 2, CODE), ["`busy` has 3 return statements, more than 2"]);
}

#[test]
fn method_count() {
    assert_eq!(findings("method-count", 2, CODE), ["this class has 3 methods, more than 2"]);
}
