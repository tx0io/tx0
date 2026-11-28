//! Every PHP rule on long operator chains: the parser builds left-associative chains in a
//! loop, so a chain of n operands is a tree n levels deep. A rule that recurses once per
//! level would overflow the stack, and one that looks at the whole chain for every operator
//! would take quadratic time.

use std::thread;
use std::time::{Duration, Instant};

use tx0_config::{Effective, Level};
use tx0_rule::{Rule, analyze};

const TERMS: usize = 5_000;

/// Far smaller than the stack the checker gives its workers.
const STACK: usize = 256 << 10;

fn effective(rule: &dyn Rule) -> Effective {
    let info = rule.info();
    Effective {
        rule: info.id.clone(),
        level: if info.level == Level::Off { Level::Warning } else { info.level },
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    }
}

fn chain(operand: &str, operator: &str) -> String {
    let parts: Vec<&str> = std::iter::repeat_n(operand, TERMS).collect();
    parts.join(&format!(" {operator} "))
}

#[test]
fn php_rules_survive_long_chains() {
    let pack = tx0_php_rules::pack();
    let mut texts: Vec<(String, String)> = Vec::new();
    for op in ["+", ".", "==", "!=", "===", "&&", "||", "and", "??", "|", "<", "?:"] {
        let body =
            format!("<?php\nfunction f($a, $b)\n{{\n    $c = {};\n    return $c;\n}}\n", chain("$a", op));
        texts.push((format!("`{op}` chain"), body));
    }
    let mut assign = String::from("<?php\nfunction g($a)\n{\n    $x = '';\n");
    for _ in 0..TERMS {
        assign.push_str("    $x .= $a;\n");
    }
    assign.push_str("    echo $x;\n}\n");
    texts.push(("appends".into(), assign));
    texts.push(("method calls".into(), format!("<?php\n$x = $a{};\n", "->b()".repeat(TERMS))));
    texts.push(("indexes".into(), format!("<?php\n$x = $a{};\n", "[0]".repeat(TERMS))));
    let mut slow = Vec::new();
    for rule in &pack.rules {
        let effective = effective(rule.as_ref());
        let rules = [(rule.as_ref(), &effective)];
        for (name, text) in &texts {
            let start = Instant::now();
            thread::scope(|scope| {
                let worker = thread::Builder::new()
                    .stack_size(STACK)
                    .spawn_scoped(scope, || {
                        let _ = analyze(&pack, &rules, "deep.php", text);
                    })
                    .expect("spawn a worker");
                assert!(worker.join().is_ok(), "{}: {name}", rule.info().id);
            });
            let took = start.elapsed();
            if took >= Duration::from_secs(5) {
                slow.push(format!("{}: {name} took {took:?}", rule.info().id));
            }
        }
    }
    assert!(slow.is_empty(), "{}", slow.join("\n"));
}
