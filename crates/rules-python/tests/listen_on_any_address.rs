mod common;

use common::example;

#[test]
fn listen_on_any_address() {
    example(
        "listen-on-any-address",
        r#"
import socket


def serve(app):
    sock = socket.socket()
    sock.bind(("0.0.0.0", 8080))  # want "this listens on every network interface of the machine"
    sock.bind(("127.0.0.1", 8080))
    app.run(host="0.0.0.0")  # want "this listens on every network interface"
    app.run(host="localhost")
"#,
    );
}
