use crate::common::example;

#[test]
fn listen_on_all_interfaces() {
    example(
        "listen-on-all-interfaces",
        r#"
fn f() {
    let a = std::net::TcpListener::bind("0.0.0.0:8080"); // want "accepts connections on every network interface"
    let b = std::net::TcpListener::bind("127.0.0.1:8080");
}
"#,
    );
}
