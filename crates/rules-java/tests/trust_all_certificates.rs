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

#[test]
fn trust_all_certificates_hostname_unchecked() {
    example(
        "trust-all-certificates",
        r#"
import javax.net.ssl.HostnameVerifier;
import javax.net.ssl.HttpsURLConnection;
import javax.net.ssl.SSLSession;
import org.apache.http.conn.ssl.NoopHostnameVerifier;

class Connections {
  void open(HttpsURLConnection connection) {
    connection.setHostnameVerifier((host, session) -> true); // want "this hostname verifier accepts every host name"
    connection.setHostnameVerifier((host, session) -> host.equals("api.internal"));
    HttpsURLConnection.setDefaultHostnameVerifier(NoopHostnameVerifier.INSTANCE); // want "accepts every host"
    Object noop = new NoopHostnameVerifier(); // want "accepts every host"
  }
}

class AnyHost implements HostnameVerifier {
  public boolean verify(String host, SSLSession session) { // want "accepts every host"
    return true;
  }
}
"#,
    );
}
