//! The checks across calls and files, on small projects.

use tx0_go_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::check_project_example;

fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/go:{name}")).expect("rule exists")
}

fn project(name: &str, files: &[(&str, &str)]) {
    let rule = rule(name);
    check_project_example(&[pack_with(Vec::new())], rule.as_ref(), files);
}

#[test]
fn division_by_zero_across_calls() {
    project(
        "division-by-zero-across-calls",
        &[
            (
                "stats/stats.go",
                r"package stats

func Average(total, count int) int {
	return total / count
}

func Checked(total, count int) int {
	if count == 0 {
		return 0
	}
	return total / count
}

func Ratio(a, b float64) float64 {
	return a / b
}

func Scaled(total, count int) int {
	return Average(total, count) * 2
}

var disabled bool

func Buckets(n int) int {
	if disabled {
		return 0
	}
	return n / 10
}

func pow10(n int) int {
	switch n {
	case 1:
		return 10
	case 2:
		return 100
	}
	return 0
}

func Scale(v, n int) int {
	if n < 1 || n > 2 {
		return v
	}
	return v / pow10(n)
}
",
            ),
            (
                "report/report.go",
                r#"package report

import "example.com/app/stats"

func Report(total int) int {
	a := stats.Average(total, 0) // want "`stats.Average` divides by its second argument, which is 0 here"
	b := stats.Checked(total, 0)
	c := stats.Scaled(total, 0) // want "`stats.Scaled` divides by its second argument, which is 0 here"
	d := int(stats.Ratio(1, 0))
	e := stats.Average(total, 4)
	n := stats.Buckets(total)
	f := total / n // want "`n` divides here, and `stats.Buckets` can return 0"
	return a + b + c + d + e + f
}
"#,
            ),
        ],
    );
}

#[test]
fn index_out_of_bounds_across_calls() {
    project(
        "index-out-of-bounds-across-calls",
        &[(
            "find/find.go",
            r#"package find

import "strings"

func index(xs []string, s string) int {
	for i, x := range xs {
		if x == s {
			return i
		}
	}
	return -1
}

func at(xs []int, i int) int {
	return xs[i]
}

func atChecked(xs []int, i int) int {
	if i >= len(xs) {
		return 0
	}
	return xs[i]
}

func Use(names []string, values []int) int {
	k := index(names, "x")
	_ = names[k] // want "`k` is used as an index here, and `index` can return -1"
	j := index(names, "y")
	if j >= 0 {
		_ = names[j]
	}
	a := at(values, len(values)) // want "`at` indexes its first argument with its second, which is the length of the array here"
	b := at(values, len(values)-1)
	c := atChecked(values, len(values))
	d := at(values, -1) // want "`at` uses its second argument as an index, and it is negative here"
	line := names[0]
	host := line[:strings.Index(line, ":")] // want "the result of `strings.Index` is used as an index here, and it can be -1"
	if i := strings.IndexByte(line, '/'); i >= 0 {
		host = line[i:]
	}
	if strings.Count(line, "=") == 1 {
		host = line[:strings.Index(line, "=")]
	}
	at := strings.LastIndex(line, "@")
	user := line[at+1:]
	_, _ = host, user
	m := map[int]int{}
	_ = m[index(names, "z")]
	return a + b + c + d
}
"#,
        )],
    );
}
