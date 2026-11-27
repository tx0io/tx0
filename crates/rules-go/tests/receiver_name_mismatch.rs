mod common;

use common::example;

#[test]
fn receiver_name_mismatch() {
    example(
        "receiver-name-mismatch",
        r#"package p

type server struct{}

func (s *server) start() {}

func (srv *server) stop() {} // want "the receiver is named `srv` here but `s` in other methods of `server`"

func (s server) name() string { return "" }

type client struct{}

func (self *client) dial() {} // want "the receiver is named `self`"
"#,
    );
}
