use crate::common::example;

#[test]
fn hardcoded_credential() {
    example(
        "hardcoded-credential",
        r#"
const API_KEY: &str = "sk_live_51HxQ2"; // want "`API_KEY` is set to a secret"
const TOKEN_ENV: &str = "SERVICE_TOKEN";

fn connect(cfg: &mut Config) {
    let password = "hunter2!"; // want "`password` is set to a secret"
    let db_password = std::env::var("DB_PASSWORD");
    let token = "";
    let secret_message = "the password is wrong";
    cfg.auth_token = "a8f5f167f44f4964e6c998dee827110c"; // want "`auth_token`"
    let c = Client { password: "s3cr3t-value", user: "me" }; // want "`password`"
    let p = "<password>";
}
"#,
    );
}
