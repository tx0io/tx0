//! Rules about cryptography, `database/sql` and tests.

mod common;

use common::example;

#[test]
fn raw_block_encryption() {
    example(
        "raw-block-encryption",
        r#"package p

import (
	"crypto/aes"
	"crypto/cipher"
)

func seal(key, dst, src []byte) error {
	block, err := aes.NewCipher(key)
	if err != nil {
		return err
	}
	block.Encrypt(dst, src) // want "the block cipher is applied directly, one block at a time"
	gcm, err := cipher.NewGCM(block)
	if err != nil {
		return err
	}
	gcm.Seal(dst[:0], src[:12], src, nil)
	return nil
}
"#,
    );
}

#[test]
fn constant_cipher_key() {
    example(
        "constant-cipher-key",
        r#"package p

import (
	"crypto/aes"
	"crypto/hmac"
	"crypto/sha256"
)

func keys(secret []byte) {
	aes.NewCipher([]byte("0123456789abcdef")) // want "the key is written in the program"
	hmac.New(sha256.New, []byte("signing-key")) // want "the key is written in the program"
	aes.NewCipher(secret)
}
"#,
    );
}

#[test]
fn weak_elliptic_curve() {
    example(
        "weak-elliptic-curve",
        r#"package p

import (
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
)

func generate() {
	ecdsa.GenerateKey(elliptic.P224(), rand.Reader) // want "P-224 offers about 112 bits of security"
	ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
}
"#,
    );
}

#[test]
fn weak_password_hashing() {
    example(
        "weak-password-hashing",
        r#"package p

import (
	"crypto/sha256"

	"golang.org/x/crypto/bcrypt"
	"golang.org/x/crypto/pbkdf2"
)

func hash(pw, salt []byte) {
	bcrypt.GenerateFromPassword(pw, 4) // want "a bcrypt cost of 4 makes each guess cheap"
	bcrypt.GenerateFromPassword(pw, bcrypt.MinCost) // want "a bcrypt cost of 4 makes each guess cheap"
	bcrypt.GenerateFromPassword(pw, bcrypt.DefaultCost)
	pbkdf2.Key(pw, salt, 1000, 32, sha256.New) // want "PBKDF2 iterations of 1000 makes each guess cheap"
	pbkdf2.Key(pw, salt, 600000, 32, sha256.New)
}
"#,
    );
}

#[test]
fn timing_unsafe_mac_compare() {
    example(
        "timing-unsafe-mac-compare",
        r#"package p

import (
	"bytes"
	"crypto/hmac"
)

var constantTime = hmac.Equal

func verify(expectedMAC, got []byte, machine, other []byte) bool {
	if bytes.Equal(machine, other) {
		return false
	}
	return bytes.Equal(expectedMAC, got) // want "the comparison stops at the first differing byte, which leaks timing"
}
"#,
    );
}

#[test]
fn tls_renegotiation() {
    example(
        "tls-renegotiation",
        r#"package p

import "crypto/tls"

var config = &tls.Config{
	MinVersion:    tls.VersionTLS12,
	Renegotiation: tls.RenegotiateFreelyAsClient, // want "renegotiation is accepted any number of times"
}
"#,
    );
}

#[test]
fn narrowing_parsed_int() {
    example(
        "narrowing-parsed-int",
        r#"package p

import "strconv"

func size(s string) (int32, error) {
	n, err := strconv.Atoi(s)
	if err != nil {
		return 0, err
	}
	return int32(n), nil // want "`n` may not fit and wraps around"
}

func checked(s string) (int32, error) {
	n, err := strconv.Atoi(s)
	if err != nil || n > 1<<31-1 || n < 0 {
		return 0, err
	}
	return int32(n), nil
}

func sized(s string) int32 {
	n, _ := strconv.ParseInt(s, 10, 32)
	return int32(n)
}
"#,
    );
}

#[test]
fn query_rows_dropped() {
    example(
        "query-rows-dropped",
        r#"package p

import "database/sql"

func mark(db *sql.DB) error {
	db.Query("UPDATE jobs SET done = true") // want "the rows are dropped without `Close`, so their connection is never returned"
	_, err := db.Query("DELETE FROM jobs WHERE done") // want "the rows are dropped without `Close`, so their connection is never returned"
	if err != nil {
		return err
	}
	rows, err := db.Query("SELECT id FROM jobs")
	if err != nil {
		return err
	}
	return rows.Close()
}
"#,
    );
}

#[test]
fn select_run_with_exec() {
    example(
        "select-run-with-exec",
        r#"package p

import "database/sql"

func count(db *sql.DB) error {
	_, err := db.Exec("SELECT count(*) FROM users") // want "`Exec` discards the rows of this `SELECT`"
	if err != nil {
		return err
	}
	_, err = db.Exec("DELETE FROM users WHERE id = ?", 1)
	return err
}
"#,
    );
}

#[test]
fn placeholder_count_mismatch() {
    example(
        "placeholder-count-mismatch",
        r#"package p

import "database/sql"

func find(db *sql.DB, a, b int) {
	db.Query("SELECT * FROM t WHERE a = ? AND b = ?", a) // want "the statement has 2 placeholders but 1 values are passed"
	db.Query("SELECT * FROM t WHERE a = $1 AND b = $2", a, b)
	db.Exec("UPDATE t SET a = $1 WHERE b = $3", a, b) // want "the statement has 3 placeholders but 2 values are passed"
	db.Query("SELECT '?' FROM t WHERE a = ?", a)
}
"#,
    );
}

fn messages(rule: &str, path: &str, text: &str) -> Vec<String> {
    use tx0_config::Effective;
    use tx0_diagnostics::suppress::Date;
    use tx0_go_rules::{pack_with, rules};
    let rule = rules().into_iter().find(|r| r.info().id == format!("tx0/go:{rule}")).expect("rule exists");
    let info = rule.info();
    let effective = Effective {
        rule: info.id.clone(),
        level: info.level,
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    };
    let today = Date { year: 2026, month: 1, day: 1 };
    let report =
        tx0_rule::check_file(&pack_with(Vec::new()), &[(rule.as_ref(), &effective)], path, text, today);
    report.findings.into_iter().map(|f| f.message).collect()
}

#[test]
fn testmain_skips_run() {
    let missing =
        "package p\n\nimport \"testing\"\n\nfunc TestMain(m *testing.M) {\n\tsetup()\n}\n\nfunc setup() {}\n";
    assert_eq!(
        messages("testmain-skips-run", "p/main_test.go", missing),
        ["`TestMain` does not call `Run`, so the tests are never run"]
    );
    assert!(messages("testmain-skips-run", "p/main.go", missing).is_empty());
    let fine = "package p\n\nimport (\n\t\"os\"\n\t\"testing\"\n)\n\nfunc TestMain(m *testing.M) {\n\tos.Exit(m.Run())\n}\n";
    assert!(messages("testmain-skips-run", "p/main_test.go", fine).is_empty());
}

#[test]
fn parallel_test_sets_env() {
    let text = r#"package p

import "testing"

func TestConfig(t *testing.T) {
	t.Parallel()
	t.Setenv("HOME", "/tmp")
}

func TestAlone(t *testing.T) {
	t.Setenv("HOME", "/tmp")
	t.Run("sub", func(t *testing.T) {
		t.Parallel()
	})
}
"#;
    assert_eq!(
        messages("parallel-test-sets-env", "p/config_test.go", text),
        ["`Setenv` in a parallel test panics"]
    );
}

#[test]
fn benchmark_ignores_n() {
    let text = r#"package p

import "testing"

func BenchmarkOnce(b *testing.B) {
	parse("x")
}

func BenchmarkLoop(b *testing.B) {
	for i := 0; i < b.N; i++ {
		parse("x")
	}
}

func BenchmarkHelper(b *testing.B) {
	run(b)
}

func parse(string)      {}
func run(b *testing.B) {}
"#;
    assert_eq!(
        messages("benchmark-ignores-n", "p/parse_test.go", text),
        ["the benchmark never uses `b.N`, so the work runs once"]
    );
}

#[test]
fn unauthenticated_cipher_mode() {
    example(
        "unauthenticated-cipher-mode",
        r#"package p

import (
	"crypto/aes"
	"crypto/cipher"
)

func encrypt(key, iv, dst, src []byte) {
	block, _ := aes.NewCipher(key)
	cipher.NewCBCEncrypter(block, iv).CryptBlocks(dst, src) // want "CBC does not detect changes to the ciphertext"
}
"#,
    );
}
