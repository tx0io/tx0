mod common;

use common::example;

#[test]
fn cookie_without_protection() {
    example(
        "cookie-without-protection",
        r#"package p

import "net/http"

func f(w http.ResponseWriter, id string) {
	http.SetCookie(w, &http.Cookie{Name: "session", Value: id}) // want "this cookie is made without `Secure` and `HttpOnly`"
	http.SetCookie(w, &http.Cookie{Name: "theme", Value: "dark", Secure: true}) // want "this cookie is made without `HttpOnly`"
	http.SetCookie(w, &http.Cookie{Name: "session", Value: id, Secure: true, HttpOnly: true})
}
"#,
    );
}

#[test]
fn cookie_without_protection_gorilla_sessions() {
    example(
        "cookie-without-protection",
        r#"package p

import "github.com/gorilla/sessions"

func configure(store *sessions.CookieStore) {
	store.Options = &sessions.Options{Path: "/", MaxAge: 3600, HttpOnly: true} // want "this cookie is made without `Secure`"
	store.Options = &sessions.Options{Path: "/", Secure: false, HttpOnly: false} // want "without `Secure` and `HttpOnly`"
	store.Options = &sessions.Options{Path: "/", Secure: true, HttpOnly: true}
}
"#,
    );
}

#[test]
fn cookie_without_protection_client_side() {
    example(
        "cookie-without-protection",
        r#"package p

import "net/http"

func send(req *http.Request, w http.ResponseWriter) {
	req.AddCookie(&http.Cookie{Name: "session", Value: "abc"})
	c := &http.Cookie{Name: "token", Value: "xyz"}
	req.AddCookie(c)
	http.SetCookie(w, &http.Cookie{Name: "session", Value: "abc"}) // want "this cookie is made without `Secure` and `HttpOnly`"
}
"#,
    );
}
