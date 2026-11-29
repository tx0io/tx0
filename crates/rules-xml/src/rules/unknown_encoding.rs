//! An XML declaration with an encoding name that parsers do not know, such as `utf8`
//! without the hyphen or `UTF_8`. Strict parsers reject the document.

use tx0_rule::Context;

use super::encoding_mismatch::declared;

declare!(
    UnknownEncoding,
    "unknown-encoding",
    Recommended,
    ["bug"],
    "the XML declaration names an encoding that does not exist"
);

const KNOWN: &[&str] = &[
    "utf-8",
    "utf-16",
    "utf-16le",
    "utf-16be",
    "utf-32",
    "iso-8859-1",
    "iso-8859-2",
    "iso-8859-3",
    "iso-8859-4",
    "iso-8859-5",
    "iso-8859-6",
    "iso-8859-7",
    "iso-8859-8",
    "iso-8859-9",
    "iso-8859-10",
    "iso-8859-13",
    "iso-8859-14",
    "iso-8859-15",
    "iso-8859-16",
    "us-ascii",
    "ascii",
    "windows-1250",
    "windows-1251",
    "windows-1252",
    "windows-1253",
    "windows-1254",
    "windows-1255",
    "windows-1256",
    "windows-1257",
    "windows-1258",
    "shift_jis",
    "euc-jp",
    "iso-2022-jp",
    "euc-kr",
    "gb2312",
    "gbk",
    "gb18030",
    "big5",
    "koi8-r",
    "koi8-u",
    "latin1",
    "cp1252",
    "macintosh",
    "ibm437",
    "ibm850",
    "iso-10646-ucs-2",
    "ucs-2",
];

fn check(cx: &mut Context<'_>) {
    let Some((encoding, range)) = declared(cx) else { return };
    if !KNOWN.contains(&encoding.as_str()) {
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            String::new(),
            format!("`{encoding}` is not an encoding name; write `UTF-8`"),
        )
        .emit();
    }
}
