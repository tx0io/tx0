use crate::common::example;

#[test]
fn token_signature_not_checked() {
    example(
        "token-signature-not-checked",
        r#"
fn f(token: &str, validation: &mut Validation) {
    let claims = dangerous_insecure_decode::<Claims>(token); // want "the token's signature is not checked"
    validation.insecure_disable_signature_validation(); // want "the token's signature is not checked"
    let checked = decode::<Claims>(token, &key, validation);
    let unsigned = jsonwebtoken::insecure_decode::<Claims>(token); // want "the token's signature is not checked"
    let claims = insecure_decode_claims::<Claims>(token); // want "the token's signature is not checked"
}
"#,
    );
}
