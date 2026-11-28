//! The rules about patterns that weaken security.

use super::common;

use common::example;

#[test]
fn ignored_privilege_change() {
    example(
        "ignored-privilege-change",
        r#"
#include <unistd.h>
#include <stdlib.h>

void drop(uid_t uid)
{
  setuid(uid); // want "the result of `setuid` is ignored"
  if (setgid(uid) != 0)
    exit(1);
}
"#,
    );
}

#[test]
fn chroot_without_chdir() {
    example(
        "chroot-without-chdir",
        r#"
#include <unistd.h>

int jail(const char *dir)
{
  return chroot(dir); // want "`chroot` is not followed by `chdir`"
}

int closed(const char *dir)
{
  if (chroot(dir) != 0)
    return -1;
  return chdir("/");
}
"#,
    );
}

#[test]
fn shell_command_from_variable() {
    example(
        "shell-command-from-variable",
        r#"
#include <stdio.h>
#include <stdlib.h>

void run(const char *cmd)
{
  system(cmd); // want "`system` runs a command built at run time through the shell"
  system("ls -l");
  FILE *p = popen(cmd, "r"); // want "`popen` runs a command built at run time through the shell"
  if (system(NULL))
    pclose(p);
}
"#,
    );
}

#[test]
fn insecure_temporary_file() {
    example(
        "insecure-temporary-file",
        r#"
#include <stdio.h>
#include <stdlib.h>

void temp(char *name)
{
  char *a = tmpnam(NULL); // want "`tmpnam` makes a name that another process can take"
  mktemp(name); // want "`mktemp` makes a name that another process can take"
  (void)a;
  mkstemp(name);
}
"#,
    );
}

#[test]
fn predictable_random_secret() {
    example(
        "predictable-random-secret",
        r#"
#include <stdlib.h>

struct session { int token; int count; };

void make(struct session *s)
{
  int session_key = rand(); // want "`session_key` is made with `rand`, whose output can be predicted"
  s->token = rand() % 1000; // want "`token` is made with `rand`"
  s->count = rand();
  (void)session_key;
}
"#,
    );
}

#[test]
fn weak_cryptography() {
    example(
        "weak-cryptography",
        r#"
#include <openssl/md5.h>
#include <openssl/evp.h>

void digest(const unsigned char *d, unsigned long n, unsigned char *out)
{
  MD5_CTX ctx;
  MD5_Init(&ctx); // want "`MD5_Init` uses an algorithm that is broken for security purposes"
  MD5_Update(&ctx, d, n); // want "`MD5_Update` uses an algorithm"
  MD5_Final(out, &ctx); // want "`MD5_Final` uses an algorithm"
  const EVP_MD *good = EVP_sha256();
  const EVP_MD *bad = EVP_sha1(); // want "`EVP_sha1` uses an algorithm"
  EVP_DigestInit(0, good);
  EVP_DigestInit(0, bad);
}
"#,
    );
}

#[test]
fn tls_verification_disabled() {
    example(
        "tls-verification-disabled",
        r#"
#include <curl/curl.h>
#include <openssl/ssl.h>

void setup(CURL *h, SSL_CTX *ctx)
{
  curl_easy_setopt(h, CURLOPT_SSL_VERIFYPEER, 0L); // want "this turns off the verification of the peer's certificate"
  curl_easy_setopt(h, CURLOPT_SSL_VERIFYPEER, 1L);
  SSL_CTX_set_verify(ctx, SSL_VERIFY_NONE, NULL); // want "this turns off the verification"
  SSL_CTX_set_verify(ctx, SSL_VERIFY_PEER, NULL);
}
"#,
    );
}

#[test]
fn hardcoded_password() {
    example(
        "hardcoded-password",
        r#"
struct login { const char *user; const char *password; };

void fill(struct login *l)
{
  const char *db_password = "hunter22"; // want "`db_password` is given a literal secret"
  const char *password_prompt = "Password:";
  l->password = "s3cr3t!x"; // want "`password` is given a literal secret"
  l->user = "admin";
  (void)db_password;
  (void)password_prompt;
}
"#,
    );
}

#[test]
fn world_writable_mode() {
    example(
        "world-writable-mode",
        r#"
#include <sys/stat.h>

void open_up(const char *path)
{
  chmod(path, 0777); // want "`chmod` lets every user write to the file"
  chmod(path, 0755);
  umask(0); // want "`umask` lets every user write to the file"
  umask(022);
}
"#,
    );
}

#[test]
fn check_then_open() {
    example(
        "check-then-open",
        r#"
#include <stdio.h>
#include <unistd.h>

FILE *open_checked(const char *path)
{
  if (access(path, W_OK) != 0) // want "the file is checked here and opened by name later"
    return NULL;
  return fopen(path, "w");
}
"#,
    );
}

#[test]
fn getwd() {
    example(
        "getwd",
        r#"
#include <unistd.h>

char *here(char *buf)
{
  return getwd(buf); // want "`getwd` cannot know the size of the buffer it fills"
}
"#,
    );
}

#[test]
fn format_from_variable() {
    example(
        "format-from-variable",
        r#"
#include <stdio.h>

struct msg { const char *text; };

void say(const char *msg, struct msg *m, FILE *f)
{
  printf(msg); // want "`msg` is used as the format of `printf`"
  fprintf(f, m->text); // want "`m->text` is used as the format of `fprintf`"
  printf("%s", msg);
  printf(msg, 1);
}
"#,
    );
}

#[test]
fn printf_writes_count() {
    example(
        "printf-writes-count",
        r#"
#include <stdio.h>

void count(const char *name)
{
  int n;
  printf("%s%n", name, &n); // want "the format has `%n`"
  printf("%d%%n", n);
}
"#,
    );
}

#[test]
fn c_random_generator() {
    example(
        "c-random-generator",
        r#"
#include <cstdlib>

int roll() {
  return std::rand() % 6; // want "`rand` uses the C library's random generator"
}
"#,
    );
}

#[test]
fn random_seeded_with_time() {
    example(
        "random-seeded-with-time",
        r#"
#include <cstdlib>
#include <ctime>
#include <random>

void setup() {
  std::srand(std::time(nullptr)); // want "seeded with the time"
  std::mt19937 engine(time(nullptr)); // want "seeded with the time"
  std::random_device device;
  std::mt19937 good(device());
}
"#,
    );
}
