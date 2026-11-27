mod common;

use common::example;

#[test]
fn trust_all_certificates() {
    example(
        "trust-all-certificates",
        r#"
import java.security.cert.X509Certificate;
import javax.net.ssl.HostnameVerifier;
import javax.net.ssl.SSLSession;
import javax.net.ssl.X509TrustManager;

class Trusting implements X509TrustManager {
  public void checkClientTrusted(X509Certificate[] chain, String type) { // want "this `checkClientTrusted` accepts every certificate"
  }

  public void checkServerTrusted(X509Certificate[] chain, String type) { // want "this `checkServerTrusted` accepts every certificate"
    return;
  }

  public X509Certificate[] getAcceptedIssuers() {
    return new X509Certificate[0];
  }

  HostnameVerifier any = new HostnameVerifier() {
    public boolean verify(String host, SSLSession session) { // want "this `verify` accepts every host name"
      return true;
    }
  };
}
"#,
    );
}
