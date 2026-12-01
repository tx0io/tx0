use crate::common::example;

#[test]
fn tls_verification_disabled() {
    example(
        "tls-verification-disabled",
        r#"
fn client(builder: ClientBuilder, ctx: &mut SslContextBuilder) {
    let c = builder.danger_accept_invalid_certs(true).build(); // want "`danger_accept_invalid_certs` turns off TLS verification"
    ctx.set_verify(SslVerifyMode::NONE); // want "`set_verify`"
    ctx.set_verify(SslVerifyMode::PEER);
    let d = builder.danger_accept_invalid_certs(false);
    let e = builder.tls_danger_accept_invalid_certs(true); // want "`tls_danger_accept_invalid_certs` turns off TLS verification"
    let f = builder.tls_danger_accept_invalid_hostnames(true); // want "`tls_danger_accept_invalid_hostnames` turns off TLS verification"
}
"#,
    );
}
