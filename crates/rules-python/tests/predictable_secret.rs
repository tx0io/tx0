mod common;

use common::example;

#[test]
fn predictable_secret() {
    example(
        "predictable-secret",
        r#"
import random
import secrets


def make():
    token = "".join(random.choice("abcdef") for _ in range(16))  # want "`token` is made with `random.choice`, whose output can be predicted"
    reset_password = random.randint(0, 999999)  # want "`reset_password` is made with `random.randint`"
    salt = secrets.token_hex(16)
    delay = random.random()
    return token, reset_password, salt, delay
"#,
    );
}
