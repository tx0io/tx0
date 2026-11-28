mod common;

use common::example;

#[test]
fn cookie_protection_off() {
    example(
        "cookie-protection-off",
        r#"
import javax.servlet.http.Cookie;

class Session {
  Cookie make(String id) {
    Cookie cookie = new Cookie("session", id);
    cookie.setSecure(false); // want "the `Secure` flag of this cookie is switched off"
    cookie.setHttpOnly(false); // want "the `HttpOnly` flag of this cookie is switched off"
    cookie.setSecure(true);
    return cookie;
  }
}
"#,
    );
}

#[test]
fn cookie_protection_off_never_switched_on() {
    example(
        "cookie-protection-off",
        r#"
import javax.servlet.http.Cookie;
import javax.servlet.http.HttpServletResponse;

class Sessions {
  void login(HttpServletResponse response, String id) {
    Cookie plain = new Cookie("session", id); // want "this cookie is also sent over unencrypted connections, and scripts in the page can read it"
    plain.setPath("/");
    response.addCookie(plain);
    Cookie secure = new Cookie("session", id); // want "scripts in the page can read this cookie"
    secure.setSecure(true);
    response.addCookie(secure);
    Cookie hidden = new Cookie("session", id); // want "this cookie is also sent over unencrypted connections"
    hidden.setHttpOnly(true);
    response.addCookie(hidden);
    Cookie both = new Cookie("session", id);
    both.setSecure(true);
    both.setHttpOnly(true);
    response.addCookie(both);
    Cookie offCookie = new Cookie("theme", "dark");
    offCookie.setSecure(false); // want "the `Secure` flag of this cookie is switched off"
    offCookie.setHttpOnly(true);
    response.addCookie(offCookie);
    Cookie token = new Cookie("XSRF-TOKEN", id);
    token.setSecure(true);
    response.addCookie(token);
    response.addCookie(new Cookie("lang", "en")); // want "this cookie is also sent"
  }

  Cookie make(String id) {
    Cookie handedOn = new Cookie("session", id);
    return handedOn;
  }
}
"#,
    );
}
