mod common;

use common::example;

#[test]
fn request_path_in_file_access() {
    example(
        "request-path-in-file-access",
        r#"package p

import (
	"net/http"
	"os"
	"path/filepath"
)

func serve(w http.ResponseWriter, r *http.Request) {
	name := r.URL.Query().Get("name")
	data, _ := os.ReadFile(filepath.Join("/srv/files", name)) // want "`os.ReadFile` is given a path taken from the request"
	w.Write(data)
	http.ServeFile(w, r, r.FormValue("file")) // want "`http.ServeFile` is given a path taken from the request"
	checked := r.FormValue("doc")
	if !filepath.IsLocal(checked) {
		return
	}
	os.Remove(filepath.Join("/srv", checked))
	os.Remove(filepath.Join("/srv", filepath.Base(r.FormValue("x"))))
}
"#,
    );
}

#[test]
fn open_redirect() {
    example(
        "open-redirect",
        r#"package p

import (
	"net/http"
	"strings"
)

func login(w http.ResponseWriter, r *http.Request) {
	next := r.URL.Query().Get("next")
	if next == "" {
		next = "/"
	}
	http.Redirect(w, r, next, http.StatusFound) // want "the redirect goes to a location taken from the request"
}

func back(w http.ResponseWriter, r *http.Request) {
	to := r.FormValue("to")
	if !strings.HasPrefix(to, "/") {
		to = "/"
	}
	http.Redirect(w, r, to, http.StatusFound)
	http.Redirect(w, r, "/home", http.StatusFound)
}
"#,
    );
}

#[test]
fn request_url_fetched() {
    example(
        "request-url-fetched",
        r#"package p

import "net/http"

func proxy(w http.ResponseWriter, r *http.Request) {
	resp, err := http.Get(r.URL.Query().Get("url")) // want "`http.Get` is given an address taken from the request"
	if err != nil {
		return
	}
	defer resp.Body.Close()
	target := "https://api.example.com/" + r.FormValue("id")
	req, _ := http.NewRequest("GET", target, nil) // want "`http.NewRequest` is given an address taken from the request"
	_ = req
}
"#,
    );
}

#[test]
fn request_value_in_command() {
    example(
        "request-value-in-command",
        r#"package p

import (
	"net/http"
	"os/exec"
)

func convert(w http.ResponseWriter, r *http.Request) {
	file := r.FormValue("file")
	exec.Command("convert", file, "out.png").Run() // want "`exec.Command` is given a value taken from the request"
	exec.Command("convert", "in.png", "out.png").Run()
}
"#,
    );
}

#[test]
fn request_value_in_environment() {
    example(
        "request-value-in-environment",
        r#"package p

import (
	"net/http"
	"os"
)

func handle(w http.ResponseWriter, r *http.Request) {
	os.Setenv("LANG", r.Header.Get("Accept-Language")) // want "the environment of the process is set from the request"
	os.Setenv("MODE", "web")
}
"#,
    );
}

#[test]
fn request_value_logged() {
    example(
        "request-value-logged",
        r#"package p

import (
	"log"
	"net/http"
)

func handle(w http.ResponseWriter, r *http.Request) {
	user := r.FormValue("user")
	log.Printf("login failed for %s", user) // want "`log.Printf` writes a value taken from the request as it is"
	log.Printf("login failed for %d", len(user))
}
"#,
    );
}

#[test]
fn ssh_host_key_ignored() {
    example(
        "ssh-host-key-ignored",
        r#"package p

import "golang.org/x/crypto/ssh"

func config(user string, key ssh.PublicKey) []*ssh.ClientConfig {
	return []*ssh.ClientConfig{
		{User: user, HostKeyCallback: ssh.InsecureIgnoreHostKey()}, // want "the SSH client accepts every host key"
		{User: user, HostKeyCallback: ssh.FixedHostKey(key)},
	}
}
"#,
    );
}

#[test]
fn constant_salt() {
    example(
        "constant-salt",
        r#"package p

import (
	"crypto/sha256"

	"golang.org/x/crypto/pbkdf2"
)

var fixed = []byte("s3cr3t-salt")

func hash(password, salt []byte) [][]byte {
	local := []byte{1, 2, 3, 4}
	return [][]byte{
		pbkdf2.Key(password, []byte("s3cr3t-salt"), 4096, 32, sha256.New), // want "the salt is written into the program"
		pbkdf2.Key(password, fixed, 4096, 32, sha256.New), // want "the salt is written into the program"
		pbkdf2.Key(password, local, 4096, 32, sha256.New), // want "the salt is written into the program"
		pbkdf2.Key(password, salt, 4096, 32, sha256.New),
	}
}
"#,
    );
}

#[test]
fn constant_iv() {
    example(
        "constant-iv",
        r#"package p

import (
	"crypto/aes"
	"crypto/cipher"
	"crypto/rand"
)

func encrypt(key, data []byte) []byte {
	block, _ := aes.NewCipher(key)
	out := make([]byte, len(data))
	cipher.NewCBCEncrypter(block, []byte("0123456789abcdef")).CryptBlocks(out, data) // want "the IV or nonce is the same for every message"
	zero := make([]byte, aes.BlockSize)
	cipher.NewCTR(block, zero).XORKeyStream(out, data) // want "the IV or nonce is the same for every message"
	iv := make([]byte, aes.BlockSize)
	rand.Read(iv)
	cipher.NewCTR(block, iv).XORKeyStream(out, data)
	gcm, _ := cipher.NewGCM(block)
	return gcm.Seal(nil, []byte("fixed-nonce!"), data, nil) // want "the IV or nonce is the same for every message"
}
"#,
    );
}

#[test]
fn password_fast_hash() {
    example(
        "password-fast-hash",
        r#"package p

import (
	"crypto/sha256"
	"crypto/sha1"
)

type user struct{ Password string }

func store(u user, password string, data []byte) {
	_ = sha256.Sum256([]byte(password)) // want "`password` is hashed with a fast hash"
	_ = sha1.Sum([]byte(u.Password)) // want "`Password` is hashed with a fast hash"
	_ = sha256.Sum256(data)
}
"#,
    );
}

#[test]
fn rsa_pkcs1v15_encryption() {
    example(
        "rsa-pkcs1v15-encryption",
        r#"package p

import (
	"crypto/rand"
	"crypto/rsa"
	"crypto/sha256"
)

func seal(pub *rsa.PublicKey, msg []byte) ([]byte, []byte) {
	a, _ := rsa.EncryptPKCS1v15(rand.Reader, pub, msg) // want "`rsa.EncryptPKCS1v15` uses the PKCS #1 v1.5 padding"
	b, _ := rsa.EncryptOAEP(sha256.New(), rand.Reader, pub, msg, nil)
	return a, b
}
"#,
    );
}

#[test]
fn jwt_unverified() {
    example(
        "jwt-unverified",
        r#"package p

import "github.com/golang-jwt/jwt/v5"

func read(token string, parser *jwt.Parser, claims jwt.MapClaims) {
	parser.ParseUnverified(token, claims) // want "the token is parsed without checking its signature"
	_ = jwt.SigningMethodNone // want "the algorithm `none` signs nothing"
	_ = jwt.SigningMethodHS256
}
"#,
    );
}

#[test]
fn command_from_path() {
    example(
        "command-from-path",
        r#"package p

import "os/exec"

func run() {
	exec.Command("git", "status").Run() // want "`git` is looked up in the directories of `PATH`"
	exec.Command("/usr/bin/git", "status").Run()
}
"#,
    );
}

#[test]
fn hardcoded_ip_address() {
    example(
        "hardcoded-ip-address",
        r#"package p

var (
	db      = "10.20.0.7:5432" // want "the IP address 10.20.0.7 is written into the source"
	local   = "127.0.0.1:8080"
	any     = "0.0.0.0"
	doc     = "192.0.2.10"
	version = "1.02.3.4"
	dns     = "8.8.8.8" // want "the IP address 8.8.8.8 is written into the source"
)
"#,
    );
}

#[test]
fn unencrypted_request() {
    example(
        "unencrypted-request",
        r#"package p

import "net/http"

func fetch() {
	http.Get("http://api.partner.net/v1/orders") // want "the request goes over `http`"
	http.Get("https://api.partner.net/v1/orders")
	http.Get("http://localhost:8080/health")
	http.Get("http://metrics.default.svc/metrics")
}
"#,
    );
}

#[test]
fn secret_in_literal() {
    example(
        "secret-in-literal",
        r#"package p

const (
	awsKey  = "AKIAIOSFODNN7ABCDEFG" // want "this string holds an AWS access key id"
	example = "AKIAIOSFODNN7EXAMPLE"
	github  = "ghp_aBcDeFgHiJkLmNoPqRsTuVwXyZ0123456789" // want "this string holds a GitHub token"
	marker  = "-----BEGIN RSA PRIVATE KEY-----"
)

var key = "-----BEGIN PRIVATE KEY-----\nMIIBVQIBADANBgkqhkiG9w0BAQEFAASCAT8wggE7AgEAAkEA\n-----END PRIVATE KEY-----" // want "this string holds a private key"
"#,
    );
}

#[test]
fn stat_then_create() {
    example(
        "stat-then-create",
        r#"package p

import "os"

func ensure(path string, data []byte) error {
	if _, err := os.Stat(path); os.IsNotExist(err) {
		return os.WriteFile(path, data, 0o600) // want "`os.WriteFile` creates `path` after a separate check that it is missing"
	}
	return nil
}

func exclusive(path string) error {
	if _, err := os.Stat(path); os.IsNotExist(err) {
		f, err := os.OpenFile(path, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0o600)
		if err != nil {
			return err
		}
		return f.Close()
	}
	return nil
}
"#,
    );
}

#[test]
fn listen_all_interfaces() {
    example(
        "listen-all-interfaces",
        r#"package p

import (
	"net"
	"net/http"
)

func serve() {
	net.Listen("tcp", "0.0.0.0:9000") // want "`0.0.0.0:9000` accepts connections on every network interface"
	net.Listen("tcp", "127.0.0.1:9000")
	http.ListenAndServe(":8080", nil)
}
"#,
    );
}

#[test]
fn goroutine_dump_in_response() {
    example(
        "goroutine-dump-in-response",
        r#"package p

import (
	"log"
	"net/http"
	"runtime/debug"
)

func handle(w http.ResponseWriter, r *http.Request) {
	defer func() {
		if err := recover(); err != nil {
			log.Printf("panic: %v\n%s", err, debug.Stack())
			http.Error(w, string(debug.Stack()), http.StatusInternalServerError) // want "a stack trace is sent to the client"
		}
	}()
	w.Write(debug.Stack()) // want "a stack trace is sent to the client"
}
"#,
    );
}

#[test]
fn bidi_control_character() {
    let text = "package p\n\nfunc f(admin bool) bool {\n\t/* \u{202e} } \u{2066}if admin\u{2069} \u{2066} begin admins only */ // want \"U+202E\"\n\treturn admin\n}\n";
    let pack = tx0_go_rules::pack_with(Vec::new());
    let rule = tx0_go_rules::rules()
        .into_iter()
        .find(|r| r.info().id == "tx0/go:bidi-control-character")
        .expect("rule exists");
    let report = tx0_rule::testing::run(&pack, rule.as_ref(), text);
    let messages: Vec<_> = report.findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(messages.len(), 4, "{messages:?}");
    assert!(messages[0].contains("U+202E"), "{messages:?}");
    assert!(messages[1].contains("U+2066"), "{messages:?}");
    assert!(
        tx0_rule::testing::run(&pack, rule.as_ref(), "package p\n\nvar s = \"\\u202e\"\n")
            .findings
            .is_empty()
    );
}

#[test]
fn deprecated_standard_api() {
    example(
        "deprecated-standard-api",
        r#"package p

import (
	"io/ioutil"
	"os"
	"reflect"
	"strings"
)

func f(path string, v reflect.Value) (string, error) {
	data, err := ioutil.ReadFile(path) // want "`ioutil.ReadFile` is deprecated"
	_ = v.InterfaceData() // want "`v.InterfaceData()` is deprecated"
	_, _ = os.ReadFile(path)
	return strings.Title(string(data)), err // want "`strings.Title` is deprecated"
}
"#,
    );
}

#[test]
fn insecure_cipher_suite() {
    example(
        "insecure-cipher-suite",
        r#"package p

import "crypto/tls"

var config = &tls.Config{
	CipherSuites: []uint16{
		tls.TLS_RSA_WITH_RC4_128_SHA, // want "the cipher suite `TLS_RSA_WITH_RC4_128_SHA` is insecure"
		tls.TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256,
	},
}
"#,
    );
}

#[test]
fn bidi_control_character_example() {
    example(
        "bidi-control-character",
        "package p\n\nfunc f(admin bool) bool {\n\t/* \u{202e} } if admin { */ // want \"U+202E\"\n\t/* a plain comment */\n\treturn admin\n}\n",
    );
}
