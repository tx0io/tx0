//! Rules about names, documentation, size and the conventions of Go code.

mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn empty_interface_spelled_out() {
    common::example_on(
        "empty-interface-spelled-out",
        "1.18",
        r#"package p

func log(args ...interface{}) {} // want "`any` names the empty interface"

type Logger interface {
	Log(msg string)
}
"#,
    );
    let text = "package p\n\nvar v interface{}\n";
    assert_eq!(
        fixes::fixed_on("empty-interface-spelled-out", "1.22", text),
        ("package p\n\nvar v any\n".to_owned(), vec![Applicability::Unsafe])
    );
    // `any` needs Go 1.18; without a `go.mod` the version is not known.
    for go in [Some("1.16"), Some(""), None] {
        assert_eq!(common::count_on("empty-interface-spelled-out", go, text), 0, "{go:?}");
    }
}

#[test]
fn increment_by_one() {
    example(
        "increment-by-one",
        r#"package p

func count(items []int) (n int) {
	for range items {
		n += 1 // want "`n++` says this"
	}
	n += 2
	return n
}
"#,
    );
    let text = "package p\n\nfunc f(n int) int {\n\tn -= 1\n\treturn n\n}\n";
    let after = "package p\n\nfunc f(n int) int {\n\tn--\n\treturn n\n}\n";
    assert_eq!(fixed("increment-by-one", text), (after.to_owned(), vec![Applicability::Unsafe]));
}

#[test]
fn explicit_zero_value() {
    example(
        "explicit-zero-value",
        r#"package p

var count int = 0 // want "`int` variables start as `0` already"

var name string = "x"

var ready bool = false // want "`bool` variables start as `false` already"
"#,
    );
    let text = "package p\n\nvar s string = \"\"\n";
    assert_eq!(
        fixed("explicit-zero-value", text),
        ("package p\n\nvar s string\n".to_owned(), vec![Applicability::Unsafe])
    );
}

#[test]
fn redundant_import_alias() {
    example(
        "redundant-import-alias",
        r#"package p

import (
	fmt "fmt" // want "`fmt` is the name of this import anyway"
	yaml "gopkg.in/yaml.v3"
	v2 "example.com/api/v2"
)

var _ = fmt.Sprint
var _ = yaml.Marshal
var _ = v2.X
"#,
    );
}

#[test]
fn receiver_named_self() {
    example(
        "receiver-named-self",
        r#"package p

type Server struct{ port int }

func (this *Server) Port() int { // want "the receiver is named `this`"
	return this.port
}

func (s *Server) Addr() int {
	return s.port
}
"#,
    );
}

#[test]
fn dot_import() {
    example(
        "dot-import",
        r#"package p

import . "strings" // want "the names of this package are used without its name"

var parts = Split("a,b", ",")
"#,
    );
}

#[test]
fn goto_statement() {
    example(
        "goto-statement",
        r#"package p

func retry(try func() bool) {
again:
	if !try() {
		goto again // want "`goto` jumps to a label"
	}
}
"#,
    );
}

#[test]
fn naked_return() {
    example(
        "naked-return",
        r#"package p

func short() (n int) {
	n = 1
	return
}

func long(a, b int) (sum int, err error) {
	sum = a
	sum += b
	sum *= 2
	sum -= a
	sum += 1
	sum *= 3
	sum -= b
	sum += 4
	sum *= 5
	sum -= 6
	return // want "the function has 13 lines; say which values are returned"
}
"#,
    );
}

#[test]
fn comment_without_space() {
    example(
        "comment-without-space",
        r#"package p

//go:generate stringer -type=Kind

//Kind is a kind. // want "the comment has no space after `//`"
type Kind int

//nolint:unused
var x = 1

// Fine is fine.
var Fine = 2
"#,
    );
}

#[test]
fn initialism_case() {
    example(
        "initialism-case",
        r#"package p

func parseUrl(s string) string { // want "`parseUrl` writes `Url` in mixed case; Go writes `URL`"
	return s
}

var userId = 1 // want "`userId` writes `Id` in mixed case; Go writes `ID`"

var identity = 2

type HTTPServer struct{}
"#,
    );
}

#[test]
fn duration_name_with_unit() {
    example(
        "duration-name-with-unit",
        r#"package p

import "time"

func wait(timeoutSecs time.Duration, delay time.Duration, ms int) { // want "`timeoutSecs` names a unit, but a duration has its own"
	time.Sleep(timeoutSecs + delay + time.Duration(ms))
}
"#,
    );
}

#[test]
fn many_results() {
    example(
        "many-results",
        r#"package p

func parse(s string) (string, int, int, error) { // want "the function returns 4 results, more than 3"
	return s, 0, 0, nil
}

func split(s string) (head, tail string, err error) {
	return s, s, nil
}
"#,
    );
}

#[test]
fn large_interface() {
    let methods = (0..11).fold(String::new(), |out, i| out + &format!("\tM{i}()\n"));
    let text = format!(
        "package p\n\ntype Big interface {{ // want \"`Big` declares 11 methods, more than 10\"\n{methods}}}\n\ntype Small interface {{\n\tM()\n}}\n"
    );
    example("large-interface", &text);
}

#[test]
fn large_struct() {
    let fields = (0..31).fold(String::new(), |out, i| out + &format!("\tF{i} int\n"));
    let text = format!(
        "package p\n\ntype Big struct {{ // want \"`Big` declares 31 fields, more than 30\"\n{fields}}}\n\ntype Small struct {{\n\tA, B int\n}}\n"
    );
    example("large-struct", &text);
}

#[test]
fn default_case_in_middle() {
    example(
        "default-case-in-middle",
        r#"package p

func name(n int) string {
	switch n {
	case 1:
		return "one"
	default: // want "the `default` case is hidden between other cases"
		return "many"
	case 2:
		return "two"
	}
}
"#,
    );
}

#[test]
fn undocumented_exported() {
    example(
        "undocumented-exported",
        r#"package p

func hidden() {}

// Documented is documented.
func Documented() {}

func Bare() {} // want "`Bare` is exported without a doc comment"

type Config struct{} // want "`Config` is exported without a doc comment"

// Load loads.
func (Config) Load() {}

func (Config) Save() {} // want "`Save` is exported without a doc comment"
"#,
    );
}

#[test]
fn unused_receiver() {
    example(
        "unused-receiver",
        r#"package p

type Server struct{ name string }

func (s *Server) Version() string { // want "the receiver `s` is never used"
	return "1"
}

func (s *Server) Name() string {
	return s.name
}

func (*Server) Kind() string {
	return "server"
}
"#,
    );
}

#[test]
fn error_variable_name() {
    example(
        "error-variable-name",
        r#"package p

import "errors"

var NotFound = errors.New("not found") // want "the error `NotFound` is not named `Err...` or `err...`"

var ErrClosed = errors.New("closed")

var errBusy = errors.New("busy")
"#,
    );
}

#[test]
fn error_type_asserted() {
    example(
        "error-type-asserted",
        r#"package p

import "os"

func missing(err error) bool {
	if _, ok := err.(*os.PathError); ok { // want "a type assertion on an error misses wrapped errors"
		return true
	}
	return false
}
"#,
    );
}

#[test]
fn exit_outside_main() {
    example(
        "exit-outside-main",
        r#"package config

import (
	"log"
	"os"
)

func Load(path string) {
	if _, err := os.Stat(path); err != nil {
		log.Fatalf("no config: %v", err) // want "`log.Fatalf` ends the program from a library"
	}
}
"#,
    );
}

#[test]
fn getter_named_get() {
    example(
        "getter-named-get",
        r#"package p

type User struct{ name string }

func (u *User) GetName() string { // want "a getter is named after what it returns, as `Name`"
	return u.name
}

func (u *User) GetOrCreate(id int) *User {
	return u
}

type Provider interface {
	GetRules() []string
}

type Settings struct {
	Rules []string
	Shell []string
}

func (s *Settings) GetRules() []string {
	return s.Rules
}

func (s *Settings) GetShell() []string {
	return s.Shell
}

func (s Settings) Theme() string { return "" }

func (s Settings) GetTheme() string {
	return s.Theme()
}
"#,
    );
}

#[test]
fn stuttering_name() {
    example(
        "stuttering-name",
        r#"package config

type ConfigLoader struct{} // want "callers write `config.ConfigLoader`, which repeats the package name"

type Loader struct{}

func Configure() {}
"#,
    );
}

#[test]
fn invisible_character_in_string() {
    let text = "package p\n\nvar admin = \"admin\u{200b}\" // want \"the string contains the invisible character U+200B\"\n\nvar plain = \"admin\\u200b\"\n";
    example("invisible-character-in-string", text);
}

#[test]
fn unused_type_parameter() {
    example(
        "unused-type-parameter",
        r#"package p

func Keys[K comparable, V any](m map[K]int) []K { // want "the type parameter `V` is never used"
	var out []K
	for k := range m {
		out = append(out, k)
	}
	return out
}

func Zero[T any]() T {
	var t T
	return t
}
"#,
    );
}

#[test]
fn omitempty_on_struct() {
    example(
        "omitempty-on-struct",
        r#"package p

import "time"

type Meta struct{ Owner string }

type Item struct {
	Created time.Time  `json:"created,omitempty"` // want "`omitempty` never omits a `time.Time`"
	Updated *time.Time `json:"updated,omitempty"`
	Meta    Meta       `json:"meta,omitempty"` // want "`omitempty` never omits a `Meta`"
	Name    string     `json:"name,omitempty"`
}
"#,
    );
}

#[test]
fn timer_per_iteration() {
    example(
        "timer-per-iteration",
        r#"package p

import "time"

func consume(in chan int) {
	for {
		select {
		case v := <-in:
			_ = v
		case <-time.After(time.Minute): // want "a new timer is made every time the loop runs the `select`"
			return
		}
	}
}

func once(in chan int) {
	select {
	case <-in:
	case <-time.After(time.Second):
	}
}
"#,
    );
}

#[test]
fn timer_per_iteration_from_go_1_23() {
    // Go 1.23 collects a timer nothing refers to; the loop no longer keeps them alive.
    let text = "package p\n\nimport \"time\"\n\nfunc consume(in chan int) {\n\tfor {\n\t\tselect {\n\t\tcase <-in:\n\t\tcase <-time.After(time.Minute): // want \"a new timer\"\n\t\t\treturn\n\t\t}\n\t}\n}\n";
    common::example_on("timer-per-iteration", "1.22", text);
    common::example_on("timer-per-iteration", "1.23", &text.replace(" // want \"a new timer\"", ""));
}

#[test]
fn listen_error_ignored() {
    example(
        "listen-error-ignored",
        r#"package p

import (
	"log"
	"net/http"
)

func serve(srv *http.Server, other *custom) {
	other.Serve(1)
	go http.ListenAndServe(":6060", nil) // want "the error that stops the server is not checked"
	srv.ListenAndServe() // want "the error that stops the server is not checked"
	log.Fatal(http.ListenAndServe(":8080", nil))
}

type custom struct{}

func (*custom) Serve(int) {}
"#,
    );
}

#[test]
fn exported_embedded_mutex() {
    example(
        "exported-embedded-mutex",
        r#"package p

import "sync"

type Cache struct {
	sync.Mutex // want "embedding `sync.Mutex` exports its `Lock` and `Unlock`"
	items map[string]int
}

type store struct {
	sync.Mutex
}

type Safe struct {
	mu sync.Mutex
}
"#,
    );
}

#[test]
fn exported_returns_unexported() {
    example(
        "exported-returns-unexported",
        r#"package p

type client struct{}

type Client struct{}

func NewClient() *client { // want "callers cannot name the type `client`"
	return &client{}
}

func New() *Client {
	return &Client{}
}
"#,
    );
}
