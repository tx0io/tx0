mod common;

use common::example;

#[test]
fn hardcoded_session_key() {
    example(
        "hardcoded-session-key",
        r#"package p

import (
	"os"

	"github.com/gorilla/securecookie"
	"github.com/gorilla/sessions"
)

var store = sessions.NewCookieStore([]byte("super-secret-key")) // want "this session key is fixed in the source"

func setup() {
	s := securecookie.New([]byte("0123456789abcdef0123456789abcdef"), nil) // want "this session key is fixed in the source"
	fs := sessions.NewFilesystemStore("/tmp/sessions", make([]byte, 32)) // want "this session key is fixed"
	good := sessions.NewCookieStore([]byte(os.Getenv("SESSION_KEY")))
	random := securecookie.New(securecookie.GenerateRandomKey(32), securecookie.GenerateRandomKey(32))
	_, _, _, _ = s, fs, good, random
}
"#,
    );
}
