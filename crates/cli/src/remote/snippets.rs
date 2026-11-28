//! Which source excerpts a report carries.
//!
//! None, unless both sides allow them: the server's policy (the lower of the organization's
//! and the project's) and `snippets` in `[server]` of `tx0.toml`, which defaults to none.
//! Excerpts of security findings need a second switch on both sides. Secret values in what
//! is sent are blanked: private key blocks, tokens of well-known services and the values of
//! string literals assigned to names such as `password` or `api_key`.

use tx0_config::SnippetLevel;

use crate::last::Entry;

/// The snippet policy in force for a push.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Policy {
    pub(crate) level: SnippetLevel,
    pub(crate) context_lines: u32,
    pub(crate) security_snippets: bool,
    /// Which setting limited the level: `org`, `project` or `client`.
    pub(crate) source: String,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            level: SnippetLevel::None,
            context_lines: 3,
            security_snippets: false,
            source: "client".into(),
        }
    }
}

/// The lower of the server's policy and the local settings.
pub(crate) fn effective(server: &Policy, local: SnippetLevel, local_security: bool) -> Policy {
    let (level, source) = if local < server.level {
        (local, "client".to_owned())
    } else {
        (server.level, server.source.clone())
    };
    Policy {
        level,
        context_lines: server.context_lines.min(20),
        security_snippets: server.security_snippets && local_security,
        source,
    }
}

/// Whether excerpts of a rule's findings count as security excerpts: the rule is tagged for
/// security, a CWE or OWASP, or its name speaks of secrets.
pub(crate) fn sensitive(rule: &str, tags: &[String]) -> bool {
    let tagged = tags.iter().any(|t| {
        matches!(t.as_str(), "security" | "secret" | "credential")
            || t.starts_with("cwe-")
            || t.starts_with("owasp")
    });
    let name = rule.rsplit(':').next().unwrap_or(rule);
    tagged
        || ["secret", "password", "credential", "token", "private-key", "crypto", "key"]
            .iter()
            .any(|word| name.contains(word))
}

/// A source excerpt in a report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Snippet {
    pub(crate) identity: String,
    pub(crate) path: String,
    pub(crate) kind: &'static str,
    pub(crate) start_line: u32,
    pub(crate) text: String,
    pub(crate) redacted: bool,
}

/// The excerpts of `findings` that `policy` allows. `tags` gives the tags of a rule and
/// `read` the text of a file as it was checked.
pub(crate) fn excerpts(
    policy: &Policy,
    findings: &[&Entry],
    tags: &dyn Fn(&str) -> Vec<String>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<Snippet> {
    if policy.level == SnippetLevel::None {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut texts: Vec<(String, Option<String>)> = Vec::new();
    for entry in findings {
        if !policy.security_snippets && sensitive(&entry.gone.rule, &tags(&entry.gone.rule)) {
            continue;
        }
        let path = &entry.gone.path;
        if texts.last().is_none_or(|(p, _)| p != path) {
            texts.push((path.clone(), read(path)));
        }
        let Some(text) = texts.last().and_then(|(_, t)| t.as_deref()) else { continue };
        let (kind, start, piece) = if policy.level == SnippetLevel::FullFile {
            ("full_file", 1, text.to_owned())
        } else {
            let end_line = tx0_json::parse(&entry.json)
                .ok()
                .and_then(|v| v.get("range")?.get("end_line")?.as_u64())
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(entry.gone.line)
                .max(entry.gone.line);
            let first = entry.gone.line.saturating_sub(policy.context_lines).max(1);
            let last = end_line.saturating_add(policy.context_lines);
            let piece: Vec<&str> = text
                .split_inclusive('\n')
                .skip(first as usize - 1)
                .take((last - first + 1) as usize)
                .collect();
            ("context", first, piece.concat())
        };
        let (text, redacted) = redact(&piece);
        out.push(Snippet {
            identity: entry.identity.clone(),
            path: path.clone(),
            kind,
            start_line: start,
            text,
            redacted,
        });
    }
    out
}

/// `text` with secret values blanked by asterisks of the same length, so lines keep their
/// shape, and whether anything was blanked.
pub(crate) fn redact(text: &str) -> (String, bool) {
    let mut bytes = text.as_bytes().to_vec();
    let mut changed = false;
    let mut blank = |bytes: &mut Vec<u8>, from: usize, to: usize| {
        for b in &mut bytes[from..to] {
            if *b != b'\n' && *b != b'\r' {
                *b = b'*';
                changed = true;
            }
        }
    };
    // Private key blocks, between their markers.
    let mut at = 0;
    while let Some(begin) = text[at..].find("-----BEGIN ").map(|i| i + at) {
        let Some(header_end) = text[begin + 11..].find("-----").map(|i| i + begin + 11) else { break };
        let body_start = header_end + 5;
        if !text[begin..header_end].ends_with("PRIVATE KEY") {
            at = body_start;
            continue;
        }
        let end = text[body_start..].find("-----END ").map_or(text.len(), |i| i + body_start);
        blank(&mut bytes, body_start, end);
        at = end.max(body_start);
    }
    // Tokens of well-known services.
    for (prefix, min, allowed) in TOKENS {
        let mut from = 0;
        while let Some(found) = text[from..].find(prefix).map(|i| i + from) {
            let start = found + prefix.len();
            let len = text.as_bytes()[start..].iter().take_while(|b| allowed(**b)).count();
            let before = found == 0 || !text.as_bytes()[found - 1].is_ascii_alphanumeric();
            if before && len >= *min {
                blank(&mut bytes, start, start + len);
            }
            from = start;
        }
    }
    // Passwords in URLs: scheme://user:password@host.
    let mut from = 0;
    while let Some(found) = text[from..].find("://").map(|i| i + from) {
        let rest = &text[found + 3..];
        let end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '/' | '"' | '\'' | '`'))
            .unwrap_or(rest.len());
        if let Some(at_sign) = rest[..end].rfind('@')
            && let Some(colon) = rest[..at_sign].find(':')
        {
            blank(&mut bytes, found + 3 + colon + 1, found + 3 + at_sign);
        }
        from = found + 3;
    }
    // String literals assigned to names that hold secrets.
    for (start, end) in assigned_secrets(text) {
        blank(&mut bytes, start, end);
    }
    (String::from_utf8(bytes).unwrap_or_else(|_| text.to_owned()), changed)
}

fn token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn upper_or_digit(b: u8) -> bool {
    b.is_ascii_uppercase() || b.is_ascii_digit()
}

/// The prefix of a token, the fewest characters after it, and which characters belong.
type TokenShape = (&'static str, usize, fn(u8) -> bool);

const TOKENS: &[TokenShape] = &[
    ("AKIA", 16, upper_or_digit),
    ("ASIA", 16, upper_or_digit),
    ("ghp_", 30, token_char),
    ("gho_", 30, token_char),
    ("ghu_", 30, token_char),
    ("ghs_", 30, token_char),
    ("ghr_", 30, token_char),
    ("github_pat_", 22, token_char),
    ("glpat-", 20, token_char),
    ("xoxb-", 10, token_char),
    ("xoxp-", 10, token_char),
    ("xoxa-", 10, token_char),
    ("xoxr-", 10, token_char),
    ("AIza", 30, token_char),
    ("sk_live_", 16, token_char),
    ("rk_live_", 16, token_char),
    ("tx0_user_", 16, token_char),
    ("tx0_ci_", 16, token_char),
    ("Bearer ", 16, |b| token_char(b) || b == b'.' || b == b'/' || b == b'+' || b == b'='),
];

const SECRET_NAMES: [&str; 10] = [
    "password",
    "passwd",
    "pwd",
    "secret",
    "token",
    "apikey",
    "api_key",
    "access_key",
    "private_key",
    "credential",
];

/// The byte ranges of the contents of string literals that follow `name =`, `name:` or
/// `name =>` where the name speaks of a secret, line by line.
fn assigned_secrets(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut line_start = 0;
    for line in text.split_inclusive('\n') {
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let quote = bytes[i];
            if !matches!(quote, b'"' | b'\'' | b'`') {
                i += 1;
                continue;
            }
            let Some(close) = bytes[i + 1..].iter().position(|b| *b == quote).map(|p| p + i + 1) else {
                break;
            };
            let prefix = line[..i].trim_end();
            let assigned = prefix.ends_with(['=', ':', '>']);
            let before =
                prefix.trim_end_matches(['=', ':', '>']).trim_end().trim_end_matches(['"', '\'', ']']);
            let start = before
                .char_indices()
                .rev()
                .take_while(|(_, c)| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
                .last()
                .map_or(before.len(), |(at, _)| at);
            let name = before[start..].to_lowercase().replace('-', "_");
            if assigned && close > i + 1 && SECRET_NAMES.iter().any(|s| name.contains(s)) {
                out.push((line_start + i + 1, line_start + close));
            }
            i = close + 1;
        }
        line_start += line.len();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tx0_diagnostics::{Gone, Severity};

    #[test]
    fn the_lower_policy_wins() {
        let server = Policy {
            level: SnippetLevel::Context,
            context_lines: 5,
            security_snippets: true,
            source: "project".into(),
        };
        let none = effective(&server, SnippetLevel::None, true);
        assert_eq!((none.level, none.source.as_str()), (SnippetLevel::None, "client"));
        let full = effective(&server, SnippetLevel::FullFile, false);
        assert_eq!(
            (full.level, full.source.as_str(), full.security_snippets),
            (SnippetLevel::Context, "project", false)
        );
        assert!(effective(&server, SnippetLevel::Context, true).security_snippets);
    }

    #[test]
    fn security_rules_are_sensitive() {
        assert!(sensitive("tx0/go:x", &["security".into()]));
        assert!(sensitive("tx0/go:x", &["cwe-798".into()]));
        assert!(sensitive("tx0/python:hardcoded-credential", &[]));
        assert!(!sensitive("tx0/go:self-assignment", &["bug".into()]));
    }

    #[test]
    fn blanks_secrets() {
        let text = "key = \"AKIAABCDEFGHIJKLMNOP\"\npassword: 'hunter2'\nurl = \"postgres://app:s3cret@db/x\"\nname = \"visible\"\n-----BEGIN RSA PRIVATE KEY-----\nMIIBOgIBAAJB\n-----END RSA PRIVATE KEY-----\nAuthorization: Bearer abcdefghijklmnopqrstuvwxyz\n";
        let (out, changed) = redact(text);
        assert!(changed);
        assert!(!out.contains("ABCDEFGHIJKLMNOP"), "{out}");
        assert!(!out.contains("hunter2"), "{out}");
        assert!(!out.contains("s3cret"), "{out}");
        assert!(!out.contains("MIIBOgIBAAJB"), "{out}");
        assert!(!out.contains("abcdefghijklmnop"), "{out}");
        assert!(out.contains("\"visible\""), "{out}");
        assert!(out.contains("postgres://app:"), "{out}");
        assert_eq!(out.len(), text.len());
        assert_eq!(out.lines().count(), text.lines().count());
        let (plain, changed) = redact("let total = count + 1;\n");
        assert!(!changed);
        assert_eq!(plain, "let total = count + 1;\n");
        let (json, _) = redact("{\"api_key\": \"abc123\", \"user\": \"bob\"}");
        assert!(!json.contains("abc123") && json.contains("bob"), "{json}");
    }

    fn entry(rule: &str, path: &str, line: u32, end_line: u32) -> Entry {
        let identity = "a".repeat(64);
        Entry {
            identity: identity.clone(),
            severity: Severity::Warning,
            gone: Gone {
                id: "X".into(),
                rule: rule.into(),
                path: path.into(),
                line,
                column: 1,
                message: "m".into(),
            },
            json: format!(
                r#"{{"identity":"{identity}","range":{{"start_line":{line},"end_line":{end_line}}}}}"#
            ),
        }
    }

    #[test]
    fn excerpts_follow_the_policy() {
        let text = "1\n2\n3 secret = \"x1\"\n4\n5\n6\n7\n";
        let read = |_: &str| Some(text.to_owned());
        let tags = |rule: &str| if rule.ends_with("sql") { vec!["security".to_owned()] } else { Vec::new() };
        let plain = entry("tx0/go:self-assignment", "a.go", 4, 4);
        let security = entry("tx0/go:sql", "a.go", 4, 4);
        let none = Policy::default();
        assert!(excerpts(&none, &[&plain], &tags, &read).is_empty());
        let context = Policy { level: SnippetLevel::Context, context_lines: 1, ..Policy::default() };
        let got = excerpts(&context, &[&plain, &security], &tags, &read);
        assert_eq!(got.len(), 1, "the security finding is left out");
        assert_eq!(
            (got[0].start_line, got[0].text.as_str(), got[0].redacted),
            (3, "3 secret = \"**\"\n4\n5\n", true)
        );
        let with_security = Policy { security_snippets: true, ..context.clone() };
        assert_eq!(excerpts(&with_security, &[&plain, &security], &tags, &read).len(), 2);
        let full = Policy { level: SnippetLevel::FullFile, ..Policy::default() };
        let got = excerpts(&full, &[&entry("r", "a.go", 1, 1)], &tags, &read);
        assert_eq!((got[0].kind, got[0].start_line, got[0].text.lines().count()), ("full_file", 1, 7));
        let first = excerpts(&context, &[&entry("r", "a.go", 1, 2)], &tags, &read);
        assert_eq!((first[0].start_line, first[0].text.as_str()), (1, "1\n2\n3 secret = \"**\"\n"));
        let gone = excerpts(&context, &[&plain], &tags, &|_| None);
        assert!(gone.is_empty());
    }
}
