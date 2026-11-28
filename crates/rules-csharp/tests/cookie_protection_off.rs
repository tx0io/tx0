mod common;

use common::example;

#[test]
fn cookie_protection_off() {
    example(
        "cookie-protection-off",
        r#"
using Microsoft.AspNetCore.Http;

class Cookies
{
    void Set(HttpResponse response)
    {
        response.Cookies.Append("session", "v", new CookieOptions
        {
            Secure = false, // want "this cookie is sent over plain HTTP too"
            HttpOnly = false, // want "this cookie can be read by scripts"
        });
        response.Cookies.Append("theme", "dark", new CookieOptions { Secure = true });
    }
}
"#,
    );
}
