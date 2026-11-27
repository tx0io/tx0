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
