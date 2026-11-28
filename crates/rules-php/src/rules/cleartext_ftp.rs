use tx0_rule::Context;

use crate::syntax::calls;

rule! {
    /// `ftp_connect($host)`: FTP sends the password and the files in clear text, readable
    /// by anyone on the network path. `ftp_ssl_connect` encrypts the connection, and SFTP
    /// is better still.
    CleartextFtp,
    "cleartext-ftp",
    Recommended,
    Warning,
    ["security", "cwe-319"],
    "an FTP connection is opened without encryption",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("ftp_connect") {
        return;
    }
    let found: Vec<_> = calls(cx).filter(|c| c.name() == "ftp_connect").map(|c| c.node).collect();
    for node in found {
        cx.report(node, "FTP sends the password and data unencrypted")
            .note("use `ftp_ssl_connect` or SFTP")
            .emit();
    }
}
