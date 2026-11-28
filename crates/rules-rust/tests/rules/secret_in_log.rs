use crate::common::example;

#[test]
fn secret_in_log_macro() {
    example(
        "secret-in-log-macro",
        r#"
fn f(user: &str, password: &str, token_kind: &str) {
    info!("login {} with {}", user, password); // want "`password` is written to the log"
    debug!("token: {password}"); // want "`password` is written to the log"
    info!("login {}", user);
    info!("kind {}", token_kind);
}
"#,
    );
}
