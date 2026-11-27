//! Asking GCC for its preprocessed output and comparing ours with it.
//!
//! Outputs are compared token by token after whitespace is normalized: our unit is
//! rendered as text, and both texts are split into tokens by the same lexer. Where the
//! tokens agree, the lines of `gcc -E` with line markers are compared with the presumed
//! lines of our tokens.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use tx0_c_preprocess::{Config, Kind, MacroDump, Profile, Session, tokenize};

/// Whether GCC can be run. On macOS, `gcc` is Clang under another name, which spaces and
/// spells some things differently, so it does not count; neither does MinGW's GCC on
/// Windows, whose C library limits the dates `SOURCE_DATE_EPOCH` can name.
pub(crate) fn available() -> bool {
    !cfg!(windows)
        && Command::new("gcc")
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success() && !o.stdout.windows(5).any(|w| w == b"clang"))
}

/// `gcc -E` on `file` with `args`, with or without line markers; `None` if GCC fails, or
/// with `allow_errors`, only if it stops before the end.
pub(crate) fn preprocess(args: &[String], file: &Path, markers: bool, allow_errors: bool) -> Option<Vec<u8>> {
    let (env, args) = split_env(args);
    let mut command = Command::new("gcc");
    command.env_remove("SOURCE_DATE_EPOCH");
    if let Some(epoch) = env {
        command.env("SOURCE_DATE_EPOCH", epoch);
    }
    command.args(args).arg("-E").arg("-w");
    if !markers {
        command.arg("-P");
    }
    let output = command.arg(file).output().ok()?;
    let complete = allow_errors && !String::from_utf8_lossy(&output.stderr).contains("fatal error");
    (output.status.success() || complete).then_some(output.stdout)
}

/// The prefix of an argument that is not an option but GCC's `SOURCE_DATE_EPOCH`, as the
/// testsuite sets it.
pub(crate) const EPOCH: &str = "SOURCE_DATE_EPOCH=";

/// The value of `SOURCE_DATE_EPOCH` among the arguments, and the other arguments.
pub(crate) fn split_env(args: &[String]) -> (Option<String>, Vec<String>) {
    let env = args.iter().find_map(|a| a.strip_prefix(EPOCH)).map(str::to_owned);
    (env, args.iter().filter(|a| !a.starts_with(EPOCH)).cloned().collect())
}

/// A profile recorded from the installed GCC.
pub(crate) fn capture() -> Option<Profile> {
    Profile::capture("gcc").ok()
}

/// The tokens of a text, as strings, with differences of spelling that do not matter
/// removed: `::` is two colons, as before C23, and universal character names in
/// identifiers are written as the characters they name, since GCC rewrites both forms.
pub(crate) fn tokens(text: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    for (kind, range) in tokenize(text) {
        let spelling = String::from_utf8_lossy(&text[range]).into_owned();
        if spelling == "::" {
            out.push(":".to_owned());
            out.push(":".to_owned());
        } else if kind == Kind::Ident && spelling.contains('\\') {
            out.push(decode_ucns(&spelling));
        } else {
            out.push(spelling);
        }
    }
    out
}

fn decode_ucns(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        let digits = match (c, chars.peek()) {
            ('\\', Some('u')) => 4,
            ('\\', Some('U')) => 8,
            _ => {
                out.push(c);
                continue;
            }
        };
        chars.next();
        let hex: String = chars.by_ref().take(digits).collect();
        out.push(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).unwrap_or('?'));
    }
    out
}

/// The tokens of each line of a text.
fn tokens_by_line(text: &[u8]) -> Vec<Vec<String>> {
    text.split(|&b| b == b'\n').map(tokens).filter(|line| !line.is_empty()).collect()
}

/// The tokens of a text by lines, flattened, with definitions sorted where GCC's order is
/// its own: `-dM` prints all macros in the order of its hash table, and `-dD` and `-dN`
/// print the predefined ones first in the order GCC defines them, which a profile does not
/// record. Each such run of `#define` lines is compared sorted.
fn dump_order(mut lines: Vec<Vec<String>>, dump: MacroDump) -> Vec<String> {
    let define = |line: &Vec<String>| line.len() > 1 && line[0] == "#" && line[1] == "define";
    let sorted = match dump {
        MacroDump::Only => lines.len(),
        MacroDump::Definitions | MacroDump::Names => lines.iter().take_while(|l| define(l)).count(),
        MacroDump::None => 0,
    };
    lines[..sorted].sort();
    lines.concat()
}

/// GCC writes long `#embed` data as `#embed "." __gnu__::__base64__("...")`; this writes
/// it as the integers it stands for.
pub(crate) fn expand_base64_embeds(text: &[u8]) -> Vec<u8> {
    const MARK: &[u8] = b"#embed \".\" __gnu__::__base64__(";
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if !text[i..].starts_with(MARK) {
            out.push(text[i]);
            i += 1;
            continue;
        }
        i += MARK.len();
        let mut data = Vec::new();
        while i < text.len() && text[i] != b')' {
            if text[i] == b'"' {
                i += 1;
                while i < text.len() && text[i] != b'"' {
                    data.push(text[i]);
                    i += 1;
                }
            }
            i += 1;
        }
        i += 1;
        let numbers: Vec<String> = base64(&data).iter().map(u8::to_string).collect();
        out.extend_from_slice(numbers.join(",").as_bytes());
    }
    out
}

fn base64(data: &[u8]) -> Vec<u8> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => u32::from(c - b'A'),
            b'a'..=b'z' => u32::from(c - b'a') + 26,
            b'0'..=b'9' => u32::from(c - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        })
    };
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for &c in data {
        let Some(v) = value(c) else { continue };
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits).to_le_bytes()[0]);
            acc &= (1 << bits) - 1;
        }
    }
    out
}

/// For each token of `gcc -E` output with line markers, its file and line.
pub(crate) fn token_lines(text: &[u8]) -> (Vec<String>, Vec<(String, u32)>) {
    let mut out = Vec::new();
    let mut lines = Vec::new();
    let (mut file, mut line) = (String::new(), 1u32);
    for raw in text.split(|&b| b == b'\n') {
        if let Some(rest) = raw.strip_prefix(b"# ") {
            let rest = String::from_utf8_lossy(rest);
            let mut parts = rest.splitn(2, ' ');
            if let (Some(n), Some(name)) = (parts.next(), parts.next())
                && let Ok(n) = n.parse::<u32>()
            {
                let name = name.split('"').nth(1).unwrap_or("").to_owned();
                file = name;
                line = n;
                continue;
            }
        }
        for t in tokens(raw) {
            out.push(t);
            lines.push((file.clone(), line));
        }
        line += 1;
    }
    (out, lines)
}

/// The result of comparing a set of files.
#[derive(Default, Debug)]
pub(crate) struct Report {
    pub(crate) files: usize,
    pub(crate) skipped: usize,
    pub(crate) equal: usize,
    pub(crate) tokens: usize,
    pub(crate) agreeing_tokens: usize,
    pub(crate) lines_compared: usize,
    pub(crate) lines_agreeing: usize,
    pub(crate) differences: Vec<String>,
    pub(crate) line_differences: Vec<String>,
}

impl Report {
    pub(crate) fn print(&self, name: &str) {
        println!(
            "{name}: {} files compared ({} skipped because gcc failed or the test needs an unsupported option), \
             {} equal ({:.1} %), tokens agreeing {:.3} % of {}, lines agreeing {:.2} % of {} tokens",
            self.files,
            self.skipped,
            self.equal,
            percent(self.equal, self.files),
            percent(self.agreeing_tokens, self.tokens),
            self.tokens,
            percent(self.lines_agreeing, self.lines_compared),
            self.lines_compared
        );
        for d in &self.differences {
            println!("  {d}");
        }
        for d in &self.line_differences {
            println!("  {d}");
        }
    }
}

#[allow(clippy::cast_precision_loss, reason = "a percentage for people")]
fn percent(a: usize, b: usize) -> f64 {
    if b == 0 { 100.0 } else { a as f64 * 100.0 / b as f64 }
}

/// The context of the first difference between two token lists.
fn first_difference(ours: &[String], theirs: &[String]) -> (usize, String) {
    let common = ours.iter().zip(theirs).take_while(|(a, b)| a == b).count();
    let suffix =
        ours[common..].iter().rev().zip(theirs[common..].iter().rev()).take_while(|(a, b)| a == b).count();
    let window = |v: &[String]| -> String {
        let from = common.saturating_sub(4);
        v[from..(common + 6).min(v.len())].join(" ")
    };
    let agreeing = common + suffix;
    (agreeing, format!("ours: …{}…\n      gcc:  …{}…", window(ours), window(theirs)))
}

/// Compares our output for each file with GCC's, using the same arguments for both.
pub(crate) fn compare(
    session: &mut Session,
    profile: &Arc<Profile>,
    files: &[(PathBuf, Vec<String>)],
    show: usize,
    markers: bool,
    allow_errors: bool,
) -> Report {
    let mut report = Report::default();
    let mut canonical: BTreeMap<String, String> = BTreeMap::new();
    let mut canon = |p: &str| -> String {
        canonical
            .entry(p.to_owned())
            .or_insert_with(|| {
                std::fs::canonicalize(p).map_or_else(|_| p.to_owned(), |c| c.to_string_lossy().into_owned())
            })
            .clone()
    };
    for (file, args) in files {
        let Some(gcc) = preprocess(args, file, false, allow_errors) else {
            report.skipped += 1;
            continue;
        };
        report.files += 1;
        let directory = file.parent().unwrap_or(Path::new("/"));
        let (epoch, options) = split_env(args);
        let mut config = Config::from_args(profile.clone(), &options, directory);
        config.source_date_epoch = epoch;
        let unit = session.preprocess(&config, file);
        let rendered = unit.render(session);
        let ours = dump_order(tokens_by_line(&rendered.text), config.macro_dump);
        let theirs = dump_order(tokens_by_line(&expand_base64_embeds(&gcc)), config.macro_dump);
        report.tokens += theirs.len().max(ours.len());
        if ours == theirs {
            report.equal += 1;
            report.agreeing_tokens += theirs.len();
        } else {
            let (agreeing, context) = first_difference(&ours, &theirs);
            report.agreeing_tokens += agreeing;
            if report.differences.len() < show {
                let mut message = format!("{}:\n      {context}", file.display());
                for d in unit.diagnostics.iter().take(3) {
                    let _ = write!(message, "\n      ({:?}: {})", d.severity, d.message);
                }
                report.differences.push(message);
            }
            continue;
        }
        if !markers
            || config.macro_dump != MacroDump::None
            || ours.len() != unit.tokens.len()
            || args.iter().any(|a| a == "-P")
        {
            continue;
        }
        let Some(with_markers) = preprocess(args, file, true, allow_errors) else { continue };
        let (marked, lines) = token_lines(&expand_base64_embeds(&with_markers));
        if marked != theirs {
            continue;
        }
        for (k, (gcc_file, gcc_line)) in lines.iter().enumerate() {
            let Some((our_name, our_line)) = unit.presumed_location(session, k) else { continue };
            report.lines_compared += 1;
            let ours_path = String::from_utf8_lossy(&our_name).into_owned();
            if *gcc_line == our_line && canon(gcc_file) == canon(&ours_path) {
                report.lines_agreeing += 1;
            } else if report.line_differences.len() < show {
                report.line_differences.push(format!(
                    "{}: token {k} `{}`: gcc {gcc_file}:{gcc_line}, ours {ours_path}:{our_line}",
                    file.display(),
                    ours[k]
                ));
            }
        }
    }
    report
}
