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
