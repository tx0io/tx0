mod common;

use common::example;

#[test]
fn unencrypted_connection() {
    example(
        "unencrypted-connection",
        r#"
import ftplib
from telnetlib import Telnet


def connect(host):
    a = ftplib.FTP(host)  # want "`ftplib.FTP` sends everything, passwords included, unencrypted"
    b = Telnet(host)  # want "`telnetlib.Telnet` sends"
    c = ftplib.FTP_TLS(host)
    return a, b, c
"#,
    );
}
