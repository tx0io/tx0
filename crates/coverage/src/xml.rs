//! Just enough XML for coverage reports: elements with attributes, and text. Declarations,
//! comments, document types and processing instructions are skipped; character data
//! sections are text. Namespaces are not interpreted.

/// One step through a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Event<'a> {
    /// An element starts. `empty` for `<a/>`, which has no end event.
    Start {
        name: &'a str,
        attributes: Vec<(&'a str, String)>,
        empty: bool,
    },
    End {
        name: &'a str,
    },
    Text(String),
}

/// Reads events from a document. A malformed document gives an error with the byte offset.
pub(crate) struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self { text: text.strip_prefix('\u{feff}').unwrap_or(text), at: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn error<T>(&self, message: &str) -> Result<T, String> {
        Err(format!("{message} at byte {}", self.at))
    }

    /// Skips past `end`, which must follow.
    fn skip_past(&mut self, end: &str) -> Result<(), String> {
        match self.rest().find(end) {
            Some(i) => {
                self.at += i + end.len();
                Ok(())
            }
            None => self.error(&format!("missing `{end}`")),
        }
    }

    /// The next event, or `None` at the end.
    pub(crate) fn next_event(&mut self) -> Result<Option<Event<'a>>, String> {
        loop {
            let rest = self.rest();
            if rest.is_empty() {
                return Ok(None);
            }
            if !rest.starts_with('<') {
                let end = rest.find('<').unwrap_or(rest.len());
                let raw = &rest[..end];
                self.at += end;
                if raw.trim().is_empty() {
                    continue;
                }
                return Ok(Some(Event::Text(unescape(raw))));
            }
            if rest.starts_with("<?") {
                self.skip_past("?>")?;
            } else if rest.starts_with("<!--") {
                self.skip_past("-->")?;
            } else if let Some(data) = rest.strip_prefix("<![CDATA[") {
                let Some(end) = data.find("]]>") else { return self.error("missing `]]>`") };
                self.at += 9 + end + 3;
                return Ok(Some(Event::Text(data[..end].to_owned())));
            } else if rest.starts_with("<!") {
                self.skip_declaration()?;
            } else if let Some(after) = rest.strip_prefix("</") {
                let Some(end) = after.find('>') else { return self.error("missing `>`") };
                let name = after[..end].trim();
                self.at += 2 + end + 1;
                return Ok(Some(Event::End { name }));
            } else {
                return self.start().map(Some);
            }
        }
    }

    /// Skips `<!DOCTYPE ...>`, including an internal subset in brackets.
    fn skip_declaration(&mut self) -> Result<(), String> {
        let mut depth = 0usize;
        for (i, c) in self.rest().char_indices() {
            match c {
                '[' => depth += 1,
                ']' => depth = depth.saturating_sub(1),
                '>' if depth == 0 => {
                    self.at += i + 1;
                    return Ok(());
                }
                _ => {}
            }
        }
        self.error("missing `>`")
    }

    fn start(&mut self) -> Result<Event<'a>, String> {
        let text = self.text;
        let mut i = self.at + 1;
        let bytes = text.as_bytes();
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' && bytes[i] != b'/' {
            i += 1;
        }
        let name = &text[name_start..i];
        if name.is_empty() {
            return self.error("an element without a name");
        }
        let mut attributes = Vec::new();
        loop {
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            match bytes.get(i) {
                None => {
                    self.at = i;
                    return self.error("missing `>`");
                }
                Some(b'>') => {
                    self.at = i + 1;
                    return Ok(Event::Start { name, attributes, empty: false });
                }
                Some(b'/') if bytes.get(i + 1) == Some(&b'>') => {
                    self.at = i + 2;
                    return Ok(Event::Start { name, attributes, empty: true });
                }
                Some(_) => {
                    let key_start = i;
                    while i < bytes.len()
                        && bytes[i] != b'='
                        && !bytes[i].is_ascii_whitespace()
                        && bytes[i] != b'>'
                    {
                        i += 1;
                    }
                    let key = &text[key_start..i];
                    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                        i += 1;
                    }
                    if bytes.get(i) != Some(&b'=') {
                        self.at = i;
                        return self.error(&format!("attribute `{key}` without a value"));
                    }
                    i += 1;
                    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                        i += 1;
                    }
                    let Some(&quote) = bytes.get(i).filter(|q| **q == b'"' || **q == b'\'') else {
                        self.at = i;
                        return self.error("an attribute value without quotes");
                    };
                    let value_start = i + 1;
                    let Some(len) = text[value_start..].find(char::from(quote)) else {
                        self.at = i;
                        return self.error("an unterminated attribute value");
                    };
                    attributes.push((key, unescape(&text[value_start..value_start + len])));
                    i = value_start + len + 1;
                }
            }
        }
    }
}

/// Text with the predefined entities and character references replaced. Unknown entities
/// are kept as written.
pub(crate) fn unescape(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_owned();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';') else { break };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .map(|hex| u32::from_str_radix(hex, 16))
                .or_else(|| entity.strip_prefix('#').map(str::parse::<u32>))
                .and_then(Result::ok)
                .and_then(char::from_u32),
        };
        if let Some(c) = decoded {
            out.push(c);
            rest = &rest[end + 1..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// The value of an attribute.
pub(crate) fn attribute<'v>(attributes: &'v [(&str, String)], name: &str) -> Option<&'v str> {
    attributes.iter().find(|(k, _)| *k == name).map(|(_, v)| v.as_str())
}

#[cfg(test)]
mod tests {
    use super::{Event, Reader, unescape};

    fn events(text: &str) -> Result<Vec<Event<'_>>, String> {
        let mut reader = Reader::new(text);
        let mut out = Vec::new();
        while let Some(e) = reader.next_event()? {
            out.push(e);
        }
        Ok(out)
    }

    #[test]
    fn documents_become_events() {
        let doc = "<?xml version=\"1.0\"?>\n<!DOCTYPE report PUBLIC \"-//X\" \"r.dtd\" [<!ENTITY a \"b\">]>\n<!-- c -->\
                   <a x='1' y = \"&lt;2&#x41;\"><b/>t &amp; u<![CDATA[<raw>]]></a>";
        assert_eq!(
            events(doc).unwrap(),
            [
                Event::Start {
                    name: "a",
                    attributes: vec![("x", "1".into()), ("y", "<2A".into())],
                    empty: false
                },
                Event::Start { name: "b", attributes: vec![], empty: true },
                Event::Text("t & u".into()),
                Event::Text("<raw>".into()),
                Event::End { name: "a" },
            ]
        );
    }

    #[test]
    fn malformed_documents_are_errors() {
        for doc in ["<a", "<a x>", "<a x=1>", "<a x=\"1>", "<!-- open", "</a", "<>"] {
            assert!(events(doc).is_err(), "{doc}");
        }
        assert_eq!(unescape("&unknown; &#99999999; &"), "&unknown; &#99999999; &");
    }
}
