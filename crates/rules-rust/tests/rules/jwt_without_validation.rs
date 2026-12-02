use crate::common::example;

#[test]
fn token_signature_not_checked() {
    example(
        "token-signature-not-checked",
        r#"
fn f(token: &str, validation: &mut Validation) {
    let claims = dangerous_insecure_decode::<Claims>(token); // want "the token's signature is not checked"
    validation.insecure_disable_signature_validation(); // want "the token's signature is not checked"
    let unsigned = jsonwebtoken::insecure_decode::<Claims>(token); // want "the token's signature is not checked"
    let claims = insecure_decode_claims::<Claims>(token); // want "the token's signature is not checked"
}
"#,
    );
}

#[test]
fn key_id_read_before_the_token_is_verified() {
    // meilisearch: the header is read without checks to find the key, then `decode` verifies
    example(
        "token-signature-not-checked",
        r"
fn authenticate(token: &str, keys: &Keys) -> Result<Claims, Error> {
    let unverified = insecure_decode::<Claims>(token)?;
    let key = keys.find(&unverified.claims.key_id)?;
    Ok(decode::<Claims>(token, &key, &Validation::default())?.claims)
}
",
    );
}
