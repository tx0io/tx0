use crate::common::example;

#[test]
fn cookie_without_protection() {
    example(
        "cookie-without-protection",
        r#"
use cookie::Cookie;

fn session(token: String) -> Cookie<'static> {
    Cookie::build(("session", token))
        .path("/")
        .secure(false) // want "the cookie's `Secure` attribute is turned off"
        .http_only(true)
        .build()
}

fn mutate(cookie: &mut Cookie<'_>) {
    cookie.set_http_only(false); // want "the cookie's `HttpOnly` attribute is turned off"
    cookie.set_secure(Some(false)); // want "the cookie's `Secure` attribute is turned off"
}

fn protected(token: String, https: bool) -> Cookie<'static> {
    Cookie::build(("session", token)).secure(https).http_only(true).build()
}

fn other(socket: &mut Socket) {
    socket.secure(false);
}

#[cfg(test)]
mod tests {
    #[test]
    fn plain_http() {
        let cookie = cookie::Cookie::build(("a", "b")).secure(false).build();
    }
}
"#,
    );
}
