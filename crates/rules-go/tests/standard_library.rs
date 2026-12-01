mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn decimal_file_mode() {
    example(
        "decimal-file-mode",
        r#"package p

import "os"

func f(path string, data []byte) error {
	if err := os.WriteFile(path, data, 644); err != nil { // want "the mode `644` is decimal, which is 0o1204 in octal"
		return err
	}
	if err := os.MkdirAll(path, 0755); err != nil {
		return err
	}
	if err := os.Chmod(path, 420); err != nil {
		return err
	}
	_ = os.FileMode(600) // want "the mode `600` is decimal"
	return os.Mkdir(path, 0o700)
}
"#,
    );
    let text = "package p\n\nimport \"os\"\n\nvar m = os.FileMode(755)\n";
    let after = "package p\n\nimport \"os\"\n\nvar m = os.FileMode(0o755)\n";
    assert_eq!(
        fixes::fixed_on("decimal-file-mode", "1.21", text),
        (after.to_owned(), vec![Applicability::Unsafe])
    );
    // Before Go 1.13, and without a `go.mod`, the octal number gets a leading 0.
    let old = "package p\n\nimport \"os\"\n\nvar m = os.FileMode(0755)\n";
    assert_eq!(fixed("decimal-file-mode", text), (old.to_owned(), vec![Applicability::Unsafe]));
}

#[test]
fn invalid_strconv_size() {
    example(
        "invalid-strconv-size",
        r#"package p

import "strconv"

func f(s string, n int64) {
	_, _ = strconv.ParseInt(s, 10, 128) // want "does not accept the bit size 128"
	_, _ = strconv.ParseUint(s, 1, 64) // want "does not accept the base 1"
	_, _ = strconv.ParseInt(s, 0, 0)
	_, _ = strconv.ParseInt(s, 36, 7)
	_, _ = strconv.ParseFloat(s, 16) // want "has no bit size 16 and takes it as 64"
	_, _ = strconv.ParseFloat(s, 32)
	_ = strconv.FormatInt(n, 37) // want "`strconv.FormatInt` panics for the base 37"
	_ = strconv.FormatInt(n, 16)
}
"#,
    );
}

#[test]
fn find_all_count_zero() {
    example(
        "find-all-count-zero",
        r#"package p

import "regexp"

var digits = regexp.MustCompile(`\d+`)

func f(s string) ([]string, [][]int) {
	all := digits.FindAllString(s, 0) // want "`FindAllString` with a count of 0 never returns a match"
	_ = digits.FindAllString(s, -1)
	return all, digits.FindAllStringIndex(s, 0) // want "`FindAllStringIndex` with a count of 0"
}
"#,
    );
}

#[test]
fn uncatchable_signal() {
    example(
        "uncatchable-signal",
        r#"package p

import (
	"os"
	"os/signal"
	"syscall"
)

func f() chan os.Signal {
	c := make(chan os.Signal, 1)
	signal.Notify(c, os.Interrupt, os.Kill) // want "`os.Kill` cannot be caught"
	signal.Notify(c, syscall.SIGTERM, syscall.SIGSTOP) // want "`syscall.SIGSTOP` cannot be caught"
	signal.Ignore(syscall.SIGKILL) // want "`syscall.SIGKILL` cannot be caught"
	signal.Notify(c, syscall.SIGHUP)
	return c
}
"#,
    );
}

#[test]
fn random_range_one() {
    example(
        "random-range-one",
        r#"package p

import "math/rand"

func f() bool {
	if rand.Intn(1) == 0 { // want "`rand.Intn(1)` always returns 0"
		return true
	}
	return rand.Intn(2) == 0 || rand.Int63n(1) > 0 // want "`rand.Int63n(1)` always returns 0"
}
"#,
    );
}

#[test]
fn unmarshal_non_pointer() {
    example(
        "unmarshal-non-pointer",
        r#"package p

import (
	"encoding/json"
	"io"
)

type config struct{ Name string }

type handle *config

func f(data []byte, r io.Reader, h handle) error {
	var c config
	if err := json.Unmarshal(data, c); err != nil { // want "`c` is not a pointer"
		return err
	}
	m := map[string]any{}
	if err := json.NewDecoder(r).Decode(m); err != nil { // want "`m` is not a pointer"
		return err
	}
	var v any
	if err := json.Unmarshal(data, v); err != nil {
		return err
	}
	if err := json.Unmarshal(data, h); err != nil {
		return err
	}
	return json.Unmarshal(data, &c)
}
"#,
    );
}

#[test]
fn misdeclared_standard_method() {
    example(
        "misdeclared-standard-method",
        r#"package p

import "io"

type kind int

func (k kind) MarshalJSON() string { // want "`MarshalJSON` does not have the signature `MarshalJSON() ([]byte, error)`"
	return ""
}

func (k *kind) UnmarshalJSON(data []byte) error {
	return nil
}

func (k kind) WriteTo(w io.Writer) error { // want "`WriteTo` does not have the signature `WriteTo(io.Writer) (int64, error)`"
	return nil
}

func (k kind) ReadFrom(r io.Reader) (n int64, err error) {
	return 0, nil
}

func (k kind) ReadByte() byte { // want "`ReadByte` does not have the signature"
	return 0
}
"#,
    );
}

#[test]
fn defer_evaluates_now() {
    example(
        "defer-evaluates-now",
        r#"package p

import (
	"log"
	"time"
)

func f() {
	start := time.Now()
	defer log.Printf("took %v", time.Since(start)) // want "`time.Since(start)` is evaluated when `defer` runs"
	defer observe(time.Now().Sub(start).Seconds()) // want "`time.Now().Sub(start)` is evaluated when `defer` runs"
	defer func() { log.Printf("took %v", time.Since(start)) }()
	defer observe(1)
}

func observe(float64) {}
"#,
    );
}

#[test]
fn slog_unpaired_argument() {
    example(
        "slog-unpaired-argument",
        r#"package p

import (
	"context"
	"log/slog"
)

func f(ctx context.Context, path string, size int, attrs []any) {
	slog.Info("saved", "path", path, "size") // want "the key `size` has no value after it"
	slog.Info("saved", "path", path, "size", size)
	slog.InfoContext(ctx, "saved", slog.String("path", path), "size") // want "the key `size` has no value"
	slog.Warn("saved", attrs...)
	slog.Error("failed", "path", path, slog.Int("size", size))
}
"#,
    );
}

#[test]
fn invalid_regexp() {
    example(
        "invalid-regexp",
        r#"package p

import "regexp"

var (
	id     = regexp.MustCompile(`(?<=id=)\d+`) // want "lookaround is not supported"
	word   = regexp.MustCompile(`^\w+$`)
	pair   = regexp.MustCompile(`(a)\1`) // want "backreferences are not supported"
	open   = regexp.MustCompile("(ab") // want "a `(` without a matching `)`"
	lazy   = regexp.MustCompile(`a+?b*?`)
	named  = regexp.MustCompile(`(?P<year>\d{4})-(?i:x)`)
)
"#,
    );
}

#[test]
fn error_text_comparison() {
    example(
        "error-text-comparison",
        r#"package p

import "errors"

var errMissing = errors.New("missing")

func f(err error) bool {
	if err.Error() == "record not found" { // want "an error is identified by its message"
		return true
	}
	return errors.Is(err, errMissing) || err.Error() != "" // want "an error is identified by its message"
}
"#,
    );
}

#[test]
fn discarded_query_edit() {
    example(
        "discarded-query-edit",
        r#"package p

import "net/url"

func f(u *url.URL) string {
	u.Query().Set("page", "2") // want "`Set` changes a copy made by `u.Query()`, which is dropped"
	q := u.Query()
	q.Set("page", "2")
	u.RawQuery = q.Encode()
	return u.String()
}
"#,
    );
}

#[test]
fn benchmark_n_assigned() {
    example(
        "benchmark-n-assigned",
        r#"package p

import "testing"

func BenchmarkParse(b *testing.B) {
	b.N = 1000 // want "`b.N` is set by the testing package"
	for i := 0; i < b.N; i++ {
		b.N++ // want "`b.N` is set by the testing package"
	}
}

type counter struct{ N int }

func g(b *counter) {
	b.N = 3
}
"#,
    );
}

#[test]
fn double_lock() {
    example(
        "double-lock",
        r#"package p

import "sync"

type store struct {
	mu    sync.Mutex
	items []int
}

func (s *store) add(v int) {
	s.mu.Lock()
	n := len(s.items)
	s.mu.Lock() // want "`s.mu` is locked again while it is held"
	s.items = append(s.items[:n], v)
	s.mu.Unlock()
}

func (s *store) reset() {
	s.mu.Lock()
	s.items = nil
	s.mu.Unlock()
	s.mu.Lock()
	s.items = nil
	s.unlock()
	s.mu.Lock()
}

func (s *store) unlock() { s.mu.Unlock() }
"#,
    );
}
