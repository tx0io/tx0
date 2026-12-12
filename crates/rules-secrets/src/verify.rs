//! Credentials found by code of their own: private keys, tokens in URLs, headers and the
//! files of tools, and values assigned to names that say they are secret.
//!
//! Each function gets the text and the place where its anchor was found, and returns the
//! extent of the secret, which is what a finding points at and what output masks.

use crate::value::{
    Assigned, DEFAULT_PASSWORDS, NameKind, assigned, classes, contains, entropy, find, is_reference,
    is_stand_in, name_around, name_kind, plausible_secret, words,
};

/// The extent of a secret in the text.
pub(crate) type Extent = (usize, usize);

/// The checksum at the end of GitHub tokens: the last six characters are the CRC-32 of the
/// thirty random characters before them, in base 62. A string of the right shape whose
/// checksum does not match is not a token GitHub issued.
pub(crate) fn github_checksum(token: &[u8]) -> bool {
    let Some(body) = token.get(4..) else { return false };
    if body.len() != 36 {
        return false;
    }
    let (random, check) = body.split_at(30);
    base62(crc32(random), 6).as_bytes() == check
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn base62(mut n: u32, width: usize) -> String {
    const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    while n > 0 {
        out.push(DIGITS[(n % 62) as usize]);
        n /= 62;
    }
    while out.len() < width {
        out.push(b'0');
    }
    out.reverse();
    String::from_utf8(out).expect("digits are ASCII")
}

/// Whether a token has both lowercase and uppercase letters, as random tokens of mixed
/// case do and identifiers in one case do not.
pub(crate) fn mixed_case(token: &[u8]) -> bool {
    token.iter().any(u8::is_ascii_lowercase)
        && token.iter().any(u8::is_ascii_uppercase)
        && classes(token) >= 2
}

/// Decodes base64 in the standard or the URL alphabet, with or without padding.
pub(crate) fn base64(text: &[u8]) -> Option<Vec<u8>> {
    let value = |b: u8| -> Option<u32> {
        Some(u32::from(match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        }))
    };
    let text = text.strip_suffix(b"==").or_else(|| text.strip_suffix(b"=")).unwrap_or(text);
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut buffer = 0u32;
    let mut bits = 0;
    for &b in text {
        buffer = (buffer << 6) | value(b)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((buffer >> bits) & 0xff).expect("masked to a byte"));
        }
    }
    Some(out)
}

fn run(text: &[u8], from: usize, max: usize, allowed: impl Fn(u8) -> bool) -> usize {
    text[from.min(text.len())..].iter().take(max).take_while(|&&b| allowed(b)).count()
}

fn is_base64(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=')
}

/// A PEM private key block with the label `label`, starting at the anchor `at` (the
/// `-----BEGIN ` of the header). The block must have a body of base64 long enough for a
/// key; documentation that shows only the header and an ellipsis is left alone. Bodies
/// inside string literals, with `\n` escapes and quotes between lines, count.
pub(crate) fn pem_key(text: &[u8], at: usize, label: &str) -> Option<Extent> {
    let header = format!("-----BEGIN {label}-----");
    if !text[at..].starts_with(header.as_bytes()) {
        return None;
    }
    let mut i = at + header.len();
    let mut body = 0usize;
    let mut sample = Vec::new();
    while i < text.len() {
        let b = text[i];
        if is_base64(b) {
            body += 1;
            if sample.len() < 256 {
                sample.push(b);
            }
            i += 1;
        } else if matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b',') {
            i += 1;
        } else if b == b'\\' && matches!(text.get(i + 1), Some(b'n' | b'r')) {
            i += 2;
        } else if b == b'-' && text[i..].starts_with(b"-----END") {
            let end = find(text, i + 8, b"-----").map_or(i, |e| e + 5);
            return (body >= 64 && !is_stand_in(&sample)).then_some((at, end));
        } else if text[i..].starts_with(b"Proc-Type:") || text[i..].starts_with(b"DEK-Info:") {
            // Headers of an encrypted legacy key.
            i += run(text, i, 200, |b| b != b'\n');
        } else if elided(&text[i..]) {
            // Documentation that shows a line or two of a key and elides the rest, as
            // `...`, `…` or `<redacted>`, holds no key.
            return None;
        } else {
            break;
        }
    }
    (body >= 64 && !is_stand_in(&sample)).then_some((at, i))
}

/// Whether text starts with a mark of elided content: `...`, `…`, or a placeholder in
/// angle or square brackets, but not the end tag of markup around a key.
fn elided(text: &[u8]) -> bool {
    text.starts_with(b"..")
        || text.starts_with("\u{2026}".as_bytes())
        || text.starts_with(b"<") && !text.starts_with(b"</")
        || text.starts_with(b"[")
}

/// A key file in `PuTTY`'s format: the header, then `Private-Lines:` and the key.
pub(crate) fn putty_key(text: &[u8], at: usize) -> Option<Extent> {
    let window = &text[at..text.len().min(at + 8000)];
    let lines_at = find(window, 0, b"Private-Lines:")?;
    let after = lines_at + b"Private-Lines:".len();
    let count: usize = std::str::from_utf8(&window[after..window.len().min(after + 8)])
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    let mut end = after + run(window, after, 100, |b| b != b'\n');
    let mut body = 0;
    for _ in 0..count.min(64) {
        if end >= window.len() {
            break;
        }
        end += 1;
        let len = run(window, end, 200, is_base64);
        body += len;
        end += len;
    }
    (body >= 32).then_some((at, at + end))
}

/// A private key in PEM form that was encoded in base64 again: `LS0tLS1CRUdJTi` is
/// `-----BEGIN` in base64.
pub(crate) fn base64_pem_key(text: &[u8], at: usize) -> Option<Extent> {
    if at > 0 && is_base64(text[at - 1]) {
        return None;
    }
    let len = run(text, at, 64 * 1024, is_base64);
    let decoded = base64(&text[at..at + len])?;
    let header = find(&decoded, 0, b"PRIVATE KEY-----")?;
    let body = decoded[header..].iter().filter(|&&b| is_base64(b)).count();
    (body >= 64 && !is_stand_in(&decoded[header..decoded.len().min(header + 200)])).then_some((at, at + len))
}

/// A JSON Web Token: three base64url parts, the first a JSON header with an algorithm, the
/// second a JSON object, the third a signature. Unsigned tokens and the sample token of
/// the specification's examples are left alone.
pub(crate) fn jwt(text: &[u8], at: usize) -> Option<Extent> {
    if at > 0 && (text[at - 1].is_ascii_alphanumeric() || matches!(text[at - 1], b'_' | b'-' | b'.')) {
        return None;
    }
    let b64u = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    let header_len = run(text, at, 2000, b64u);
    if text.get(at + header_len) != Some(&b'.') {
        return None;
    }
    let payload_at = at + header_len + 1;
    let payload_len = run(text, payload_at, 16 * 1024, b64u);
    if payload_len < 8 || text.get(payload_at + payload_len) != Some(&b'.') {
        return None;
    }
    let signature_at = payload_at + payload_len + 1;
    let signature_len = run(text, signature_at, 2000, b64u);
    if signature_len < 16 || text.get(signature_at + signature_len).is_some_and(|&b| b64u(b) || b == b'.') {
        return None;
    }
    let header = base64(&text[at..at + header_len])?;
    let payload = base64(&text[payload_at..payload_at + payload_len])?;
    if !header.starts_with(b"{") || !contains(&header, b"\"alg\"") || contains(&header, b"\"none\"") {
        return None;
    }
    if !payload.trim_ascii_start().starts_with(b"{") {
        return None;
    }
    if contains(&payload, b"John Doe") || contains(&payload, b"\"1234567890\"") || is_stand_in(&payload) {
        return None;
    }
    Some((at, signature_at + signature_len))
}

/// Hosts of examples and of the machine itself, where a password is for a test setup.
fn is_local_host(host: &[u8]) -> bool {
    let host = host.to_ascii_lowercase();
    let name = host.split(|&b| b == b':').next().unwrap_or(&host);
    matches!(
        name,
        b"localhost"
            | b"127.0.0.1"
            | b"0.0.0.0"
            | b"[::1]"
            | b"::1"
            | b"host"
            | b"hostname"
            | b"server"
            | b"db"
            | b"database"
            | b"postgres"
            | b"mysql"
            | b"redis"
            | b"mongo"
            | b"mongodb"
            | b"rabbitmq"
            | b"mariadb"
            | b"broker"
            | b"cache"
            | b"example"
            | b"domain"
            | b"myhost"
            | b"your-host"
            | b"server.com"
    ) || [
        &b"example."[..],
        b".example",
        b".local",
        b".test",
        b".localhost",
        b"localhost",
        b"$",
        b"{",
        b"<",
        b"%",
    ]
    .iter()
    .any(|w| contains(name, w))
}

/// Whether a password written into a URL or connection string was chosen by someone
/// rather than standing in for one or being a tool's default.
fn chosen_password(password: &[u8], user: &[u8]) -> bool {
    let decoded = percent_decoded(password);
    let password = decoded.as_slice();
    let lower = password.to_ascii_lowercase();
    // A constant's name in place of the password: `ACCESS_KEY`, `DB_PASSWORD`.
    let constant = password.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_');
    !constant
        && !password.iter().any(|b| matches!(b, b':' | b',' | b'@'))
        && password.len() >= 6
        && password != user
        && !is_reference(password)
        && !is_stand_in(password)
        && !DEFAULT_PASSWORDS.contains(&lower.as_slice())
        && (classes(password) >= 2 || password.len() >= 12)
        && entropy(password) >= 2.5
}

/// `%XX` escapes replaced by the bytes they stand for.
fn percent_decoded(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let hex = |b: u8| char::from(b).to_digit(16);
        if text[i] == b'%'
            && let (Some(h), Some(l)) =
                (text.get(i + 1).and_then(|&b| hex(b)), text.get(i + 2).and_then(|&b| hex(b)))
        {
            out.push(u8::try_from(h * 16 + l).expect("two hex digits make a byte"));
            i += 3;
            continue;
        }
        out.push(text[i]);
        i += 1;
    }
    out
}

/// Whether the line around `at` is a comment, by its first characters. Values in comments
/// are mostly examples in documentation.
pub(crate) fn in_comment_line(text: &[u8], at: usize) -> bool {
    let start = text[..at].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    let line = text[start..at].trim_ascii_start();
    [&b"#"[..], b"//", b"*", b"/*", b"--", b";", b"<!--", b"%", b"rem ", b"REM "]
        .iter()
        .any(|m| line.starts_with(m))
}

/// The password of a URL `scheme://user:password@host`, where the anchor `at` is the
/// start of `scheme://`. The scheme must be the whole word before `://`.
pub(crate) fn url_password(text: &[u8], at: usize, scheme_len: usize) -> Option<Extent> {
    if at > 0 && (text[at - 1].is_ascii_alphanumeric() || matches!(text[at - 1], b'+' | b'.' | b'-')) {
        return None;
    }
    let userinfo_at = at + scheme_len + 3;
    let stop = |b: u8| {
        matches!(
            b,
            b'/' | b'?' | b'#' | b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b'`' | b'<' | b'>' | b'@'
        )
    };
    let len = run(text, userinfo_at, 256, |b| !stop(b));
    let at_sign = userinfo_at + len;
    if text.get(at_sign) != Some(&b'@') {
        return None;
    }
    let userinfo = &text[userinfo_at..at_sign];
    let colon = userinfo.iter().position(|&b| b == b':')?;
    let (user, password) = (&userinfo[..colon], &userinfo[colon + 1..]);
    let host_len = run(text, at_sign + 1, 256, |b| !stop(b) && b != b',');
    let host = &text[at_sign + 1..at_sign + 1 + host_len];
    if host.is_empty() || is_local_host(host) || !chosen_password(password, user) {
        return None;
    }
    let start = userinfo_at + colon + 1;
    Some((start, at_sign))
}

/// The value of `password=` in a JDBC URL, whose anchor `at` is the start of `jdbc:`.
pub(crate) fn jdbc_password(text: &[u8], at: usize) -> Option<Extent> {
    let len =
        run(text, at, 1000, |b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b'`' | b'<'));
    let url = &text[at..at + len];
    let lower = url.to_ascii_lowercase();
    let key = find(&lower, 0, b"password=").map(|i| (i, 9))?;
    let value_at = key.0 + key.1;
    let value_len = run(url, value_at, 200, |b| !matches!(b, b'&' | b';' | b')'));
    let value = &url[value_at..value_at + value_len];
    let host_start = find(&lower, 0, b"://").map_or(0, |i| i + 3);
    let host_len = run(url, host_start, 200, |b| !matches!(b, b'/' | b';' | b'?'));
    if is_local_host(&url[host_start..host_start + host_len]) || !chosen_password(value, b"") {
        return None;
    }
    Some((at + value_at, at + value_at + value_len))
}

/// The password of an ADO.NET or ODBC style connection string, `Server=...;User
/// Id=...;Password=...`, whose anchor `at` is the start of `password=` or `pwd=`.
pub(crate) fn connection_string_password(text: &[u8], at: usize, key_len: usize) -> Option<Extent> {
    if at > 0 && (text[at - 1].is_ascii_alphanumeric() || text[at - 1] == b'_') {
        return None;
    }
    let line_start = text[..at].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    let before = text[line_start.max(at.saturating_sub(300))..at].to_ascii_lowercase();
    let marked =
        [&b"server="[..], b"data source=", b"host=", b"user id=", b"uid=", b"initial catalog=", b"address="]
            .iter()
            .any(|w| contains(&before, w));
    if !marked || !contains(&before, b";") {
        return None;
    }
    let value_at = at + key_len;
    if matches!(text.get(value_at), Some(b'"' | b'\'' | b'{')) {
        return None;
    }
    let len = run(text, value_at, 200, |b| !matches!(b, b';' | b'"' | b'\'' | b'\r' | b'\n' | b'`'));
    let value = &text[value_at..value_at + len];
    let host = before
        .split(|&b| b == b';')
        .find_map(|part| {
            let part = part.trim_ascii().trim_ascii_start();
            let part = part.strip_prefix(b"\"").or_else(|| part.strip_prefix(b"'")).unwrap_or(part);
            [&b"server="[..], b"data source=", b"host=", b"address="]
                .iter()
                .find_map(|k| part.strip_prefix(*k))
        })
        .unwrap_or(b"");
    if is_local_host(host)
        || host.starts_with(b".")
        || host.starts_with(b"(local")
        || !chosen_password(value, b"")
    {
        return None;
    }
    Some((value_at, value_at + len))
}

/// `Authorization: Basic <base64 of user:password>`, whose anchor `at` is the start of
/// `basic `.
pub(crate) fn basic_auth(text: &[u8], at: usize) -> Option<Extent> {
    let before = text[at.saturating_sub(40)..at].to_ascii_lowercase();
    if !contains(&before, b"authorization") {
        return None;
    }
    let value_at = at + 6;
    let len = run(text, value_at, 400, is_base64);
    if len < 8 || text.get(value_at + len).is_some_and(|&b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let decoded = base64(&text[value_at..value_at + len])?;
    if !decoded.iter().all(|b| b.is_ascii_graphic() || *b == b' ') {
        return None;
    }
    let colon = decoded.iter().position(|&b| b == b':')?;
    let (user, password) = (&decoded[..colon], &decoded[colon + 1..]);
    (!user.is_empty() && chosen_password(password, user)).then_some((value_at, value_at + len))
}

/// `Authorization: Bearer <token>` with a literal token, whose anchor `at` is the start of
/// `bearer `.
pub(crate) fn bearer(text: &[u8], at: usize) -> Option<Extent> {
    if at > 0 && text[at - 1].is_ascii_alphanumeric() {
        return None;
    }
    let value_at = at + 7;
    let token =
        |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b'+' | b'/' | b'-' | b'=');
    let len = run(text, value_at, 2000, token);
    let value = &text[value_at..value_at + len];
    let usable = len >= 24
        && !value.starts_with(b"eyJ")
        && classes(value) >= 2
        && entropy(value) >= 3.8
        && !is_stand_in(value)
        && !text.get(value_at + len).is_some_and(|&b| matches!(b, b'$' | b'{' | b'(' | b'<'));
    usable.then_some((value_at, value_at + len))
}

/// A value assigned to a name that says it is a credential. Gives the kind the name says
/// and the extent of the value.
pub(crate) fn generic(text: &[u8], start: usize, end: usize, bare: bool) -> Option<(NameKind, Extent)> {
    let (name_start, name_end) = name_around(text, start, end);
    let name = &text[name_start..name_end];
    let kind = name_kind(name)?;
    if in_comment_line(text, name_start) {
        return None;
    }
    let Assigned { value, .. } = assigned(text, start, end, bare)?;
    let literal = &text[value.0..value.1];
    // A value that repeats a word of its name describes the setting: `'pwd#module-pwd'`.
    let lower = literal.to_ascii_lowercase();
    if words(name).iter().any(|w| w.len() >= 3 && contains(&lower, w.as_bytes())) {
        return None;
    }
    if literal.starts_with(b"AIza") && firebase_web_config(text, value.0, value.1) {
        return None;
    }
    plausible_secret(literal, kind).then_some((kind, value))
}

/// Whether the text around `start..end` is the configuration of a Firebase web app, whose
/// Google API key is public by design: it ships in every page of the app.
pub(crate) fn firebase_web_config(text: &[u8], start: usize, end: usize) -> bool {
    let around = &text[start.saturating_sub(600)..text.len().min(end + 600)];
    [&b"firebaseapp.com"[..], b"authDomain", b"messagingSenderId"].iter().any(|w| contains(around, w))
}

/// The private key of a Google Cloud service account key file: a JSON object of type
/// `service_account` with a `private_key`. The anchor `at` is the start of
/// `"service_account"`.
pub(crate) fn gcp_service_account(text: &[u8], at: usize) -> Option<Extent> {
    let window_end = text.len().min(at + 6000);
    let start = text[..at].iter().rposition(|&b| b == b'{').unwrap_or(0);
    let key = find(&text[..window_end], start, b"\"private_key\"")?;
    let begin = find(&text[..window_end], key, b"-----BEGIN PRIVATE KEY-----")?;
    if begin - key > 20 {
        return None;
    }
    pem_key(text, begin, "PRIVATE KEY")
}

/// The signature of an Azure shared access signature, `sig=...`, in a query that also has
/// the version and expiry or permissions a signature comes with.
pub(crate) fn azure_sas(text: &[u8], at: usize) -> Option<Extent> {
    if at > 0 && text[at - 1].is_ascii_alphanumeric() {
        return None;
    }
    let line_start = text[..at].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    let before = &text[line_start.max(at.saturating_sub(500))..at];
    if !contains(before, b"sv=20") || !(contains(before, b"se=") || contains(before, b"sp=")) {
        return None;
    }
    let value_at = at + 4;
    let len =
        run(text, value_at, 200, |b| b.is_ascii_alphanumeric() || matches!(b, b'%' | b'+' | b'/' | b'='));
    let value = &text[value_at..value_at + len];
    (len >= 30 && entropy(value) >= 4.0 && !is_stand_in(value)).then_some((value_at, value_at + len))
}

/// The password of a `.netrc` entry, `machine host login user password secret`, whose
/// anchor `at` is the start of `machine `.
pub(crate) fn netrc(text: &[u8], at: usize) -> Option<Extent> {
    if at > 0 && !matches!(text[at - 1], b'\n' | b' ' | b'\t') {
        return None;
    }
    let window = &text[at..text.len().min(at + 400)];
    // The entry ends at the next `machine`.
    let window = &window[..find(window, 8, b"machine ").unwrap_or(window.len())];
    let login = find(window, 0, b"login ")?;
    let password = find(window, login, b"password ")?;
    let value_at = password + 9;
    let skip = run(window, value_at, 20, |b| b == b' ' || b == b'\t');
    let value_at = value_at + skip;
    let len = run(window, value_at, 200, |b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'));
    let value = &window[value_at..value_at + len];
    let user_at = login + 6;
    let user = &window[user_at..user_at + run(window, user_at, 200, |b| !b.is_ascii_whitespace())];
    let host_at = 8;
    let host = &window[host_at..host_at + run(window, host_at, 200, |b| !b.is_ascii_whitespace())];
    if is_local_host(host) || !chosen_password(value, user) {
        return None;
    }
    Some((at + value_at, at + value_at + len))
}

/// The `auth` of a registry in a Docker client configuration, base64 of `user:password`,
/// whose anchor `at` is the start of `"auth"`.
pub(crate) fn docker_auth(text: &[u8], at: usize) -> Option<Extent> {
    if !contains(&text[at.saturating_sub(3000)..at], b"\"auths\"") {
        return None;
    }
    let mut i = at + 6;
    i += run(text, i, 10, |b| b == b' ' || b == b'\t');
    if text.get(i) != Some(&b':') {
        return None;
    }
    i += 1;
    i += run(text, i, 10, |b| b == b' ' || b == b'\t');
    if text.get(i) != Some(&b'"') {
        return None;
    }
    let value_at = i + 1;
    let len = run(text, value_at, 2000, is_base64);
    if text.get(value_at + len) != Some(&b'"') {
        return None;
    }
    let decoded = base64(&text[value_at..value_at + len])?;
    let colon = decoded.iter().position(|&b| b == b':')?;
    let (user, password) = (&decoded[..colon], &decoded[colon + 1..]);
    (!user.is_empty() && chosen_password(password, user)).then_some((value_at, value_at + len))
}

/// A credential in an `.npmrc`: `_authToken=`, `_auth=` (base64 of `user:password`) or
/// `_password=` (base64 of the password). The anchor `at` is the start of the key.
pub(crate) fn npm_auth(text: &[u8], at: usize, key: &[u8]) -> Option<Extent> {
    let value_at = at + key.len();
    let len = run(text, value_at, 2000, |b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\''));
    let value = &text[value_at..value_at + len];
    if value.is_empty() || is_reference(value) || is_stand_in(value) {
        return None;
    }
    let plausible = match key {
        b"_authToken=" => value.len() >= 16 && entropy(value) >= 3.5,
        b"_auth=" => base64(value).is_some_and(|d| {
            let colon = d.iter().position(|&b| b == b':');
            colon.is_some_and(|c| c > 0 && chosen_password(&d[c + 1..], &d[..c]))
        }),
        _ => base64(value).is_some_and(|d| chosen_password(&d, b"")),
    };
    plausible.then_some((value_at, value_at + len))
}

#[cfg(test)]
pub(crate) mod tests_support {
    /// The checksum GitHub appends to the random part of a token.
    pub(crate) fn checksum(random: &[u8]) -> String {
        super::base62(super::crc32(random), 6)
    }

    fn encode_with(bytes: &[u8], alphabet: &[u8], pad: bool) -> String {
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | (u32::from(b) << (16 - 8 * i)));
            for i in 0..=chunk.len() {
                out.push(char::from(alphabet[((n >> (18 - 6 * i)) & 63) as usize]));
            }
            if pad {
                out.push_str(&"=".repeat(3 - chunk.len()));
            }
        }
        out
    }

    pub(crate) fn encode(bytes: &[u8]) -> String {
        encode_with(bytes, b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/", true)
    }

    pub(crate) fn encode_url(bytes: &[u8]) -> String {
        encode_with(bytes, b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_", false)
    }
}

#[cfg(test)]
mod tests {
    use super::{base62, base64, crc32, github_checksum};

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(base62(61, 2), "0z");
    }

    #[test]
    fn github_checksums_are_checked() {
        let random = "a".repeat(10) + &"Bc9".repeat(6) + "0123456789AB";
        assert_eq!(random.len(), 40);
        let random = &random[..30];
        let token = format!("{}{random}{}", concat!("gh", "p_"), base62(crc32(random.as_bytes()), 6));
        assert!(github_checksum(token.as_bytes()));
        let mut wrong = token.into_bytes();
        wrong[10] = b'z';
        assert!(!github_checksum(&wrong));
    }

    #[test]
    fn base64_in_both_alphabets() {
        assert_eq!(base64(b"aGk6dGhlcmU=").unwrap(), b"hi:there");
        assert_eq!(base64(b"-_8").unwrap(), [0xfb, 0xff]);
        assert!(base64(b"a b").is_none());
    }
}
