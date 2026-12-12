use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FIELD_DECL, IDENT, STRING, STRUCT_TYPE};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::string_value;

/// Struct tags that `reflect.StructTag.Get` cannot read, keys that appear twice, `json`
/// and `xml` options that do not exist or contain a space, and fields of one struct that
/// claim the same `json` name, which makes `encoding/json` ignore all of them.
///
/// A tag is read the way `reflect` reads it: `key:"value"` pairs separated by spaces, a key
/// being a run of characters other than spaces, quotes, colons and control characters,
/// and a value a quoted Go string. `reflect` gives up silently at the first pair it cannot
/// read, so every key from there on is lost. An unknown `json` option is reported only
/// when it is close to a known one, such as `omitempy`, since other packages add options
/// of their own to `json` tags; `xml` tags are read by `encoding/xml` alone. Fields
/// without a tag, unexported fields and the name `-` take part in no comparison of names.
/// A key that appears twice is reported only for the keys of encoders and validators that
/// read one value through `reflect`; some packages parse tags themselves and read a key
/// once per value, such as `choice:"a" choice:"b"` in go-flags.
pub(crate) struct StructTag(RuleInfo);

impl StructTag {
    pub(crate) fn new() -> Self {
        Self(info(
            "struct-tag",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a struct tag is malformed or its fields' names conflict",
        ))
    }
}

impl Default for StructTag {
    fn default() -> Self {
        Self::new()
    }
}

/// The options of `encoding/json`, of version 1 and 2, and the option `inline`, which
/// several other encoders read from `json` tags too.
const JSON_OPTIONS: [&str; 7] =
    ["omitempty", "omitzero", "string", "inline", "unknown", "nocase", "strictcase"];

/// The options of `encoding/xml`.
const XML_OPTIONS: [&str; 7] = ["attr", "chardata", "cdata", "innerxml", "comment", "any", "omitempty"];

impl Rule for StructTag {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[STRUCT_TYPE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for structure in cx.nodes_of(STRUCT_TYPE) {
            // The `json` names of the struct's exported fields so far, with their field.
            let mut names: Vec<(Vec<u8>, SyntaxNode<'_>)> = Vec::new();
            for field in structure.children().filter(|n| n.kind() == FIELD_DECL) {
                let Some(tag) = field.child_token(STRING).and_then(|t| string_value(t.text())) else {
                    continue;
                };
                let pairs = match pairs(&tag) {
                    Ok(pairs) => pairs,
                    Err(problem) => {
                        cx.report(field, format!("this struct tag cannot be read: {problem}")).emit();
                        continue;
                    }
                };
                if let Some(problem) =
                    pairs.iter().enumerate().find_map(|(i, pair)| problem(&pairs[..i], pair))
                {
                    cx.report(field, problem).emit();
                    continue;
                }
                let Some((_, json)) = pairs.iter().find(|(key, _)| *key == b"json") else { continue };
                let name = json.split(|&b| b == b',').next().unwrap_or_default();
                if name.is_empty() || (name == b"-" && !json.contains(&b',')) {
                    continue;
                }
                let exported = field
                    .child_tokens()
                    .filter(|t| t.kind() == IDENT)
                    .all(|t| t.text().first().is_some_and(u8::is_ascii_uppercase));
                if !exported || field.child_token(IDENT).is_none() {
                    continue;
                }
                let fields = field.child_tokens().filter(|t| t.kind() == IDENT).count();
                if let Some((_, other)) = names.iter().find(|(n, _)| n == name) {
                    report_conflict(cx, field, *other, name);
                } else if fields > 1 {
                    report_conflict(cx, field, field, name);
                }
                names.push((name.to_vec(), field));
            }
        }
    }
}

fn report_conflict(cx: &mut Context<'_>, field: SyntaxNode<'_>, other: SyntaxNode<'_>, name: &[u8]) {
    let name = String::from_utf8_lossy(name);
    let mut report = cx.report(field, format!("the `json` name `{name}` is used by more than one field"));
    if other != field {
        report = report.label(other, "also used here");
    }
    report.note("`encoding/json` ignores every field of a struct whose name is claimed twice").emit();
}

/// A key of a tag and its value.
type Pair<'a> = (&'a [u8], Vec<u8>);

/// The key and value pairs of a tag, read as `reflect.StructTag.Lookup` reads them, or
/// what keeps them from being read.
fn pairs(mut tag: &[u8]) -> Result<Vec<Pair<'_>>, String> {
    let mut pairs = Vec::new();
    loop {
        tag = &tag[tag.iter().take_while(|&&b| b == b' ').count()..];
        if tag.is_empty() {
            return Ok(pairs);
        }
        let end =
            tag.iter().position(|&b| b <= b' ' || b == b':' || b == b'"' || b == 0x7f).unwrap_or(tag.len());
        let (key, rest) = tag.split_at(end);
        let shown = String::from_utf8_lossy(key);
        if key.is_empty() {
            return Err(format!("`{}` is not a key", String::from_utf8_lossy(&rest[..1])));
        }
        let Some(rest) = rest.strip_prefix(b":") else {
            return Err(format!("the key `{shown}` is not followed by `:`"));
        };
        if !rest.starts_with(b"\"") {
            return Err(format!("the value of `{shown}` is not quoted"));
        }
        let mut close = 1;
        while close < rest.len() && rest[close] != b'"' {
            close += if rest[close] == b'\\' { 2 } else { 1 };
        }
        let Some(value) = rest.get(..=close).and_then(string_value) else {
            return Err(format!("the value of `{shown}` is not a valid string"));
        };
        pairs.push((key, value));
        tag = &rest[close + 1..];
    }
}

/// Keys that their packages read with `reflect.StructTag.Get` or `Lookup`, so that only the
/// first of two is seen.
const SINGLE_KEYS: [&[u8]; 22] = [
    b"json",
    b"xml",
    b"yaml",
    b"toml",
    b"bson",
    b"db",
    b"mapstructure",
    b"msgpack",
    b"form",
    b"query",
    b"header",
    b"uri",
    b"param",
    b"validate",
    b"binding",
    b"gorm",
    b"env",
    b"envconfig",
    b"protobuf",
    b"hcl",
    b"csv",
    b"schema",
];

/// What is wrong with one pair of a tag that can be read: a key that an earlier pair
/// already has, or an option of `json` or `xml` with a space or a likely typo.
fn problem(earlier: &[Pair<'_>], (key, value): &Pair<'_>) -> Option<String> {
    let shown = String::from_utf8_lossy(key);
    if SINGLE_KEYS.contains(key) && earlier.iter().any(|(k, _)| k == key) {
        return Some(format!("this struct tag has the key `{shown}` twice; only the first is read"));
    }
    let known: &[&str] = match *key {
        b"json" => &JSON_OPTIONS,
        b"xml" => &XML_OPTIONS,
        _ => return None,
    };
    let mut parts = value.split(|&b| b == b',');
    let name = parts.next().unwrap_or_default();
    if *key == b"xml" && (name.starts_with(b" ") || name.ends_with(b" ")) {
        return Some(format!(
            "the `{shown}` name `{}` starts or ends with a space",
            String::from_utf8_lossy(name)
        ));
    }
    for option in parts {
        let option_text = String::from_utf8_lossy(option);
        if option.contains(&b' ') {
            return Some(format!("the `{shown}` option `{option_text}` contains a space"));
        }
        if known.iter().any(|k| k.as_bytes() == option) || (*key == b"json" && option.contains(&b':')) {
            continue;
        }
        if let Some(meant) = known.iter().find(|k| k.len() >= 6 && close_to(option, k.as_bytes())) {
            return Some(format!("`{option_text}` is not a `{shown}` option; did you mean `{meant}`?"));
        }
        if *key == b"xml" && !option.is_empty() {
            return Some(format!("`{option_text}` is not an `xml` option"));
        }
    }
    None
}

/// Whether two words differ by at most two insertions, deletions, substitutions or
/// swaps of adjacent letters, ignoring case and underscores.
fn close_to(word: &[u8], known: &[u8]) -> bool {
    let word: Vec<u8> = word.iter().filter(|&&b| b != b'_').map(u8::to_ascii_lowercase).collect();
    let (n, m) = (word.len(), known.len());
    if n.abs_diff(m) > 2 {
        return false;
    }
    // The optimal string alignment distance, row by row.
    let mut rows = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in rows[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(word[i - 1] != known[j - 1]);
            let mut best = (rows[i - 1][j] + 1).min(rows[i][j - 1] + 1).min(rows[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && word[i - 1] == known[j - 2] && word[i - 2] == known[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = best;
        }
    }
    rows[n][m] <= 2
}

#[cfg(test)]
mod tests {
    use super::{close_to, pairs};

    #[test]
    fn tags_are_read_as_reflect_reads_them() {
        let read = |tag: &str| {
            pairs(tag.as_bytes()).map(|p| {
                p.iter()
                    .map(|(k, v)| format!("{}={}", String::from_utf8_lossy(k), String::from_utf8_lossy(v)))
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(
            read(r#"json:"a,omitempty"  xml:"b""#),
            Ok(vec!["json=a,omitempty".into(), "xml=b".into()])
        );
        assert_eq!(read(r#"a:"\"q\"""#), Ok(vec![r#"a="q""#.into()]));
        assert_eq!(read(""), Ok(vec![]));
        assert_eq!(read(r#"json:"a"xml:"b""#), Ok(vec!["json=a".into(), "xml=b".into()]));
        assert_eq!(read("json:a"), Err("the value of `json` is not quoted".into()));
        assert_eq!(read(r#"json: "a""#), Err("the value of `json` is not quoted".into()));
        assert_eq!(read("json"), Err("the key `json` is not followed by `:`".into()));
        assert_eq!(read(r#"json:"a"#), Err("the value of `json` is not a valid string".into()));
        assert_eq!(read(r#":"a""#), Err("`:` is not a key".into()));
        assert_eq!(read("\tjson:\"a\""), Err("`\t` is not a key".into()));
    }

    #[test]
    fn typos_are_close() {
        assert!(close_to(b"omitempy", b"omitempty"));
        assert!(close_to(b"omitemtpy", b"omitempty"));
        assert!(close_to(b"omit_empty", b"omitempty"));
        assert!(close_to(b"OmitEmpty", b"omitempty"));
        assert!(!close_to(b"omitzero", b"omitempty"));
        assert!(!close_to(b"intern", b"inline"));
    }
}
