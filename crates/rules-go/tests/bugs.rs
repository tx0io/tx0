//! Rules about errors, contexts, channels, constants and other code that does not do what
//! it says.

mod common;

use common::example;

#[test]
fn errors_is_swapped() {
    example(
        "errors-is-swapped",
        r#"package p

import (
	"errors"
	"io"
)

var ErrNotFound = errors.New("not found")

func check(err error) bool {
	if errors.Is(ErrNotFound, err) { // want "the sentinel is the first argument of `errors.Is`, so a wrapped error is never found"
		return true
	}
	return errors.Is(err, io.EOF) || errors.Is(io.EOF, err) // want "the sentinel is the first argument of `errors.Is`, so a wrapped error is never found"
}
"#,
    );
}

#[test]
fn errors_is_nil() {
    example(
        "errors-is-nil",
        r#"package p

import "errors"

func ok(err error) bool {
	return errors.Is(err, nil) // want "`errors.Is(err, nil)` is only `err == nil`"
}
"#,
    );
}

#[test]
fn nil_context_key() {
    example(
        "nil-context-key",
        r#"package p

import "context"

type key struct{}

func with(ctx context.Context, v string) context.Context {
	ctx = context.WithValue(ctx, key{}, v)
	return context.WithValue(ctx, nil, v) // want "a nil key makes `context.WithValue` panic"
}
"#,
    );
}

#[test]
fn error_not_last_result() {
    example(
        "error-not-last-result",
        r#"package p

func load() (error, int) { // want "the error is not the last result"
	return nil, 0
}

func fine() (int, error) {
	return 0, nil
}

func named() (err error, n int) { // want "the error is not the last result"
	return
}
"#,
    );
}

#[test]
fn nil_error_wrapped() {
    example(
        "nil-error-wrapped",
        r#"package p

import "fmt"

func parse(name string, err error) error {
	if err == nil {
		return fmt.Errorf("parse %s: %w", name, err) // want "`err` is nil here, so nothing is wrapped"
	}
	if err != nil {
		return fmt.Errorf("parse %s: %w", name, err)
	}
	return nil
}
"#,
    );
}

#[test]
fn cond_wait_outside_loop() {
    example(
        "cond-wait-outside-loop",
        r#"package p

import "sync"

type queue struct {
	mu    sync.Mutex
	cond  *sync.Cond
	items []int
}

func (q *queue) pop() int {
	q.mu.Lock()
	defer q.mu.Unlock()
	if len(q.items) == 0 {
		q.cond.Wait() // want "`Wait` may return before the condition holds"
	}
	for len(q.items) == 0 {
		q.cond.Wait()
	}
	item := q.items[0]
	q.items = q.items[1:]
	return item
}
"#,
    );
}

#[test]
fn duration_times_duration() {
    example(
        "duration-times-duration",
        r#"package p

import "time"

func wait(timeout time.Duration, seconds int) {
	time.Sleep(timeout * time.Second) // want "`timeout` is already a duration; the unit scales it again"
	time.Sleep(time.Duration(seconds) * time.Second)
	time.Sleep(timeout)
}
"#,
    );
}

#[test]
fn zero_time_comparison() {
    example(
        "zero-time-comparison",
        r#"package p

import "time"

func unset(t time.Time) bool {
	if t == (time.Time{}) { // want "the comparison also compares location and clock reading"
		return true
	}
	return t.IsZero()
}
"#,
    );
}

#[test]
fn channel_closed_twice() {
    example(
        "channel-closed-twice",
        r#"package p

func stop(done chan struct{}, out chan int) {
	close(done)
	close(out)
	out <- 1 // want "the channel was closed above; sending on it panics"
	close(done) // want "the channel was closed above; closing it again panics"
}

func reopen(done chan struct{}) {
	close(done)
	done = make(chan struct{})
	close(done)
}
"#,
    );
}

#[test]
fn nil_map_write() {
    example(
        "nil-map-write",
        r#"package p

func count(words []string) map[string]int {
	var counts map[string]int
	counts["total"] = len(words) // want "`counts` is nil here; writing to it panics"
	var seen map[string]bool
	seen = make(map[string]bool)
	seen["a"] = true
	return counts
}
"#,
    );
}

#[test]
fn nil_map_write_in_branches_and_fields() {
    example(
        "nil-map-write",
        r#"package p

type registry struct {
	clients map[string]int
	name    string
}

func branch(c bool, words []string) map[string]int {
	var out map[string]int
	if c {
		out["k"] = 1 // want "`out` is nil here; writing to it panics"
	}
	var all map[string]int
	for _, w := range words {
		all[w]++ // want "`all` is nil here; writing to it panics"
	}
	var made map[string]int
	if c {
		made = map[string]int{}
		made["k"] = 1
	}
	var checked map[string]int
	if checked == nil {
		checked = map[string]int{}
	}
	checked["k"] = 1
	return out
}

func fields(u string) *registry {
	var x registry
	x.clients["a"] = 1 // want "`x.clients` is nil here; writing to it panics"
	r := &registry{name: "main"}
	r.clients[u] = 2 // want "`r.clients` is nil here; writing to it panics"
	full := &registry{clients: map[string]int{}}
	full.clients[u] = 3
	other := &registry{}
	other.init()
	other.clients[u] = 4
	return r
}

func (r *registry) init() { r.clients = map[string]int{} }
"#,
    );
}

#[test]
fn untyped_constant_in_group() {
    example(
        "untyped-constant-in-group",
        r#"package p

type Color int

const (
	Red   Color = 1
	Green       = 2 // want "`Green` is untyped, unlike the first constant of the group"
	Blue  Color = 3
)

const (
	A Color = iota
	B
	C
)
"#,
    );
}

#[test]
fn unknown_goos_value() {
    example(
        "unknown-goos-value",
        r#"package p

import "runtime"

func native() bool {
	if runtime.GOOS == "macos" { // want "`runtime.GOOS` is never `macos`"
		return true
	}
	return runtime.GOOS == "darwin" || runtime.GOARCH != "x86_64" // want "`runtime.GOARCH` is never `x86_64`"
}
"#,
    );
}

#[test]
fn integer_division_to_zero() {
    example(
        "integer-division-to-zero",
        r#"package p

func ratios(n int) (float64, int, float64) {
	half := 1 / 2 // want "`1 / 2` is an integer division and gives 0"
	return float64(half), n / 2, 1.0 / 2
}
"#,
    );
}

#[test]
fn replacer_odd_arguments() {
    example(
        "replacer-odd-arguments",
        r#"package p

import "strings"

var bad = strings.NewReplacer("<", "&lt;", ">") // want "3 strings do not form pairs; `NewReplacer` panics"

var good = strings.NewReplacer("<", "&lt;", ">", "&gt;")
"#,
    );
}

#[test]
fn finalizer_keeps_object() {
    example(
        "finalizer-keeps-object",
        r#"package p

import (
	"os"
	"runtime"
)

func track(f *os.File) {
	runtime.SetFinalizer(f, func(*os.File) {
		f.Close() // want "the finalizer keeps `f` reachable, so it never runs"
	})
	runtime.SetFinalizer(f, func(g *os.File) { g.Close() })
}
"#,
    );
}

#[test]
fn value_receiver_field_write() {
    example(
        "value-receiver-field-write",
        r#"package p

type Counter struct{ n int }

func (c Counter) Inc() {
	c.n++ // want "`c.n` is changed on a copy of the receiver"
}

func (c Counter) With(n int) Counter {
	c.n = n
	return c
}

func (c *Counter) Add(n int) {
	c.n += n
}
"#,
    );
}

#[test]
fn break_in_select_loop() {
    example(
        "break-in-select-loop",
        r#"package p

func run(done chan struct{}, in chan int) {
	for {
		select {
		case <-done:
			break // want "this `break` leaves the `select`; the loop around it goes on"
		case v := <-in:
			_ = v
		}
	}
}

func labeled(done chan struct{}) {
loop:
	for {
		select {
		case <-done:
			break loop
		}
	}
}
"#,
    );
}

#[test]
fn removes_system_directory() {
    example(
        "removes-system-directory",
        r#"package p

import "os"

func clean(dir string) {
	os.RemoveAll(os.TempDir()) // want "`os.TempDir()` is shared; removing it deletes the files of other programs"
	os.RemoveAll(dir)
}
"#,
    );
}
