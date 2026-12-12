mod common;

use common::project_example;

#[test]
fn request_value_in_command() {
    project_example(
        "request-value-in-command",
        &[
            (
                "api/convert.go",
                r#"package api

import (
	"net/http"
	"os/exec"

	"example.com/app/internal/tools"
)

func convert(w http.ResponseWriter, r *http.Request) {
	file := r.FormValue("file")
	exec.Command("convert", file, "out.png").Run() // want "input reaches a command through `exec.Command`"
	exec.Command("convert", "in.png", "out.png").Run()
	resize(file)
	tools.Thumbnail(r.URL.Query().Get("src")) // want "input reaches a command through `exec.Command`"
	tools.Thumbnail("logo.png")
}

func resize(name string) {
	exec.Command("mogrify", "-resize", "50%", name).Run() // want "input reaches a command through `exec.Command`"
}
"#,
            ),
            (
                "internal/tools/thumb.go",
                r#"package tools

import "os/exec"

func Thumbnail(src string) error {
	return run("convert", src, "-thumbnail", "64x64", "thumb.png")
}

func run(name string, args ...string) error {
	return exec.Command(name, args...).Run()
}
"#,
            ),
        ],
    );
}

#[test]
fn request_path_in_file_access() {
    project_example(
        "request-path-in-file-access",
        &[(
            "files/serve.go",
            r#"package files

import (
	"net/http"
	"os"
	"path/filepath"
	"strings"
)

func serve(w http.ResponseWriter, r *http.Request) {
	name := r.URL.Query().Get("name")
	data, _ := os.ReadFile(filepath.Join("/srv/files", name)) // want "input reaches a file path through `os.ReadFile`"
	w.Write(data)
	http.ServeFile(w, r, r.FormValue("file")) // want "input reaches a file path through `http.ServeFile`"
	checked := r.FormValue("doc")
	if !filepath.IsLocal(checked) {
		return
	}
	os.Remove(filepath.Join("/srv", checked))
	os.Remove(filepath.Join("/srv", filepath.Base(r.FormValue("x"))))
	p := filepath.Join("/srv", r.FormValue("y"))
	if !strings.HasPrefix(filepath.Clean(p), "/srv/") {
		return
	}
	os.Remove(p)
}
"#,
        )],
    );
}

#[test]
fn open_redirect() {
    project_example(
        "open-redirect",
        &[(
            "web/login.go",
            r#"package web

import (
	"net/http"
	"strings"
)

func login(w http.ResponseWriter, r *http.Request) {
	next := r.URL.Query().Get("next")
	if next == "" {
		next = "/"
	}
	http.Redirect(w, r, next, http.StatusFound) // want "input reaches a redirect target through `http.Redirect`"
}

func back(w http.ResponseWriter, r *http.Request) {
	to := r.FormValue("to")
	if !strings.HasPrefix(to, "/") {
		to = "/"
	}
	http.Redirect(w, r, to, http.StatusFound)
	http.Redirect(w, r, "/home", http.StatusFound)
	http.Redirect(w, r, "/search?q="+r.FormValue("q"), http.StatusFound)
}
"#,
        )],
    );
}

/// A key the package's own map holds is a value of an allow-list; a map of the handler is
/// none.
#[test]
fn map_membership_guards() {
    project_example(
        "request-value-in-command",
        &[(
            "api/ping.go",
            r#"package api

import (
	"net/http"
	"os/exec"
)

var allowedHosts = map[string]bool{"db.internal": true}

func ping(w http.ResponseWriter, r *http.Request) {
	host := r.FormValue("host")
	if !allowedHosts[host] {
		http.Error(w, "unknown host", http.StatusBadRequest)
		return
	}
	exec.Command("ping", "-c", "1", host).Run()
}

func lookup(w http.ResponseWriter, r *http.Request) {
	host := r.FormValue("host")
	if _, ok := allowedHosts[host]; !ok {
		return
	}
	exec.Command("ping", "-c", "1", host).Run()
}

func local(w http.ResponseWriter, r *http.Request) {
	seen := map[string]bool{}
	host := r.FormValue("host")
	if !seen[host] {
		return
	}
	exec.Command("ping", "-c", "1", host).Run() // want "input reaches a command through `exec.Command`"
}

"#,
        )],
    );
}

#[test]
fn request_url_fetched() {
    project_example(
        "request-url-fetched",
        &[(
            "proxy/proxy.go",
            r#"package proxy

import "net/http"

func proxy(w http.ResponseWriter, r *http.Request) {
	resp, err := http.Get(target(r)) // want "input reaches the address of an outgoing request through `http.Get`"
	if err != nil {
		return
	}
	defer resp.Body.Close()
	fixed := "https://api.example.com/items/" + r.FormValue("id")
	req, _ := http.NewRequest("GET", fixed, nil)
	_ = req
}

func target(r *http.Request) string {
	return r.URL.Query().Get("url")
}
"#,
        )],
    );
}

#[test]
fn sql_query_from_request() {
    project_example(
        "sql-query-from-request",
        &[
            (
                "api/users.go",
                r#"package api

import (
	"database/sql"
	"net/http"
	"strconv"

	"example.com/app/store"
)

type Server struct {
	db    *sql.DB
	users *store.Users
}

func (s *Server) user(w http.ResponseWriter, r *http.Request) {
	id := r.URL.Query().Get("id")
	s.db.Query("SELECT name FROM users WHERE id = " + id) // want "input reaches the text of an SQL query through `sql.DB.Query`"
	s.db.Query("SELECT name FROM users WHERE id = $1", id)
	n, _ := strconv.Atoi(id)
	s.db.Query("SELECT name FROM users LIMIT " + strconv.Itoa(n))
	store.Find(s.db, r.FormValue("name")) // want "input reaches the text of an SQL query through `sql.DB.QueryRow`"
	store.FindSafely(s.db, r.FormValue("name"))
}
"#,
            ),
            (
                "store/users.go",
                r#"package store

import (
	"database/sql"
	"fmt"
)

type Users struct{}

func Find(db *sql.DB, name string) *sql.Row {
	return db.QueryRow(fmt.Sprintf("SELECT id FROM users WHERE name = '%s'", name))
}

func FindSafely(db *sql.DB, name string) *sql.Row {
	return db.QueryRow("SELECT id FROM users WHERE name = $1", name)
}
"#,
            ),
        ],
    );
}

#[test]
fn sql_query_from_request_through_a_handle_from_another_package() {
    project_example(
        "sql-query-from-request",
        &[
            (
                "articles/routers.go",
                r#"package articles

import (
	"fmt"

	"github.com/gin-gonic/gin"

	"example.com/app/common"
)

func List(c *gin.Context) {
	db := common.GetDB()
	db.Raw(fmt.Sprintf("SELECT * FROM articles WHERE author = '%s'", c.Query("author"))) // want "input reaches the text of an SQL query through `gorm.DB.Raw`"
	common.GetDB().Order(c.Query("sort")) // want "input reaches the text of an SQL query through `gorm.DB.Order`"
	db.Where("author = ?", c.Query("author"))
}
"#,
            ),
            (
                "tags/routers.go",
                r#"package tags

import (
	"github.com/gin-gonic/gin"
	"github.com/jinzhu/gorm"
)

var shared *gorm.DB

// A getter of this file: its declared result types the handle.
func conn() *gorm.DB {
	return shared
}

func List(c *gin.Context) {
	conn().Having("count > " + c.Query("min")) // want "input reaches the text of an SQL query through `gorm.DB.Having`"
}
"#,
            ),
            (
                "common/database.go",
                r#"package common

import "github.com/jinzhu/gorm"

var DB *gorm.DB

func GetDB() *gorm.DB {
	return DB
}

func ByName(name string) *gorm.DB {
	return local().Where("name = '" + name + "'")
}

func local() *gorm.DB {
	return DB
}
"#,
            ),
        ],
    );
}

#[test]
fn request_value_in_page() {
    project_example(
        "request-value-in-page",
        &[(
            "web/hello.go",
            r#"package web

import (
	"fmt"
	"html"
	"html/template"
	"net/http"
)

func hello(w http.ResponseWriter, r *http.Request) {
	name := r.FormValue("name")
	fmt.Fprintf(w, "<p>Hello, %s</p>", name) // want "input reaches an HTML response through `fmt.Fprintf`"
	fmt.Fprintf(w, "<p>Hello, %s</p>", html.EscapeString(name))
	page := template.HTML("<b>" + name + "</b>") // want "input reaches an HTML response through `template.HTML`"
	_ = page
	w.Write([]byte(fmt.Sprint(len(name))))
}
"#,
        )],
    );
}

#[test]
fn ldap_filter_from_request() {
    project_example(
        "ldap-filter-from-request",
        &[(
            "auth/ldap.go",
            r#"package auth

import (
	"fmt"
	"net/http"

	"github.com/go-ldap/ldap/v3"
)

func lookup(w http.ResponseWriter, r *http.Request) {
	user := r.FormValue("user")
	_ = ldap.NewSearchRequest("dc=example,dc=com", ldap.ScopeWholeSubtree, ldap.NeverDerefAliases, 0, 0, false, fmt.Sprintf("(uid=%s)", user), nil, nil) // want "input reaches an LDAP filter through `ldap.NewSearchRequest`"
	_ = ldap.NewSearchRequest("dc=example,dc=com", ldap.ScopeWholeSubtree, ldap.NeverDerefAliases, 0, 0, false, fmt.Sprintf("(uid=%s)", ldap.EscapeFilter(user)), nil, nil)
}
"#,
        )],
    );
}

#[test]
fn request_value_logged() {
    project_example(
        "request-value-logged",
        &[(
            "web/login.go",
            r#"package web

import (
	"log"
	"net/http"
	"strings"
)

func handle(w http.ResponseWriter, r *http.Request) {
	user := r.FormValue("user")
	log.Printf("login failed for %s", user) // want "input reaches a log line through `log.Printf`"
	log.Printf("login failed for %d", len(user))
	log.Printf("login failed for %s", strings.ReplaceAll(user, "\n", ""))
}
"#,
        )],
    );
}

#[test]
fn flows_through_any_number_of_calls() {
    project_example(
        "request-value-in-command",
        &[
            (
                "api/deep.go",
                r#"package api

import (
	"net/http"
	"os/exec"

	"example.com/app/internal/steps"
)

func handle(w http.ResponseWriter, r *http.Request) {
	steps.One(r.FormValue("cmd")) // want "input reaches a command through `exec.Command`"
	exec.Command(steps.Fetch(r), "-v").Run() // want "input reaches a command through `exec.Command`"
	steps.Even(r.FormValue("n"), 4) // want "input reaches a command through `exec.Command`"
	steps.One("ls")
}
"#,
            ),
            (
                "internal/steps/steps.go",
                r#"package steps

import (
	"net/http"
	"os/exec"
)

func One(s string)   { Two(s) }
func Two(s string)   { Three(s) }
func Three(s string) { Four(s) }
func Four(s string)  { Five(s) }
func Five(s string)  { Six(s) }
func Six(s string)   { Seven(s) }
func Seven(s string) { exec.Command("sh", "-c", s).Run() }

func Fetch(r *http.Request) string { return f1(r) }
func f1(r *http.Request) string    { return f2(r) }
func f2(r *http.Request) string    { return f3(r) }
func f3(r *http.Request) string    { return f4(r) }
func f4(r *http.Request) string    { return f5(r) }
func f5(r *http.Request) string    { return f6(r) }
func f6(r *http.Request) string    { return r.FormValue("tool") }

func Even(s string, n int) {
	if n == 0 {
		exec.Command(s).Run()
		return
	}
	Odd(s, n-1)
}

func Odd(s string, n int) { Even(s, n-1) }
"#,
            ),
        ],
    );
}

/// Targets that stay on the site: a query after a constant `?`, a format whose pieces fix
/// the path or start with a base that carries no input, and an address whose parsed host
/// was checked.
#[test]
fn open_redirect_stays_on_the_site() {
    project_example(
        "open-redirect",
        &[(
            "web/redirect.go",
            r#"package web

import (
	"fmt"
	"net/http"
	"net/url"
	"strings"
)

type Handler struct{ base string }

func (h *Handler) summary(w http.ResponseWriter, r *http.Request) {
	q := r.URL.Query()
	http.Redirect(w, r, fmt.Sprintf("%s/summary?%s", h.base, q.Encode()), http.StatusFound)
	http.Redirect(w, r, fmt.Sprintf("/summary?%s", q.Encode()), http.StatusFound)
	http.Redirect(w, r, fmt.Sprintf("%s?%s", r.URL.Path, r.URL.RawQuery), http.StatusFound)
	http.Redirect(w, r, fmt.Sprintf("%s", q.Get("to")), http.StatusFound) // want "input reaches a redirect target"
	http.Redirect(w, r, fmt.Sprintf("%s/x", q.Get("to")), http.StatusFound) // want "input reaches a redirect target"
}

func (h *Handler) moved(w http.ResponseWriter, r *http.Request) {
	target := h.base + r.URL.Path
	if len(r.URL.RawQuery) > 0 {
		target += "?" + r.URL.RawQuery
	}
	http.Redirect(w, r, target, http.StatusTemporaryRedirect)
	http.Redirect(w, r, r.URL.RawQuery, http.StatusTemporaryRedirect) // want "input reaches a redirect target"
}

func prefixed(w http.ResponseWriter, r *http.Request) {
	prefix := r.Header.Get("X-Forwarded-Prefix")
	if u, err := url.Parse(prefix); err != nil || u.Host != "" || u.Scheme != "" {
		prefix = ""
	}
	http.Redirect(w, r, strings.TrimSuffix(prefix, "/")+"/dashboard/", http.StatusFound)
}

func image(w http.ResponseWriter, r *http.Request, site *url.URL) {
	parsed, err := url.Parse(r.URL.Query().Get("url"))
	if err != nil {
		return
	}
	if parsed.Host != site.Host {
		return
	}
	http.Redirect(w, r, parsed.String(), http.StatusFound)
}

func unchecked(w http.ResponseWriter, r *http.Request) {
	parsed, _ := url.Parse(r.URL.Query().Get("url"))
	if parsed.Scheme != "https" {
		parsed.Scheme = "https"
	}
	http.Redirect(w, r, parsed.String(), http.StatusFound) // want "input reaches a redirect target"
}
"#,
        )],
    );
}

/// A helper that takes the request and reads it as a server does is where input enters,
/// even without a caller in the project; a client helper that sends a request is not.
#[test]
fn request_of_a_helper_that_reads_it_as_a_server() {
    project_example(
        "request-url-fetched",
        &[(
            "web/helper.go",
            r#"package web

import "net/http"

func fetch(r *http.Request) {
	http.Get(r.FormValue("u")) // want "input reaches the address of an outgoing request through `http.Get`"
}

type client struct{ http *http.Client }

func (c *client) send(req *http.Request) (*http.Response, error) {
	req.Header.Set("Accept", "application/json")
	http.Get(req.FormValue("mirror"))
	return c.http.Do(req)
}

func build(req *http.Request) {
	http.Get(req.Header.Get("X-Target"))
}
"#,
        )],
    );
}

/// `c.Request()` of a context of the project's own, as shiori's `WebContext`, gives the
/// request of the handler.
#[test]
fn request_of_a_context_of_the_project() {
    project_example(
        "open-redirect",
        &[(
            "web/probe.go",
            r#"package web

import (
	"net/http"

	"example.com/app/internal/model"
)

func probe(c model.WebContext) {
	r := c.Request()
	http.Redirect(c.ResponseWriter(), r, r.URL.Query().Get("next"), http.StatusFound) // want "input reaches a redirect target through `http.Redirect`"
}
"#,
        )],
    );
}

/// A function of the project that answers a check of its parameter is a check where its
/// answer is tested; one that only looks at the value is none.
#[test]
fn checks_in_functions_of_the_project() {
    project_example(
        "open-redirect",
        &[
            (
                "web/login.go",
                r#"package web

import (
	"net/http"

	"example.com/app/urllib"
)

func done(w http.ResponseWriter, r *http.Request) {
	u := r.FormValue("next")
	if u != "" && urllib.IsRelativePath(u) {
		http.Redirect(w, r, u, http.StatusFound)
	}
}

func checked(w http.ResponseWriter, r *http.Request) {
	u := r.FormValue("next")
	if err := urllib.Validate(u); err != nil {
		return
	}
	http.Redirect(w, r, u, http.StatusFound)
}

func untested(w http.ResponseWriter, r *http.Request) {
	u := r.FormValue("next")
	urllib.IsRelativePath(u)
	http.Redirect(w, r, u, http.StatusFound) // want "input reaches a redirect target through `http.Redirect`"
}

func described(w http.ResponseWriter, r *http.Request) {
	u := r.FormValue("next")
	if urllib.Describe(u) == "relative" {
		http.Redirect(w, r, r.FormValue("other"), http.StatusFound) // want "input reaches a redirect target through `http.Redirect`"
	}
}
"#,
            ),
            (
                "urllib/url.go",
                r#"package urllib

import (
	"errors"
	"net/url"
	"strings"
)

func IsRelativePath(link string) bool {
	u, err := url.Parse(link)
	if err != nil {
		return false
	}
	return !u.IsAbs()
}

func Validate(link string) error {
	if strings.HasPrefix(link, "//") {
		return errors.New("absolute")
	}
	return nil
}

func Describe(link string) string {
	if strings.HasPrefix(link, "//") {
		return "absolute"
	}
	return "relative"
}
"#,
            ),
        ],
    );
}

/// A context type of the project's own that holds the request, as goatcounter's, gives
/// input from the methods that read it, in its own file and in another file of the
/// package; a method that returns a constant or the database handle gives none.
#[test]
fn values_from_a_context_of_the_project_that_holds_the_request() {
    project_example(
        "sql-query-from-request",
        &[
            (
                "web/context.go",
                r#"package web

import (
	"net/http"

	"github.com/jmoiron/sqlx"
)

type code struct {
	Code string
}

type reqCtx struct {
	r  *http.Request
	db *sqlx.DB
}

func (c *reqCtx) Param(n string) string {
	return c.r.URL.Query().Get(n)
}

func (c *reqCtx) Site() string {
	return "main"
}

func (c *reqCtx) DB() *sqlx.DB {
	return c.db
}

func (c *reqCtx) sites() error {
	var x []code
	err := c.db.Select(&x, "select code from sites where code = '"+c.Param("site")+"'") // want "input reaches the text of an SQL query through `sqlx.DB.Select`"
	if err != nil {
		return err
	}
	return c.db.Select(&x, "select code from sites where name = '"+c.Site()+"'")
}
"#,
            ),
            (
                "web/codes.go",
                r#"package web

import "github.com/jmoiron/sqlx"

func (c *reqCtx) codes(db *sqlx.DB) ([]code, error) {
	var x []code
	err := db.Select(&x, "select code from codes where code = '"+c.Param("code")+"'") // want "input reaches the text of an SQL query through `sqlx.DB.Select`"
	if err != nil {
		return nil, err
	}
	err = db.Select(&x, "select code from codes where site = '"+c.Site()+"'")
	err = db.Select(&x, "select code from codes where code = $1", c.Param("code"))
	return x, err
}

func codesOf(c *reqCtx, db *sqlx.DB) error {
	var x []code
	return db.Select(&x, "select code from codes where code = '"+c.Param("code")+"'") // want "input reaches the text of an SQL query through `sqlx.DB.Select`"
}
"#,
            ),
        ],
    );
}

/// A check only guards where the answer the program goes on with is the safe one. As in
/// miniflux, `HTMLRedirect` goes on where the address is relative or an absolute http(s)
/// URL, so it redirects anywhere; `IsAbsoluteURL` answers true for an address of another
/// site, so testing it is no check; a test of `IsRelativePath` alone still is.
#[test]
fn checks_that_let_other_sites_through_are_no_checks() {
    project_example(
        "open-redirect",
        &[
            (
                "web/login.go",
                r#"package web

import (
	"net/http"

	"example.com/app/response"
	"example.com/app/urllib"
)

func next(w http.ResponseWriter, r *http.Request) {
	response.HTMLRedirect(w, r, r.FormValue("next")) // want "input reaches a redirect target through `http.Redirect`"
}

func relative(w http.ResponseWriter, r *http.Request) {
	u := r.FormValue("next")
	if u != "" && urllib.IsRelativePath(u) {
		response.HTMLRedirect(w, r, u)
		return
	}
	response.HTMLRedirect(w, r, "/")
}

func absolute(w http.ResponseWriter, r *http.Request) {
	u := r.FormValue("next")
	if !urllib.IsAbsoluteURL(u) {
		return
	}
	http.Redirect(w, r, u, http.StatusFound) // want "input reaches a redirect target through `http.Redirect`"
}
"#,
            ),
            (
                "response/html.go",
                r#"package response

import (
	"net/http"

	"example.com/app/urllib"
)

func HTMLRedirect(w http.ResponseWriter, r *http.Request, uri string) {
	if !urllib.IsRelativePath(uri) && !urllib.IsAbsoluteURL(uri) {
		http.Error(w, "invalid redirect URL", http.StatusBadRequest)
		return
	}
	http.Redirect(w, r, uri, http.StatusFound)
}
"#,
            ),
            (
                "urllib/url.go",
                r#"package urllib

import (
	"net/url"
	"strings"
)

func IsRelativePath(link string) bool {
	if strings.HasPrefix(link, "//") {
		return false
	}
	u, err := url.Parse(link)
	if err != nil {
		return false
	}
	return !u.IsAbs() && u.Host == ""
}

func IsAbsoluteURL(link string) bool {
	if !strings.HasPrefix(link, "https://") && !strings.HasPrefix(link, "http://") {
		return false
	}
	u, err := url.Parse(link)
	if err != nil {
		return false
	}
	return u.IsAbs()
}
"#,
            ),
        ],
    );
}
