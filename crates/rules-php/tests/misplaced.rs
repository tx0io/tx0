//! The rules about declarations, jumps and arguments in places where PHP rejects them.

mod common;

use common::example;

#[test]
fn strict_types_not_first() {
    example(
        "strict-types-not-first",
        r#"<?php
namespace App;
declare(strict_types=1); // want "`strict_types` must be declared before any other statement"
"#,
    );
    // A shebang line before `<?php` is not a statement. (Not an example: its variants put
    // text before the first line.)
    let rule = common::rule("strict-types-not-first");
    let pack = tx0_php_rules::pack_with(Vec::new());
    let shebang = "#!/usr/bin/env php\n<?php\ndeclare(strict_types=1);\n\necho 'ok';\n";
    assert!(tx0_rule::testing::run(&pack, rule.as_ref(), shebang).findings.is_empty());
}

#[test]
fn duplicate_captured_variable() {
    example(
        "duplicate-captured-variable",
        r#"<?php
$f = function ($a) use ($b, $b) { // want "`$b` is captured twice"
    return $a + $b;
};
$g = function ($a) use ($b) {
    return $a + $b;
};
"#,
    );
}

#[test]
fn self_outside_class() {
    example(
        "self-outside-class",
        r#"<?php
function limit()
{
    return self::LIMIT; // want "`self` has no class to refer to here"
}
class Box
{
    const LIMIT = 1;
    public function limit()
    {
        return self::LIMIT;
    }
}
$f = function () {
    return static::LIMIT;
};
"#,
    );
}

#[test]
fn jump_outside_loop() {
    example(
        "jump-outside-loop",
        r#"<?php
function each_item($items)
{
    array_walk($items, function ($item) {
        if (!$item) {
            continue; // want "there is no loop or `switch` to leave"
        }
    });
    foreach ($items as $item) {
        if (!$item) {
            continue 2; // want "there are only 1 loops to leave, not 2"
        }
        break;
    }
}
"#,
    );
}

#[test]
fn invalid_named_arguments() {
    example(
        "invalid-named-arguments",
        r#"<?php
$a = str_pad(string: 'x', length: 3, length: 4); // want "`length` is passed twice"
$b = str_pad(string: 'x', length: 3);
"#,
    );
}
