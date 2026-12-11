//! Rules about HTTP handlers, clients and network addresses.

mod common;

use common::example;

#[test]
fn redirect_status_not_3xx() {
    example(
        "redirect-status-not-3xx",
        r#"package p

import "net/http"

func login(w http.ResponseWriter, r *http.Request) {
	http.Redirect(w, r, "/login", http.StatusOK) // want "a redirect with status 200 is not followed by browsers"
	http.Redirect(w, r, "/home", http.StatusSeeOther)
	http.Redirect(w, r, "/old", 301)
	http.Redirect(w, r, "/x", 404) // want "a redirect with status 404 is not followed by browsers"
}
"#,
    );
}

#[test]
fn error_with_success_status() {
    example(
        "error-with-success-status",
        r#"package p

import "net/http"

func get(w http.ResponseWriter, r *http.Request) {
	http.Error(w, "not found", http.StatusOK) // want "the error is sent with status 200, which is not an error"
	http.Error(w, "not found", http.StatusNotFound)
	http.Error(w, "moved", 302) // want "the error is sent with status 302, which is not an error"
}
"#,
    );
}

#[test]
fn invalid_status_code() {
    example(
        "invalid-status-code",
        r#"package p

import "net/http"

func get(w http.ResponseWriter, r *http.Request) {
	w.WriteHeader(20) // want "status code 20 does not have three digits; `WriteHeader` panics"
	w.WriteHeader(204)
	w.WriteHeader(4040) // want "status code 4040 does not have three digits; `WriteHeader` panics"
}
"#,
    );
}

#[test]
fn header_set_after_write() {
    example(
        "header-set-after-write",
        r#"package p

import "net/http"

func create(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(http.StatusCreated)
	w.Header().Set("Location", "/items/1") // want "the header is set after the response was started and is not sent"
	w.Write([]byte("{}"))
}

func ok(w http.ResponseWriter, r *http.Request) {
	w.Header().Add("X-Id", "1")
	w.Write([]byte("ok"))
}

// An informational status goes out ahead of the response, which is not started yet.
func hints(w http.ResponseWriter, r *http.Request) {
	w.Header().Add("Link", "</style.css>; rel=preload")
	w.WriteHeader(http.StatusEarlyHints)
	w.Header().Set("Content-Type", "text/css")
	w.WriteHeader(103)
	w.Header().Set("X-Id", "2")
	w.Write([]byte("body"))
}

// Trailers are set after the body on purpose.
func trailers(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Trailer", "X-Checksum, X-Count")
	w.WriteHeader(http.StatusOK)
	w.Write([]byte("body"))
	w.Header().Set("X-Checksum", "abc")
	w.Header().Set("x-count", "1")
	w.Header().Set(http.TrailerPrefix+"X-Late", "1")
	w.Header().Set("Trailer:X-Other", "1")
	w.Header().Set("X-Not-Announced", "1") // want "the header is set after the response was started and is not sent"
}
"#,
    );
}

#[test]
fn status_written_twice() {
    example(
        "status-written-twice",
        r#"package p

import "net/http"

func save(w http.ResponseWriter, r *http.Request, err error) {
	w.WriteHeader(http.StatusOK)
	w.WriteHeader(http.StatusInternalServerError) // want "the status was already written; this call has no effect"
}

func early(w http.ResponseWriter, r *http.Request) {
	w.WriteHeader(http.StatusEarlyHints)
	w.WriteHeader(http.StatusOK)
}

func once(w http.ResponseWriter, r *http.Request, err error) {
	if err != nil {
		w.WriteHeader(http.StatusInternalServerError)
		return
	}
	w.WriteHeader(http.StatusOK)
}
"#,
    );
}

#[test]
fn listen_address_without_port() {
    example(
        "listen-address-without-port",
        r#"package p

import (
	"net"
	"net/http"
)

func serve() error {
	go http.ListenAndServe("8080", nil) // want "the address has no `:` before the port"
	l, err := net.Listen("tcp", "localhost") // want "the address has no `:` before the port"
	if err != nil {
		return err
	}
	l.Close()
	u, _ := net.Listen("unix", "/tmp/socket")
	u.Close()
	return http.ListenAndServe(":8080", nil)
}
"#,
    );
}

#[test]
fn default_http_client() {
    example(
        "default-http-client",
        r#"package p

import (
	"net/http"
	"time"
)

func fetch(url string) error {
	resp, err := http.Get(url) // want "`http.Get` sends the request without a timeout"
	if err != nil {
		return err
	}
	resp.Body.Close()
	req, _ := http.NewRequest("GET", url, nil)
	if _, err := http.DefaultClient.Do(req); err != nil { // want "`http.DefaultClient` sends the request without a timeout"
		return err
	}
	client := &http.Client{Timeout: time.Second}
	_, err = client.Do(req)
	return err
}
"#,
    );
}

/// A request made with a context that the caller or `context.WithTimeout` may give a
/// deadline is bounded; one with `context.Background()` is not.
#[test]
fn default_http_client_with_a_context() {
    example(
        "default-http-client",
        r#"package p

import (
	"context"
	"net/http"
	"time"
)

func fetch(ctx context.Context, url string) error {
	req, err := http.NewRequestWithContext(ctx, "GET", url, nil)
	if err != nil {
		return err
	}
	if _, err := http.DefaultClient.Do(req); err != nil {
		return err
	}
	short, cancel := context.WithTimeout(ctx, time.Second)
	defer cancel()
	bounded, _ := http.NewRequestWithContext(short, "GET", url, nil)
	if _, err := http.DefaultClient.Do(bounded); err != nil {
		return err
	}
	open, _ := http.NewRequestWithContext(context.Background(), "GET", url, nil)
	_, err = http.DefaultClient.Do(open) // want "`http.DefaultClient` sends the request without a timeout"
	return err
}
"#,
    );
}

#[test]
fn client_without_timeout() {
    example(
        "client-without-timeout",
        r#"package p

import (
	"net/http"
	"time"
)

var shared = &http.Client{Transport: http.DefaultTransport} // want "the client has no `Timeout` and waits for a response forever"

var bounded = &http.Client{Timeout: 10 * time.Second}

func make() *http.Client {
	return &http.Client{} // want "the client has no `Timeout` and waits for a response forever"
}
"#,
    );
}

#[test]
fn unbounded_request_body() {
    example(
        "unbounded-request-body",
        r#"package p

import (
	"io"
	"net/http"
)

func upload(w http.ResponseWriter, r *http.Request) {
	data, err := io.ReadAll(r.Body) // want "the request body is read without a size limit"
	if err != nil {
		return
	}
	w.Write(data)
}

func limited(w http.ResponseWriter, r *http.Request) {
	r.Body = http.MaxBytesReader(w, r.Body, 1<<20)
	data, _ := io.ReadAll(r.Body)
	w.Write(data)
}
"#,
    );
}

#[test]
fn cors_any_origin() {
    example(
        "cors-any-origin",
        r#"package p

import "net/http"

func open(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Access-Control-Allow-Origin", "*") // want "every origin may read this response"
	w.Header().Set("Access-Control-Allow-Origin", r.Header.Get("Origin")) // want "the origin named by the request may read this response, which is every origin"
	w.Header().Set("Access-Control-Allow-Origin", "https://example.com")
}
"#,
    );
}

#[test]
fn file_server_root() {
    example(
        "file-server-root",
        r#"package p

import "net/http"

func routes(mux *http.ServeMux) {
	mux.Handle("/", http.FileServer(http.Dir("/"))) // want "files are served from the root of the file system"
	mux.Handle("/src/", http.FileServer(http.Dir("."))) // want "files are served from the working directory"
	mux.Handle("/static/", http.FileServer(http.Dir("./static")))
}
"#,
    );
}

#[test]
fn host_port_sprintf() {
    example(
        "host-port-sprintf",
        r#"package p

import (
	"fmt"
	"net"
)

func dial(host string, port int) (net.Conn, error) {
	addr := fmt.Sprintf("%s:%d", host, port) // want "the address is joined with a plain colon, which an IPv6 host breaks"
	if _, err := net.Dial("tcp", fmt.Sprintf("%s:%s", host, "80")); err != nil { // want "the address is joined with a plain colon, which an IPv6 host breaks"
		return nil, err
	}
	label := fmt.Sprintf("%s:%d", host, port)
	fmt.Println(label)
	return net.Dial("tcp", addr)
}
"#,
    );
}

#[test]
fn request_without_context() {
    example(
        "request-without-context",
        r#"package p

import (
	"context"
	"net/http"
)

func fetch(ctx context.Context, url string) (*http.Request, error) {
	return http.NewRequest("GET", url, nil) // want "`http.NewRequest` ignores the context of the function"
}

func fetchWith(ctx context.Context, url string) (*http.Request, error) {
	return http.NewRequestWithContext(ctx, "GET", url, nil)
}

func plain(url string) (*http.Request, error) {
	return http.NewRequest("GET", url, nil)
}
"#,
    );
}

#[test]
fn request_context_ignored() {
    example(
        "request-context-ignored",
        r#"package p

import (
	"context"
	"net/http"
)

func handle(w http.ResponseWriter, r *http.Request) {
	ctx := context.Background() // want "`context.Background()` ignores the context of the request"
	work(ctx)
	work(r.Context())
}

func work(context.Context) {}

func background() {
	work(context.Background())
}
"#,
    );
}

#[test]
fn command_name_with_arguments() {
    example(
        "command-name-with-arguments",
        r#"package p

import "os/exec"

func run() error {
	if err := exec.Command("git status").Run(); err != nil { // want "the program name contains a space; its arguments are not split off"
		return err
	}
	exec.Command("/Applications/My App/run").Run()
	return exec.Command("git", "status").Run()
}
"#,
    );
}

#[test]
fn seek_arguments_swapped() {
    example(
        "seek-arguments-swapped",
        r#"package p

import (
	"io"
	"os"
)

func rewind(f *os.File) error {
	if _, err := f.Seek(io.SeekStart, 0); err != nil { // want "the offset and the origin of `Seek` are swapped"
		return err
	}
	_, err := f.Seek(0, io.SeekStart)
	return err
}
"#,
    );
}

#[test]
fn non_canonical_header_key() {
    example(
        "non-canonical-header-key",
        r#"package p

import "net/http"

func handle(w http.ResponseWriter, r *http.Request) {
	kind := r.Header["content-type"] // want "headers are stored as `Content-Type`, so this lookup finds nothing"
	id := r.Header["X-Request-Id"]
	w.Header()["X-XSS-Protection"] = []string{"1"}
	_, _ = kind, id
}
"#,
    );
}
