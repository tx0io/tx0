mod common;

use common::example;

#[test]
fn certificate_validation_disabled() {
    example(
        "certificate-validation-disabled",
        r#"
using System.Net;
using System.Net.Http;

class Client
{
    HttpClient Make()
    {
        ServicePointManager.ServerCertificateValidationCallback = (s, c, ch, e) => true; // want "this callback accepts every certificate"
        var handler = new HttpClientHandler();
        handler.ServerCertificateCustomValidationCallback = delegate { return true; }; // want "this callback accepts every certificate"
        handler.ServerCertificateCustomValidationCallback = (m, c, ch, e) => e == System.Net.Security.SslPolicyErrors.None;
        return new HttpClient(handler);
    }
}
"#,
    );
}
