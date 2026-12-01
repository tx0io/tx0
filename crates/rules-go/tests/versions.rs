mod common;

use tx0_go_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::{Setup, run_in};

fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/go:{name}")).expect("rule exists")
}

/// Checks an annotated example and its variants under the `go` line `version`, that the
/// rule finds nothing from the version `fixed` on, and that it finds the same without a
/// version and without a `go.mod`, which stand for an old Go.
fn example_before(name: &str, version: &str, fixed: &str, text: &str) {
    common::example_as(name, &Setup { path: "a.go", project: Some(version), ..Setup::default() }, &[], text);
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    for later in [Some(fixed), Some("1.24.1")] {
        assert!(run_in(&pack, rule.as_ref(), text, later).findings.is_empty(), "{name} under {later:?}");
    }
    let expected = run_in(&pack, rule.as_ref(), text, Some(version)).findings.len();
    for unknown in [Some(""), None] {
        assert_eq!(
            run_in(&pack, rule.as_ref(), text, unknown).findings.len(),
            expected,
            "{name} under {unknown:?}"
        );
    }
}

#[test]
fn loop_variable_captured() {
    example_before(
        "loop-variable-captured",
        "1.21",
        "1.22",
        r#"package p

import (
	"sync"
	"testing"
)

func start(jobs []string, wg *sync.WaitGroup) {
	for _, job := range jobs {
		wg.Add(1)
		go func() {
			defer wg.Done()
			run(job) // want "`job` is shared by all iterations"
		}()
	}
	for i := 0; i < 3; i++ {
		defer func() { run(name(i)) }() // want "`i` is shared by all iterations"
	}
	for _, job := range jobs {
		go func(job string) { run(job) }(job)
	}
	for _, job := range jobs {
		job := job
		go func() { run(job) }()
	}
	for _, job := range jobs {
		func() { run(job) }()
	}
}

func TestJobs(t *testing.T, tests []struct{ name string }) {
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			t.Parallel()
			run(tt.name) // want "`tt` is shared by all iterations"
		})
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			run(tt.name)
		})
	}
}

func run(string)       {}
func name(int) string { return "" }
"#,
    );
}

#[test]
fn loop_variable_address() {
    example_before(
        "loop-variable-address",
        "1.20",
        "1.22",
        r#"package p

type item struct{ name string }

func pointers(items []item) ([]*item, *item, map[string]*item) {
	var ptrs []*item
	var last *item
	byName := map[string]*item{}
	for _, it := range items {
		ptrs = append(ptrs, &it) // want "`&it` is the same pointer in every iteration"
		last = &it // want "`&it` is the same pointer in every iteration"
		byName[it.name] = &it // want "`&it` is the same pointer in every iteration"
		p := &it
		use(p)
	}
	for i := range items {
		ptrs = append(ptrs, &items[i])
	}
	return ptrs, last, byName
}

func use(*item) {}
"#,
    );
}

#[test]
fn tick_leak() {
    example_before(
        "tick-leak",
        "1.22",
        "1.23",
        r#"package p

import "time"

func poll(done chan struct{}) {
	for range time.Tick(time.Second) { // want "the ticker of `time.Tick` is never stopped"
		select {
		case <-done:
			return
		default:
		}
	}
}

func main() {
	for range time.Tick(time.Second) {
	}
}
"#,
    );
}

#[test]
fn errorf_multiple_wrap() {
    example_before(
        "errorf-multiple-wrap",
        "1.19",
        "1.20",
        r#"package p

import (
	"errors"
	"fmt"
)

var errA = errors.New("a")
var errB = errors.New("b")

func both() error {
	return fmt.Errorf("%w: %w", errA, errB) // want "2 errors are wrapped, but this Go version wraps one"
}

func one() error {
	return fmt.Errorf("%w: %v", errA, errB)
}
"#,
    );
}
