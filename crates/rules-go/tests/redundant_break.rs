mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;
use tx0_go_rules::{pack_with, rules};
use tx0_rule::testing::run;

const EXAMPLE: &str = r#"package p

func f(n int, ch chan int) {
	switch n {
	case 1:
		n++
		break // want "this `break` is redundant"
	case 2:
		break
	case 3:
		for {
			n--
			break
		}
	case 4:
		if n > 0 {
			break
		}
		n = 0
	default:
		n = 1; break // want "redundant"
	}
loop:
	for {
		select {
		case <-ch:
			n++
			break loop
		case ch <- n:
			n--
			break // want "redundant"
		}
	}
}
"#;

#[test]
fn redundant_break() {
    example("redundant-break", EXAMPLE);
}

#[test]
fn the_fix_removes_the_statement_and_keeps_comments() {
    let before = "package p

func f(n int) {
	switch n {
	case 1:
		n++
		break
	case 2:
		n--
		break // done
	case 3:
		n = 0; break
	case 4:
		n = 1; break /* done */
	}
}
";
    let after = "package p

func f(n int) {
	switch n {
	case 1:
		n++
	case 2:
		n--
		// done
	case 3:
		n = 0;
	case 4:
		n = 1; break /* done */
	}
}
";
    let rule = rules().into_iter().find(|r| r.info().id == "tx0/go:redundant-break").expect("rule exists");
    assert_eq!(run(&pack_with(Vec::new()), rule.as_ref(), before).findings.len(), 4);
    let (text, applicabilities) = fixed("redundant-break", before);
    assert_eq!(text, after);
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
}
