//! Request values of web frameworks, and the rules that follow them into queries,
//! templates, decoders and responses.

mod common;

use common::{example, project_example};

#[test]
fn file_paths_from_framework_handlers() {
    project_example(
        "request-path-in-file-access",
        &[(
            "p/p.go",
            r#"package p

import (
	"os"
	"path/filepath"

	"github.com/gin-gonic/gin"
	"github.com/gofiber/fiber/v2"
	"github.com/labstack/echo/v4"
)

func download(c *gin.Context) {
	name := c.Query("name")
	c.File(filepath.Join("/srv", name)) // want "input reaches a file path through"
	data, _ := os.ReadFile(c.Param("doc")) // want "input reaches a file path through"
	c.Data(200, "application/octet-stream", data)
}

func show(c echo.Context) error {
	return c.Attachment("/srv/"+c.QueryParam("f"), "report.pdf") // want "input reaches a file path through"
}

func send(c *fiber.Ctx) error {
	file := c.Params("file")
	if !filepath.IsLocal(file) {
		return nil
	}
	c.SendFile(filepath.Join("/srv", file))
	return c.SendFile(c.Query("other")) // want "input reaches a file path through"
}

func notContext(c *other) {
	c.File(c.Query("x"))
}

type other struct{}

func (*other) File(string)          {}
func (*other) Query(string) string { return "" }
"#,
        )],
    );
}

#[test]
fn redirects_from_framework_handlers() {
    project_example(
        "open-redirect",
        &[(
            "p/p.go",
            r#"package p

import (
	"net/http"

	"github.com/gin-gonic/gin"
	"github.com/go-chi/chi/v5"
	"github.com/gorilla/mux"
	"github.com/labstack/echo/v4"
)

func next(c *gin.Context) {
	c.Redirect(http.StatusFound, c.Query("next")) // want "input reaches a redirect target through"
	c.Redirect(http.StatusFound, "/home?q="+c.Query("q"))
}

func back(c echo.Context) error {
	return c.Redirect(http.StatusFound, c.FormValue("back")) // want "input reaches a redirect target through"
}

func routed(w http.ResponseWriter, r *http.Request) {
	http.Redirect(w, r, chi.URLParam(r, "to"), http.StatusFound) // want "input reaches a redirect target through"
	vars := mux.Vars(r)
	target := vars["target"]
	http.Redirect(w, r, target, http.StatusFound) // want "input reaches a redirect target through"
}
"#,
        )],
    );
}

#[test]
fn commands_from_framework_handlers() {
    project_example(
        "request-value-in-command",
        &[(
            "p/p.go",
            r#"package p

import (
	"os/exec"

	"github.com/gofiber/fiber/v2"
)

func run(c *fiber.Ctx) error {
	host := c.Query("host")
	return exec.Command("ping", "-c", "1", host).Run() // want "input reaches a command through"
}
"#,
        )],
    );
}

#[test]
fn request_value_in_sql() {
    example(
        "request-value-in-sql",
        r#"package p

import (
	"database/sql"
	"fmt"
	"net/http"

	"github.com/gin-gonic/gin"
)

func search(db *sql.DB, w http.ResponseWriter, r *http.Request) {
	name := r.FormValue("name")
	db.Query("SELECT id FROM users WHERE name = '" + name + "'") // want "the statement contains a value taken from the request"
	db.Query("SELECT id FROM users WHERE name = ?", name)
	q := fmt.Sprintf("DELETE FROM items WHERE id = %s", r.URL.Query().Get("id"))
	db.ExecContext(r.Context(), q) // want "the statement contains a value taken from the request"
}

func list(db *sql.DB) gin.HandlerFunc {
	return func(c *gin.Context) {
		order := c.DefaultQuery("order", "name")
		db.Query("SELECT * FROM items ORDER BY " + order) // want "the statement contains a value taken from the request"
		c.Query("other")
	}
}
"#,
    );
}

#[test]
fn request_value_in_sql_on_a_handle_from_get_db() {
    // The gorm handle comes from `common.GetDB()` in another package; the file does not
    // import gorm.
    example(
        "request-value-in-sql",
        r#"package articles

import (
	"fmt"

	"github.com/gin-gonic/gin"

	"example.com/app/common"
)

func list(c *gin.Context) {
	db := common.GetDB()
	db.Raw(fmt.Sprintf("SELECT * FROM articles WHERE author = '%s'", c.Query("author"))) // want "the statement contains a value taken from the request"
	common.GetDB().Order(c.Query("sort")) // want "the statement contains a value taken from the request"
	db.Model(&Article{}).Where("slug = " + c.Param("slug")) // want "the statement contains a value taken from the request"
	db.Where("slug = ?", c.Param("slug"))
	other := c.Query("x")
	cache.Order(other)
}
"#,
    );
}

/// listmonk keeps `db *sqlx.DB` in a struct declared next to `main`; the handlers in other
/// files of the package import neither `database/sql` nor sqlx.
#[test]
fn request_value_in_sql_on_a_sqlx_handle_of_the_package() {
    common::example_in_package(
        "request-value-in-sql",
        "sql:db",
        r#"package main

import (
	"fmt"
	"net/http"

	"github.com/labstack/echo/v4"
)

func (a *App) export(c echo.Context) error {
	var out []string
	q := fmt.Sprintf("SELECT name FROM lists ORDER BY %s", c.QueryParam("order"))
	a.db.Select(&out, q) // want "the statement contains a value taken from the request"
	a.db.Exec("DELETE FROM lists WHERE id = " + c.Param("id")) // want "the statement contains a value taken from the request"
	a.db.Get(&out, "SELECT name FROM lists WHERE id = $1", c.Param("id"))
	a.cache.Get(&out, c.Param("id"))
	return c.JSON(http.StatusOK, out)
}
"#,
    );
}

/// `r := c.Request()` of a context of the project's own, as shiori's `WebContext`, is the
/// request of the handler.
#[test]
fn request_value_in_sql_from_the_request_of_a_context_of_the_project() {
    example(
        "request-value-in-sql",
        r#"package p

import (
	"database/sql"
	"net/http"

	"example.com/app/internal/model"
)

func search(db *sql.DB, c model.WebContext) {
	r := c.Request()
	db.Query("SELECT id FROM tags WHERE name = '" + r.FormValue("name") + "'") // want "the statement contains a value taken from the request"
	db.Query("SELECT id FROM tags WHERE name = '" + r.URL.Query().Get("name") + "'") // want "the statement contains a value taken from the request"
	db.Query("SELECT id FROM tags WHERE name = ?", r.FormValue("name"))
	w := c.ResponseWriter()
	w.WriteHeader(http.StatusOK)
}
"#,
    );
}

/// Without a handle in the package, `Select` and `Get` are any methods.
#[test]
fn request_value_in_sql_without_handles_of_the_package() {
    common::example_in_package(
        "request-value-in-sql",
        "sql:",
        r#"package main

import "github.com/labstack/echo/v4"

func (a *App) export(c echo.Context) error {
	var out []string
	a.db.Select(&out, "SELECT name FROM lists ORDER BY "+c.QueryParam("order"))
	return nil
}
"#,
    );
}

#[test]
fn request_value_in_xpath() {
    example(
        "request-value-in-xpath",
        r#"package p

import (
	"net/http"

	"github.com/antchfx/xmlquery"
)

func find(doc *xmlquery.Node, w http.ResponseWriter, r *http.Request) {
	user := r.FormValue("user")
	xmlquery.Find(doc, "//user[name='"+user+"']") // want "`xmlquery.Find` is given an expression built from the request"
	xmlquery.Find(doc, "//user")
}
"#,
    );
}

#[test]
fn request_value_parsed_as_template() {
    example(
        "request-value-parsed-as-template",
        r#"package p

import (
	"net/http"
	"text/template"
)

func render(w http.ResponseWriter, r *http.Request) {
	t, _ := template.New("page").Parse(r.FormValue("layout")) // want "the template is parsed from text taken from the request"
	t.Execute(w, nil)
	u := template.Must(template.New("fixed").Parse("Hello {{.}}"))
	u.Execute(w, r.FormValue("name"))
}
"#,
    );
}

#[test]
fn gob_decodes_request() {
    example(
        "gob-decodes-request",
        r#"package p

import (
	"encoding/gob"
	"net/http"
	"os"
)

type message struct{ Text string }

func receive(w http.ResponseWriter, r *http.Request) {
	var m message
	gob.NewDecoder(r.Body).Decode(&m) // want "a gob decoder reads data sent by the client"
	f, _ := os.Open("cache.gob")
	gob.NewDecoder(f).Decode(&m)
}
"#,
    );
}

#[test]
fn request_value_in_html() {
    example(
        "request-value-in-html",
        r#"package p

import (
	"fmt"
	"html"
	"net/http"

	"github.com/labstack/echo/v4"
)

func hello(w http.ResponseWriter, r *http.Request) {
	name := r.FormValue("name")
	fmt.Fprintf(w, "<p>Hello %s</p>", name) // want "a value from the request is written into the page without escaping"
	fmt.Fprintf(w, "<p>Hello %s</p>", html.EscapeString(name))
	w.Write([]byte("<b>" + r.URL.Query().Get("q") + "</b>")) // want "a value from the request is written into the page without escaping"
}

func plain(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "text/plain")
	fmt.Fprintf(w, "<%s>", r.FormValue("tag"))
}

func page(c echo.Context) error {
	return c.HTML(http.StatusOK, "<h1>"+c.QueryParam("title")+"</h1>") // want "a value from the request is written into the page without escaping"
}
"#,
    );
}
