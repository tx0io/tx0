//! Rules about enums, cryptography settings, signal handlers and mutable state.

mod common;

use common::example;

#[test]
fn enum_compared_with_other_enum() {
    example(
        "enum-compared-with-other-enum",
        r#"
enum color { RED, GREEN };
enum shape { ROUND, SQUARE };

int is_round(enum color c, enum shape s)
{
  if (c == ROUND) // want "`c` is compared with `ROUND`, an enumerator of another enum"
    return 1;
  return s == SQUARE;
}
"#,
    );
}

#[test]
fn literal_cryptographic_key() {
    example(
        "literal-cryptographic-key",
        r#"
#include <openssl/evp.h>

int start(EVP_CIPHER_CTX *ctx, const unsigned char *iv)
{
  return EVP_EncryptInit_ex(ctx, EVP_aes_128_cbc(), NULL, (const unsigned char *)"0123456789abcdef", iv); // want "the key given to `EVP_EncryptInit_ex` is a string literal"
}
"#,
    );
}

#[test]
fn ecb_cipher_mode() {
    example(
        "ecb-cipher-mode",
        r#"
#include <openssl/evp.h>

const EVP_CIPHER *cipher(void)
{
  return EVP_aes_128_ecb(); // want "`EVP_aes_128_ecb` encrypts in ECB mode, which shows patterns of the plaintext"
}
"#,
    );
}

#[test]
fn signal_handler_writes_plain_global() {
    example(
        "signal-handler-writes-plain-global",
        r#"
#include <signal.h>

static int stop;
static volatile sig_atomic_t done;

void on_term(int s)
{
  stop = 1; // want "the signal handler writes `stop`, which is not `volatile sig_atomic_t`"
  done = 1;
}

void setup(void)
{
  signal(SIGTERM, on_term);
}
"#,
    );
}

#[test]
fn mutable_global_variable() {
    example(
        "mutable-global-variable",
        r#"
static const int limit = 10;
int retry_count = 3; // want "`retry_count` is a variable at file scope that any code can change"
static const char *const names[] = { "a", "b" };

int next(void)
{
  return retry_count + limit + (names[0] != 0);
}
"#,
    );
}

#[test]
fn pointer_parameter_could_be_const() {
    example(
        "pointer-parameter-could-be-const",
        r#"
struct list { int n; int *items; };

int count(struct list *l) // want "`l` is only read through and could point to `const`"
{
  return l ? l->n : 0;
}

void clear(struct list *l)
{
  l->n = 0;
}
"#,
    );
}
