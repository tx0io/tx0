mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn time_sub_now() {
    example(
        "time-sub-now",
        r#"package p

import (
	"time"
	clock "time"
)

type stamp struct{ time.Time }

func elapsed(start time.Time, deadline time.Time, s stamp, d time.Duration) time.Duration {
	a := time.Now().Sub(start) // want "this can be written as `time.Since(start)`"
	b := deadline.Sub(clock.Now()) // want "this can be written as `clock.Until(deadline)`"
	c := (time.Now()).Sub(start.Add(d)) // want "this can be written as `time.Since(start.Add(d))`"
	e := s.Sub(time.Now())
	f := start.Sub(deadline)
	g := time.Now().Add(d).Sub(start)
	return a + b + c + e + f + g
}

func shadowed(start time.Time) time.Duration {
	time := fake{}
	return time.Now().Sub(start)
}

type fake struct{}

func (fake) Now() fake               { return fake{} }
func (fake) Sub(time.Time) time.Duration { return 0 }
"#,
    );
}

#[test]
fn fixes_call_since_and_until() {
    let cases = [
        ("time.Now().Sub(t)", "time.Since(t)", Applicability::Unsafe),
        ("time.Now().Sub(s.t)", "time.Since(s.t)", Applicability::Unsafe),
        ("time.Now().Sub(next())", "time.Since(next())", Applicability::Unsafe),
        ("t.Sub(time.Now())", "time.Until(t)", Applicability::Unsafe),
    ];
    for (before, after, applicability) in cases {
        let wrap = |body: &str| {
            format!("package p\n\nimport \"time\"\n\nfunc f(t time.Time) {{\n\t_ = {body}\n}}\n")
        };
        assert_eq!(fixed("time-sub-now", &wrap(before)), (wrap(after), vec![applicability]), "{before}");
    }
}
