//! Rules about calls of the C library: results, sizes, buffers and security settings.

mod common;

use common::example;

#[test]
fn result_only_call_discarded() {
    example(
        "result-only-call-discarded",
        r#"
#include <ctype.h>
#include <string.h>

void shout(char *s)
{
  for (; *s; s++)
    toupper(*s); // want "the result of `toupper` is thrown away, and the call does nothing else"
  (void)strlen(s);
}
"#,
    );
}

#[test]
fn realloc_to_zero() {
    example(
        "realloc-to-zero",
        r#"
#include <stdlib.h>

void *shrink(void *p)
{
  return realloc(p, 0); // want "`realloc` with size zero may free the block or not"
}
"#,
    );
}

#[test]
fn allocation_of_zero_bytes() {
    example(
        "allocation-of-zero-bytes",
        r#"
#include <stdlib.h>

int *table(void)
{
  return malloc(0); // want "`malloc` is asked for zero bytes"
}
"#,
    );
}

#[test]
fn errno_declared_by_hand() {
    example(
        "errno-declared-by-hand",
        r#"
#include <stdio.h>

extern int errno; // want "`errno` is declared here, though the C library defines it"

int failed(void)
{
  return errno != 0;
}
"#,
    );
}

#[test]
fn main_parameters_unusual() {
    example(
        "main-parameters-unusual",
        r#"
int main(int argc) // want "`main` takes parameters that the standard does not define for it"
{
  return argc;
}
"#,
    );
}

#[test]
fn unchecked_null_result_used() {
    example(
        "unchecked-null-result-used",
        r#"
#include <stdlib.h>
#include <string.h>

size_t home_length(char *line)
{
  *strchr(line, '\n') = '\0'; // want "`strchr` may return a null pointer, which is used here without a check"
  strcpy(strchr(line, '\0'), "*");
  *strrchr(line, 0) = '.';
  return strlen(getenv("HOME")); // want "`getenv` may return a null pointer"
}
"#,
    );
}

#[test]
fn umask_zero() {
    example(
        "umask-zero",
        r#"
#include <sys/stat.h>

void daemonize(void)
{
  umask(0); // want "`umask(0)` lets files be created writable by every user"
}
"#,
    );
}

#[test]
fn outdated_tls_protocol() {
    example(
        "outdated-tls-protocol",
        r#"
#include <openssl/ssl.h>

SSL_CTX *make(void)
{
  SSL_CTX *ctx = SSL_CTX_new(TLSv1_client_method()); // want "`TLSv1_client_method` selects a protocol version older than TLS 1.2"
  SSL_CTX_set_min_proto_version(ctx, TLS1_VERSION); // want "`TLS1_VERSION` allows a protocol version older than TLS 1.2"
  return ctx;
}
"#,
    );
}

#[test]
fn short_asymmetric_key() {
    example(
        "short-asymmetric-key",
        r#"
#include <openssl/rsa.h>

int make(RSA *rsa, BIGNUM *e)
{
  return RSA_generate_key_ex(rsa, 1024, e, NULL); // want "`RSA_generate_key_ex` is given 1024 bits, fewer than 2048"
}
"#,
    );
}

#[test]
fn fixed_temporary_path() {
    example(
        "fixed-temporary-path",
        r#"
#include <stdio.h>

FILE *open_log(void)
{
  return fopen("/tmp/app.log", "w"); // want "`/tmp/app.log` is a fixed name in a directory every user can write to"
}
"#,
    );
}

#[test]
fn struct_compared_bytewise() {
    example(
        "struct-compared-bytewise",
        r#"
#include <string.h>

struct point { char tag; int x; };

int same(const struct point *a, const struct point *b)
{
  return memcmp(a, b, sizeof *a) == 0; // want "`memcmp` compares the padding of these structs as well as their fields"
}
"#,
    );
}

#[test]
fn string_copy_overlaps() {
    example(
        "string-copy-overlaps",
        r#"
#include <string.h>

void drop_first(char *s)
{
  strcpy(s, s + 1); // want "`strcpy` copies within one buffer, so source and destination overlap"
}
"#,
    );
}

#[test]
fn index_at_array_size() {
    example(
        "index-at-array-size",
        r#"
void terminate(void)
{
  char buf[32];
  int counts[8];
  buf[sizeof(buf)] = '\0'; // want "this index is the length of `buf`, one past its last element"
  counts[sizeof counts / sizeof counts[0]] = 0; // want "this index is the length of `counts`"
  buf[sizeof(buf) - 1] = '\0';
}
"#,
    );
}

#[test]
fn sizeof_char_factor() {
    example(
        "sizeof-char-factor",
        r#"
#include <stdlib.h>

char *buffer(size_t n)
{
  return malloc(n * sizeof(char)); // want "`sizeof(char)` is 1, so this factor does nothing"
}
"#,
    );
}

#[test]
fn fgets_result_ignored() {
    example(
        "fgets-result-ignored",
        r#"
#include <stdio.h>

void first_line(FILE *f, char *line, int n)
{
  fgets(line, n, f); // want "the result of `fgets` is not checked, so the end of the file goes unnoticed"
}
"#,
    );
}

#[test]
fn size_of_larger_buffer() {
    example(
        "size-of-larger-buffer",
        r#"
#include <stdio.h>

void names(const char *user)
{
  char name[16];
  char path[256];
  snprintf(name, sizeof path, "%s", user); // want "`name` holds 16 bytes but is passed with the size of `path`, 256"
  snprintf(path, sizeof path, "/home/%s", name);
}
"#,
    );
}
