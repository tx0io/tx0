//! What tells a credential from text that only looks like one: how random a value is, the
//! placeholders people write in its stead, and the names it is assigned to.

/// The Shannon entropy of the bytes of `s`, in bits per byte. Random base64 of the lengths
/// keys have comes out above 4.5, random hexadecimal near 3.7, and words or repeated
/// characters well below 3.
pub(crate) fn entropy(s: &[u8]) -> f64 {
    if s.is_empty() {
        return 0.0;
    }
    let mut counts = [0u32; 256];
    for &b in s {
        counts[usize::from(b)] += 1;
    }
    #[allow(clippy::cast_precision_loss)]
    let len = s.len() as f64;
    counts
        .iter()
        .filter(|&&c| c > 0)
        .map(|&c| {
            let p = f64::from(c) / len;
            -p * p.log2()
        })
        .sum()
}

/// How many of lowercase letters, uppercase letters, digits and other characters `s` has.
pub(crate) fn classes(s: &[u8]) -> usize {
    let mut seen = [false; 4];
    for &b in s {
        let class = if b.is_ascii_lowercase() {
            0
        } else if b.is_ascii_uppercase() {
            1
        } else if b.is_ascii_digit() {
            2
        } else {
            3
        };
        seen[class] = true;
    }
    seen.iter().filter(|&&s| s).count()
}

/// Words that mark a value as an example or a stand-in, compared without case.
const STAND_INS: &[&str] = &[
    "example",
    "sample",
    "dummy",
    "fake",
    "placeholder",
    "changeme",
    "change_me",
    "change-me",
    "replace",
    "your",
    "redacted",
    "xxxx",
    "****",
    "....",
    "<",
    ">",
    "${",
    "{{",
    "}}",
    "%s",
    "%(",
    "%d",
    "$(",
    "lorem",
    "ipsum",
    "insert",
    "todo",
    "fixme",
    "secret",
    "password",
    "passwd",
    "token",
    "test",
    "demo",
    "foobar",
    "notreal",
    "not_real",
    "not-real",
    "invalid",
    "abcdef",
    "123456",
    "qwerty",
    "asdf",
    "mock",
];

/// Whether `value` is a stand-in for a credential rather than one: it names itself an
/// example, holds a template marker, or repeats one character.
pub(crate) fn is_stand_in(value: &[u8]) -> bool {
    // Letters written as digits or symbols, as in `P@ssw0rd`, are read as the letters.
    let lower: Vec<u8> = value
        .iter()
        .map(|b| match b.to_ascii_lowercase() {
            b'0' => b'o',
            b'1' => b'i',
            b'3' => b'e',
            b'4' | b'@' => b'a',
            b'5' | b'$' => b's',
            b'7' => b't',
            other => other,
        })
        .collect();
    let plain = value.to_ascii_lowercase();
    if STAND_INS
        .iter()
        .any(|w| contains(&plain, w.as_bytes()) || (w.len() >= 6 && contains(&lower, w.as_bytes())))
    {
        return true;
    }
    // Six of one character in a row: aaaaaa, 000000, ------.
    if value.windows(6).any(|w| w.iter().all(|&b| b == w[0])) {
        return true;
    }
    sequential(value)
}

/// Whether most of a value counts up, as `abcdef12`, `A1B2C3D4` and `0123456789` do.
fn sequential(value: &[u8]) -> bool {
    if value.len() < 8 {
        return false;
    }
    (1..=2).any(|stride| {
        let steps = value.windows(stride + 1).filter(|w| w[stride] == w[0].wrapping_add(1)).count();
        steps * 10 >= (value.len() - stride) * 6
    })
}

/// Whether a value is base64 of readable text, as test values often are (`c2VjcmV0` is
/// `secret`), rather than of the random bytes keys are made of.
pub(crate) fn encodes_text(value: &[u8]) -> bool {
    let mixed = value.iter().any(u8::is_ascii_lowercase) && value.iter().any(u8::is_ascii_uppercase);
    if !mixed
        || value.len() < 8
        || !value.iter().all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
    {
        return false;
    }
    crate::verify::base64(value).is_some_and(|decoded| {
        decoded.len() >= 4
            && decoded.iter().all(|&b| b.is_ascii_graphic() || matches!(b, b' ' | b'\n' | b'\r' | b'\t'))
    })
}

pub(crate) fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || haystack.windows(needle.len()).any(|w| w == needle)
}

/// Whether a value that a template matched is random enough to be a key: long runs of
/// one character or a known stand-in say it is an example.
pub(crate) fn plausible_key(value: &[u8], min_entropy: f64) -> bool {
    !is_stand_in(value) && entropy(value) >= min_entropy
}

/// The words of a name: `db_password`, `dbPassword`, `DB-PASSWORD` and `db.password` all
/// give `["db", "password"]`.
pub(crate) fn words(name: &[u8]) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut previous: u8 = 0;
    for &b in name {
        if b.is_ascii_alphanumeric() {
            // A lowercase letter or digit followed by an uppercase letter starts a word.
            if b.is_ascii_uppercase()
                && (previous.is_ascii_lowercase() || previous.is_ascii_digit())
                && !word.is_empty()
            {
                words.push(std::mem::take(&mut word));
            }
            word.push(char::from(b.to_ascii_lowercase()));
        } else if !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        previous = b;
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// What kind of credential a name says its value is, from its last words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NameKind {
    Password,
    Secret,
    Token,
    ApiKey,
    PrivateKey,
}

/// The kind of credential a name holds, judged by how it ends: `db_password`, `apiKey`,
/// `GITHUB_TOKEN`, `client_secret`. A name that goes on after the word, such as
/// `password_field` or `token_url`, names something else.
pub(crate) fn name_kind(name: &[u8]) -> Option<NameKind> {
    let words = words(name);
    let last = words.last()?.as_str();
    let before = words.len().checked_sub(2).map(|i| words[i].as_str());
    // Words before the last one that make it a description of the credential rather than
    // the credential: `password_hash`, `token_type` end otherwise, but `old_password`,
    // `new_password` and `confirm_password` are passwords, and are left to the reader.
    if words.iter().any(|w| NOT_SECRET_WORDS.contains(&w.as_str())) {
        return None;
    }
    match last {
        "password" | "passwd" | "pwd" | "passphrase" => Some(NameKind::Password),
        // `pass` is a password only after a word that says whose: `DB_PASS`, `smtp_pass`;
        // `first_pass` and `bypass` are something else.
        "pass" if before.is_some_and(|w| PASS_OWNERS.contains(&w)) => Some(NameKind::Password),
        "secret" => Some(NameKind::Secret),
        "token" | "apitoken" | "accesstoken" | "authtoken" | "bearer" => Some(NameKind::Token),
        "apikey" | "secretkey" | "accesskey" | "privatekey" | "authkey" | "secret_key" => match last {
            "privatekey" => Some(NameKind::PrivateKey),
            "secretkey" => Some(NameKind::Secret),
            _ => Some(NameKind::ApiKey),
        },
        "key" => match before? {
            "api" | "access" | "auth" | "app" | "client" | "consumer" | "subscription" | "master"
            | "account" | "service" | "admin" | "license" => Some(NameKind::ApiKey),
            "secret" | "signing" | "encryption" | "session" | "hmac" | "jwt" | "cookie" => {
                Some(NameKind::Secret)
            }
            "private" => Some(NameKind::PrivateKey),
            _ => None,
        },
        _ => None,
    }
}

/// Words before `pass` that make it a password.
const PASS_OWNERS: &[&str] = &[
    "db",
    "user",
    "admin",
    "root",
    "smtp",
    "mail",
    "email",
    "ftp",
    "sql",
    "mysql",
    "postgres",
    "pg",
    "redis",
    "rabbit",
    "rabbitmq",
    "mq",
    "ldap",
    "proxy",
    "auth",
    "login",
    "app",
    "api",
    "service",
    "account",
    "basic",
    "http",
    "ssh",
    "vpn",
    "wifi",
    "store",
    "keystore",
    "truststore",
    "cert",
    "master",
    "super",
    "sudo",
    "sa",
    "imap",
    "pop",
    "registry",
    "docker",
    "mongo",
    "es",
    "elastic",
];

/// Words in a name that say the value is not itself a credential.
const NOT_SECRET_WORDS: &[&str] = &[
    "public",
    "pub",
    "id",
    "name",
    "names",
    "type",
    "types",
    "url",
    "uri",
    "path",
    "file",
    "dir",
    "env",
    "var",
    "field",
    "label",
    "header",
    "prefix",
    "suffix",
    "length",
    "len",
    "size",
    "count",
    "max",
    "min",
    "timeout",
    "ttl",
    "expiry",
    "expires",
    "expiration",
    "policy",
    "regex",
    "pattern",
    "format",
    "hint",
    "placeholder",
    "message",
    "msg",
    "error",
    "description",
    "title",
    "enabled",
    "required",
    "strength",
    "hash",
    "hashed",
    "digest",
    "salt",
    "reset",
    "forgot",
    "mode",
    "kind",
    "version",
    "provider",
    "class",
    "method",
    "algorithm",
    "endpoint",
    "host",
    "port",
    "index",
    "cache",
    "location",
    "ref",
    "reference",
    "arn",
    "param",
    "parameter",
    "keyid",
    "fingerprint",
    "validator",
    "validation",
    "rule",
    "rules",
    "input",
    "output",
    "selector",
    "button",
    "text",
    "help",
    "lifetime",
    "duration",
    "storage",
    "store",
    "manager",
    "handler",
    "factory",
    "generator",
    "encoder",
    "decoder",
    "parser",
    "helper",
    "count",
    "limit",
    "flag",
    "option",
    "options",
    "config",
    "setting",
    "settings",
    "template",
    "test",
    "example",
    "sample",
    "dummy",
    "fake",
    "mock",
    "stub",
    "default",
    "check",
    "verify",
    "status",
    "state",
    "visible",
    "visibility",
    "show",
    "toggle",
    "icon",
    "ssm",
    "vault",
    "not",
    "first",
    "second",
    "last",
    "next",
    "csrf",
    "xsrf",
    "nonce",
    "cursor",
    "page",
    "pagination",
    "continuation",
    "progress",
    "asset",
];

/// Where a value is in the text and how it was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Assigned {
    /// The name the value is assigned to.
    pub(crate) name: (usize, usize),
    /// The value, without quotes.
    pub(crate) value: (usize, usize),
    pub(crate) quoted: bool,
}

fn is_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')
}

/// The extent of the name that contains the byte range `at`, such as `DB_PASSWORD` around
/// `PASSWORD`.
pub(crate) fn name_around(text: &[u8], start: usize, end: usize) -> (usize, usize) {
    let mut s = start;
    while s > 0 && is_name_byte(text[s - 1]) {
        s -= 1;
    }
    let mut e = end;
    while e < text.len() && is_name_byte(text[e]) {
        e += 1;
    }
    // A name does not end with the dot of `x.y` or the dash of a flag.
    while e > s && matches!(text[e - 1], b'.' | b'-') {
        e -= 1;
    }
    while s < e && matches!(text[s], b'.' | b'-') {
        s += 1;
    }
    (s, e)
}

/// The value assigned to the name around `start..end`, written as `name = "value"`,
/// `name: value`, `"name": "value"`, `name := 'value'`, `name => "value"`, `NAME=value` or
/// `<name>value</name>`. Unquoted values count only where `bare` allows them, in
/// configuration files, since in code they are expressions.
pub(crate) fn assigned(text: &[u8], start: usize, end: usize, bare: bool) -> Option<Assigned> {
    let (name_start, name_end) = name_around(text, start, end);
    let mut at = name_end;
    // The closing quote of a quoted name, as in JSON.
    let mut quoted_name = false;
    if let Some(&q @ (b'"' | b'\'')) = text.get(at)
        && name_start > 0
        && text[name_start - 1] == q
    {
        at += 1;
        quoted_name = true;
    }
    // XML element: <password>value</password>
    if !quoted_name && name_start > 0 && text[name_start - 1] == b'<' && text.get(at) == Some(&b'>') {
        let value_start = at + 1;
        let close = find(text, value_start, b"</")?;
        if close == value_start || close - value_start > 200 || text[value_start..close].contains(&b'\n') {
            return None;
        }
        return Some(Assigned { name: (name_start, name_end), value: (value_start, close), quoted: true });
    }
    at = skip_spaces(text, at);
    let op = &text[at..text.len().min(at + 3)];
    let op_len = if op.starts_with(b":=") || op.starts_with(b"=>") || op.starts_with(b"?=") {
        2
    } else if op.starts_with(b"==") || op.starts_with(b"=~") {
        return None;
    } else if op.starts_with(b"=") || op.starts_with(b":") {
        1
    } else {
        return None;
    };
    // `a:b` in code is a type annotation or a key without space; `name:value` without a
    // space is only an assignment in a quoted JSON key.
    if op.starts_with(b":") && op_len == 1 && !quoted_name && !matches!(text.get(at + 1), Some(b' ' | b'\t'))
    {
        return None;
    }
    at = skip_spaces(text, at + op_len);
    // Type annotations between the operator and the value are not handled; `!!str` tags
    // in YAML are skipped.
    if text[at..].starts_with(b"!!str ") {
        at = skip_spaces(text, at + 6);
    }
    match text.get(at)? {
        &q @ (b'"' | b'\'' | b'`') => {
            let value_start = at + 1;
            let mut i = value_start;
            while i < text.len() && text[i] != q && text[i] != b'\n' {
                if text[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            if text.get(i) != Some(&q) {
                return None;
            }
            // A string that goes on with `+`, `.` or `%` is built at run time.
            let after = skip_spaces(text, i + 1);
            if matches!(text.get(after), Some(b'+' | b'%' | b'.')) && text.get(after + 1) != Some(&b'\n') {
                return None;
            }
            Some(Assigned { name: (name_start, name_end), value: (value_start, i), quoted: true })
        }
        _ if bare => {
            let value_start = at;
            let mut i = at;
            while i < text.len() && !matches!(text[i], b' ' | b'\t' | b'\r' | b'\n' | b'#' | b';' | b',') {
                i += 1;
            }
            if i == value_start {
                return None;
            }
            Some(Assigned { name: (name_start, name_end), value: (value_start, i), quoted: false })
        }
        _ => None,
    }
}

fn skip_spaces(text: &[u8], mut at: usize) -> usize {
    while matches!(text.get(at), Some(b' ' | b'\t')) {
        at += 1;
    }
    at
}

pub(crate) fn find(text: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    text.get(from..)?.windows(needle.len()).position(|w| w == needle).map(|p| p + from)
}

/// Whether a value is written as a reference to something else rather than as the secret:
/// an environment variable, a lookup, a path, a URL without credentials, a call.
pub(crate) fn is_reference(value: &[u8]) -> bool {
    let starts = |p: &[u8]| value.starts_with(p);
    starts(b"$")
        || starts(b"%")
        || starts(b"@")
        || starts(b"/")
        || starts(b"./")
        || starts(b"~/")
        || starts(b"&")
        || starts(b"*")
        || starts(b"!")
        || starts(b"#{")
        || starts(b"env:")
        || starts(b"ENV[")
        || starts(b"vault:")
        || starts(b"secret:")
        || starts(b"ref+")
        || starts(b"arn:")
        || starts(b"projects/")
        || starts(b"file:")
        || starts(b"http://")
        || starts(b"https://")
        || starts(b"sha256:")
        || starts(b"sha512:")
        || starts(b"[")
        || contains(value, b"::")
        || contains(value, b"#{")
        || contains(value, b"{{")
        || contains(value, b"${")
        || is_email(value)
        || contains(value, b"(")
        || contains(value, b"\\")
        || contains(value, b" ")
        || contains(value, b"process.env")
        || contains(value, b"os.environ")
        || contains(value, b"getenv")
}

/// Whether a value is an email address, which names someone rather than authenticating.
fn is_email(value: &[u8]) -> bool {
    value.iter().position(|&b| b == b'@').is_some_and(|at| at > 0 && value[at + 1..].contains(&b'.'))
}

/// Passwords that are defaults of tools or of examples, not secrets anyone chose.
pub(crate) const DEFAULT_PASSWORDS: &[&[u8]] = &[
    b"postgres",
    b"mysql",
    b"root",
    b"admin",
    b"guest",
    b"user",
    b"demo",
    b"dev",
    b"local",
    b"pass",
    b"pwd",
    b"mongo",
    b"redis",
    b"rabbitmq",
    b"sa",
    b"oracle",
    b"default",
    b"letmein",
    b"master",
    b"admin123",
    b"root123",
    b"toor",
    b"foo",
    b"bar",
    b"baz",
    b"username",
    b"passw0rd",
    b"p4ssw0rd",
    b"pa55word",
    b"password1",
    b"password123",
    b"secret123",
    b"admin1234",
    b"12345678",
    b"123456789",
    b"1234567890",
];

/// Whether a value that is assigned to a secret-sounding name looks like a credential: long
/// enough for its kind, mixed, random, and no stand-in.
pub(crate) fn plausible_secret(value: &[u8], kind: NameKind) -> bool {
    let (min_len, min_entropy) = match kind {
        NameKind::Password => (8, 2.8),
        NameKind::Secret | NameKind::PrivateKey => (16, 3.2),
        NameKind::Token | NameKind::ApiKey => (20, 3.5),
    };
    if value.len() < min_len
        || value.len() > 400
        || is_reference(value)
        || is_stand_in(value)
        || encodes_text(value)
    {
        return false;
    }
    if !value.iter().all(u8::is_ascii_graphic) {
        return false;
    }
    // Words and identifiers are not secrets: `my_secret_value`, `SomeClassName`, a
    // version, a dotted name.
    let letters_only =
        value.iter().all(|b| b.is_ascii_alphabetic() || matches!(b, b'_' | b'-' | b'.' | b'/' | b':'));
    if letters_only || DEFAULT_PASSWORDS.contains(&value.to_ascii_lowercase().as_slice()) {
        return false;
    }
    // Settings strings such as `a=1;b=2`, and `=` inside base64, where it is only padding.
    let inner_equals =
        value.iter().rposition(|&b| b != b'=').is_some_and(|last| value[..last].contains(&b'='));
    if value.contains(&b';') || (kind != NameKind::Password && inner_equals) {
        return false;
    }
    // A number or a date.
    if value.iter().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b':' | b'/')) {
        return false;
    }
    classes(value) >= 2 && entropy(value) >= min_entropy
}

#[cfg(test)]
mod tests {
    use super::{NameKind, assigned, entropy, is_stand_in, name_kind, plausible_secret, words};

    #[test]
    fn entropy_tells_random_from_repeated() {
        assert!(entropy(b"aaaaaaaa") < 0.01);
        assert!(entropy(b"q8Zr2LmXv0TbN4wK7sJd1FhY") > 4.0);
    }

    #[test]
    fn names_split_into_words() {
        assert_eq!(words(b"dbPassword"), ["db", "password"]);
        assert_eq!(words(b"DB_PASSWORD"), ["db", "password"]);
        assert_eq!(words(b"api.key-2"), ["api", "key", "2"]);
    }

    #[test]
    fn names_say_what_they_hold() {
        assert_eq!(name_kind(b"db_password"), Some(NameKind::Password));
        assert_eq!(name_kind(b"GITHUB_TOKEN"), Some(NameKind::Token));
        assert_eq!(name_kind(b"clientSecret"), Some(NameKind::Secret));
        assert_eq!(name_kind(b"STRIPE_API_KEY"), Some(NameKind::ApiKey));
        assert_eq!(name_kind(b"password_field"), None);
        assert_eq!(name_kind(b"token_url"), None);
        assert_eq!(name_kind(b"public_key"), None);
        assert_eq!(name_kind(b"key"), None);
    }

    #[test]
    fn assignments_in_many_notations() {
        let get = |t: &str, bare| {
            let at = t.find("password").unwrap();
            assigned(t.as_bytes(), at, at + 8, bare).map(|a| t[a.value.0..a.value.1].to_owned())
        };
        assert_eq!(get("password = \"x1\"", false).as_deref(), Some("x1"));
        assert_eq!(get("\"password\": \"x1\",", false).as_deref(), Some("x1"));
        assert_eq!(get("password: x1 # note", true).as_deref(), Some("x1"));
        assert_eq!(get("password: x1", false), None);
        assert_eq!(get("DB_password=x1", true).as_deref(), Some("x1"));
        assert_eq!(get("<password>x1</password>", false).as_deref(), Some("x1"));
        assert_eq!(get("if password == \"x1\"", false), None);
        assert_eq!(get("password = \"a\" + b", false), None);
    }

    #[test]
    fn plausible_secrets() {
        assert!(plausible_secret(b"Tr0ub4dor&3x", NameKind::Password));
        assert!(!plausible_secret(b"changeme", NameKind::Password));
        assert!(!plausible_secret(b"${DB_PASSWORD}", NameKind::Password));
        assert!(!plausible_secret(b"some_value_here", NameKind::Secret));
        assert!(is_stand_in(b"xxxxxxxxxxxx"));
    }
}
