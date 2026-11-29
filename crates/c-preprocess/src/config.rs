//! What a translation unit is preprocessed with: the toolchain profile, the language
//! standard, include directories and macros from the command line, and the reading of
//! `compile_commands.json`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tx0_fingerprint::{Fingerprint, StableHasher};

use crate::files::normalize;
use crate::lex::Dialect;
use crate::profile::Profile;

/// A language standard: the year of the C standard and whether GNU extensions are on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Std {
    /// 1989, 1994, 1999, 2011, 2017, 2023, or 2029 for the draft after C23.
    pub year: u16,
    pub gnu: bool,
}

impl Std {
    /// Reads a `-std=` value, such as `c17`, `gnu11` or `iso9899:1999`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        let (gnu, year) = match name {
            "c89" | "c90" | "iso9899:1990" | "ansi" => (false, 1989),
            "iso9899:199409" => (false, 1994),
            "c99" | "c9x" | "iso9899:1999" | "iso9899:199x" => (false, 1999),
            "c11" | "c1x" | "iso9899:2011" => (false, 2011),
            "c17" | "c18" | "iso9899:2017" | "iso9899:2018" => (false, 2017),
            "c23" | "c2x" | "iso9899:2024" => (false, 2023),
            "c2y" => (false, 2029),
            "gnu89" | "gnu90" => (true, 1989),
            "gnu99" | "gnu9x" => (true, 1999),
            "gnu11" | "gnu1x" => (true, 2011),
            "gnu17" | "gnu18" => (true, 2017),
            "gnu23" | "gnu2x" => (true, 2023),
            "gnu2y" => (true, 2029),
            _ => return None,
        };
        Some(Self { year, gnu })
    }

    /// The canonical name, as the profile's flags use it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match (self.gnu, self.year) {
            (false, 1989) => "c89",
            (false, 1994) => "iso9899:199409",
            (false, 1999) => "c99",
            (false, 2011) => "c11",
            (false, 2017) => "c17",
            (false, 2023) => "c23",
            (false, _) => "c2y",
            (true, ..=1994) => "gnu89",
            (true, 1999) => "gnu99",
            (true, 2011) => "gnu11",
            (true, 2017) => "gnu17",
            (true, 2023) => "gnu23",
            (true, _) => "gnu2y",
        }
    }

    pub(crate) fn c23(self) -> bool {
        self.year >= 2023
    }
}

/// How `#embed` appears in the output.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EmbedMode {
    /// As integer constants separated by commas, as the standard specifies.
    Tokens,
    /// As one token of kind `Other` whose spelling is the resource's path in quotes.
    Opaque,
}

/// Which macro definitions the output shows, as GCC's `-d` options ask.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MacroDump {
    #[default]
    None,
    /// `-dN`: `#define` and `#undef` directives where they stand, with names only.
    Names,
    /// `-dD`, or `-g3`: `#define` and `#undef` directives where they stand, the predefined
    /// macros first.
    Definitions,
    /// `-dM`: only the definitions of all macros at the end, sorted by name, instead of the
    /// tokens.
    Only,
}

/// A macro given on the command line.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CommandMacro {
    /// `-D name` or `-D name=value`; the name may have parameters.
    Define(String),
    /// `-U name`.
    Undef(String),
    /// `-A pred=answer` or `-A pred(answer)`.
    Assert(String),
    /// `-A -pred=answer`, or `-A -pred` for all answers; without the `-`.
    Unassert(String),
}

/// The operand of `#assert` or `#unassert` for an assertion given as `pred=answer`.
fn assertion_operand(assertion: &str) -> String {
    match assertion.split_once('=') {
        Some((pred, answer)) => format!("{pred}({answer})"),
        None => assertion.to_owned(),
    }
}

/// What a translation unit is preprocessed with.
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools, reason = "independent options of the command line")]
pub struct Config {
    pub profile: Arc<Profile>,
    pub std: Std,
    /// `-iquote`, searched for `#include "..."` only.
    pub quote_dirs: Vec<PathBuf>,
    /// `-I`.
    pub include_dirs: Vec<PathBuf>,
    /// `-isystem`.
    pub system_dirs: Vec<PathBuf>,
    /// `-idirafter`.
    pub after_dirs: Vec<PathBuf>,
    /// `-nostdinc`: the profile's directories are not searched.
    pub no_std_inc: bool,
    /// `-D` and `-U`, in order.
    pub macros: Vec<CommandMacro>,
    /// `-include`, in order.
    pub forced_includes: Vec<PathBuf>,
    /// `-imacros`, in order: read for their macros only.
    pub macro_files: Vec<PathBuf>,
    /// Flags the profile knows to change predefined macros, such as `-O2`.
    pub flags: Vec<String>,
    pub embed: EmbedMode,
    /// The directory relative paths are taken from.
    pub directory: PathBuf,
    /// `-trigraphs`: trigraphs are replaced whatever the standard. Without it they are
    /// replaced in the ISO modes before C23, as GCC does, and only warned about otherwise.
    pub trigraphs: bool,
    /// `$` in identifiers; `-fno-dollars-in-identifiers` turns it off.
    pub dollars: bool,
    /// `-fextended-identifiers` or `-fno-extended-identifiers`; by default identifiers
    /// may contain universal character names and UTF-8 from C99 on.
    pub extended_identifiers: Option<bool>,
    /// `-undef`: only the standard macros are predefined, and no assertions.
    pub undef: bool,
    /// The value `SOURCE_DATE_EPOCH` would have in GCC's environment: seconds since 1970,
    /// which set `__DATE__` and `__TIME__` as GCC sets them. It is never read from this
    /// process's environment. Without it, they are fixed strings of question marks, so
    /// that output does not depend on the clock.
    pub source_date_epoch: Option<String>,
    /// `-dD`, `-dN` or `-dM`.
    pub macro_dump: MacroDump,
    /// `-dI`: `#include` directives are kept in the output, before what they include.
    pub dump_includes: bool,
    /// Keep only the tokens of the main file in the output, and the expansions of the
    /// macros used there: the directives of headers are carried out, but their text is
    /// neither expanded nor kept, which saves both for a caller that looks only at the
    /// main file. The functions the text of the headers declares not to return, read as
    /// written, with any identifier containing `noreturn` taken for the attribute, are
    /// kept in [`crate::Unit::noreturn`]. The first fatal error, such as a header that is
    /// not found, ends the unit.
    pub main_tokens_only: bool,
}

impl Config {
    /// A configuration with the profile's default standard and nothing from a command
    /// line.
    #[must_use]
    pub fn new(profile: Arc<Profile>) -> Self {
        let std = Std::parse(&profile.std).unwrap_or(Std { year: 2017, gnu: true });
        Self {
            profile,
            std,
            quote_dirs: Vec::new(),
            include_dirs: Vec::new(),
            system_dirs: Vec::new(),
            after_dirs: Vec::new(),
            no_std_inc: false,
            macros: Vec::new(),
            forced_includes: Vec::new(),
            macro_files: Vec::new(),
            flags: Vec::new(),
            embed: EmbedMode::Tokens,
            directory: PathBuf::new(),
            trigraphs: false,
            dollars: true,
            extended_identifiers: None,
            undef: false,
            source_date_epoch: None,
            macro_dump: MacroDump::None,
            dump_includes: false,
            main_tokens_only: false,
        }
    }

    /// Whether trigraphs are replaced.
    #[must_use]
    pub fn replaces_trigraphs(&self) -> bool {
        self.trigraphs || !self.std.gnu && self.std.year < 2023
    }

    /// How files are lexed; `//` comments may still be turned on in system headers.
    pub(crate) fn dialect(&self) -> Dialect {
        let std = self.std;
        Dialect {
            c23: std.c23(),
            digraphs: std.gnu || std.year >= 1994,
            c99: std.gnu || std.year >= 1999,
            line_comments: std.gnu || std.year >= 1999,
            extended: self.extended_identifiers.unwrap_or(std.year >= 1999),
            dollars: self.dollars,
        }
    }

    /// A configuration from compiler arguments, the compiler itself excluded, with
    /// relative paths taken from `directory`. Arguments that do not concern the
    /// preprocessor are ignored.
    #[must_use]
    pub fn from_args(profile: Arc<Profile>, args: &[String], directory: &Path) -> Self {
        let mut config = Self::new(profile);
        config.directory = directory.to_path_buf();
        let path = |p: &str| -> PathBuf {
            let p = Path::new(p);
            if p.is_absolute() { p.to_path_buf() } else { normalize(&directory.join(p)) }
        };
        let mut debug_macros = false;
        let mut cplusplus: Option<bool> = None;
        let mut i = 0;
        while i < args.len() {
            let arg = args[i].as_str();
            // An option and its value, joined or as the next argument.
            let mut value = |name: &str| -> Option<String> {
                let rest = arg.strip_prefix(name)?;
                if !rest.is_empty() {
                    return Some(
                        rest.strip_prefix('=').filter(|_| name.len() > 2).unwrap_or(rest).to_owned(),
                    );
                }
                i += 1;
                args.get(i).cloned()
            };
            if let Some(dir) = value("-iquote") {
                config.quote_dirs.push(path(&dir));
            } else if let Some(dir) = value("-isystem") {
                config.system_dirs.push(path(&dir));
            } else if let Some(dir) = value("-idirafter") {
                config.after_dirs.push(path(&dir));
            } else if let Some(file) = value("-include") {
                config.forced_includes.push(PathBuf::from(file));
            } else if let Some(file) = value("-imacros") {
                config.macro_files.push(PathBuf::from(file));
            } else if arg.starts_with("-I") {
                if let Some(dir) = value("-I") {
                    config.include_dirs.push(path(&dir));
                }
            } else if arg.starts_with("-D") {
                if let Some(define) = value("-D") {
                    config.macros.push(CommandMacro::Define(define));
                }
            } else if arg.starts_with("-U") {
                if let Some(name) = value("-U") {
                    config.macros.push(CommandMacro::Undef(name));
                }
            } else if arg.starts_with("-A") {
                if let Some(assertion) = value("-A") {
                    config.macros.push(match assertion.strip_prefix('-') {
                        Some(rest) => CommandMacro::Unassert(rest.to_owned()),
                        None => CommandMacro::Assert(assertion),
                    });
                }
            } else if let Some(letters) =
                arg.strip_prefix("-d").filter(|l| !l.is_empty() && l.bytes().all(|b| b.is_ascii_uppercase()))
            {
                for letter in letters.bytes() {
                    match letter {
                        b'D' => config.macro_dump = MacroDump::Definitions,
                        b'N' => config.macro_dump = MacroDump::Names,
                        b'M' => config.macro_dump = MacroDump::Only,
                        b'I' => config.dump_includes = true,
                        _ => {}
                    }
                }
            } else if let Some(level) = arg
                .strip_prefix("-ggdb")
                .or_else(|| arg.strip_prefix("-g"))
                .filter(|l| l.is_empty() || l.len() == 1 && l.as_bytes()[0].is_ascii_digit())
            {
                // With -E, the last debugging level of 3 keeps definitions, as -dD does.
                debug_macros = level == "3";
            } else if arg == "-undef" {
                config.undef = true;
            } else if matches!(arg, "-trigraphs" | "--trigraphs") {
                config.trigraphs = true;
            } else if matches!(arg, "-fdollars-in-identifiers" | "-fno-dollars-in-identifiers") {
                config.dollars = arg == "-fdollars-in-identifiers";
            } else if matches!(arg, "-fextended-identifiers" | "-fno-extended-identifiers") {
                config.extended_identifiers = Some(arg == "-fextended-identifiers");
            } else if let Some(name) = arg.strip_prefix("-std=") {
                if let Some(std) = Std::parse(name) {
                    config.std = std;
                } else if config.profile.flag_group(arg).is_some() {
                    config.flags.push(arg.to_owned());
                }
            } else if let Some(language) = value("-x") {
                cplusplus = Some(matches!(language.as_str(), "c++" | "c++-header"));
            } else if arg == "-ansi" {
                config.std = Std { year: 1989, gnu: false };
            } else if arg == "-nostdinc" {
                config.no_std_inc = true;
            } else if matches!(arg, "-o" | "-MF" | "-MT" | "-MQ" | "-arch" | "-target" | "--target") {
                i += 1;
            } else if config.profile.flag_group(arg).is_some() {
                config.flags.push(arg.to_owned());
            }
            i += 1;
        }
        if debug_macros && config.macro_dump == MacroDump::None {
            config.macro_dump = MacroDump::Definitions;
        }
        config.set_language(cplusplus);
        config
    }

    /// Follows `-x`: C++ without a C++ standard gets g++'s default one, and C drops any.
    fn set_language(&mut self, cplusplus: Option<bool>) {
        match cplusplus {
            Some(true) if !self.is_cplusplus() => self.flags.push(DEFAULT_CXX_STD.to_owned()),
            Some(false) => self.flags.retain(|f| !is_cxx_std(f)),
            _ => {}
        }
    }

    /// Whether the unit is C++: a C++ standard is among the flags, from `-std=c++20` or
    /// `-x c++`, or from the name of the file of a `compile_commands.json` entry.
    #[must_use]
    pub fn is_cplusplus(&self) -> bool {
        self.flags.iter().any(|f| is_cxx_std(f))
    }

    /// A configuration from an entry of `compile_commands.json`.
    #[must_use]
    pub fn from_command(profile: Arc<Profile>, command: &CompileCommand) -> Self {
        let rest = command.arguments.get(1..).unwrap_or(&[]);
        let translated;
        let args = if command.arguments.first().is_some_and(|driver| is_msvc_driver(driver)) {
            translated = msvc_to_gnu(rest);
            &translated[..]
        } else {
            rest
        };
        let mut config = Self::from_args(profile, args, &command.directory);
        let cxx_file = command.file.extension().is_some_and(|e| {
            matches!(e.to_str(), Some("cc" | "cpp" | "cxx" | "c++" | "C" | "cp" | "CPP" | "ii"))
        });
        let explicit = args.iter().any(|a| a == "-x" || a.starts_with("-x"));
        if cxx_file && !explicit && !config.is_cplusplus() {
            config.flags.push(DEFAULT_CXX_STD.to_owned());
        }
        config
    }

    /// The directories searched for `#include "..."` after the including file's own, the
    /// index in it where the angle-bracket search starts, and the index from which on the
    /// directories hold system headers. Duplicates are removed, as GCC does: a directory
    /// given twice is searched where it first appears, and one given both as a user and as
    /// a system directory is searched as a system directory.
    pub(crate) fn search_path(&self) -> (Vec<PathBuf>, usize, usize) {
        let mut system: Vec<PathBuf> = self.system_dirs.iter().map(|p| normalize(p)).collect();
        if !self.no_std_inc {
            system.extend(self.profile.system_dirs.iter().map(|p| normalize(p)));
        }
        let mut angle = Vec::new();
        for dir in self.include_dirs.iter().map(|p| normalize(p)) {
            if !system.contains(&dir) && !angle.contains(&dir) {
                angle.push(dir);
            }
        }
        let user = angle.len();
        for dir in system.into_iter().chain(self.after_dirs.iter().map(|p| normalize(p))) {
            if !angle.contains(&dir) {
                angle.push(dir);
            }
        }
        let mut quote: Vec<PathBuf> = Vec::new();
        let profile_quote = if self.no_std_inc { &[][..] } else { &self.profile.quote_dirs[..] };
        for dir in self.quote_dirs.iter().chain(profile_quote).map(|p| normalize(p)) {
            if !angle.contains(&dir) && !quote.contains(&dir) {
                quote.push(dir);
            }
        }
        let start = quote.len();
        quote.extend(angle);
        (quote, start, start + user)
    }

    /// The text that defines the predefined macros and assertions of the profile.
    pub(crate) fn builtin_text(&self) -> String {
        let mut flags = vec![format!("-std={}", self.std.name())];
        flags.extend(self.flags.iter().cloned());
        if self.undef {
            flags.push("-undef".to_owned());
        }
        let mut text = String::new();
        for define in self.profile.predefined(&flags) {
            text.push_str("#define ");
            text.push_str(&define);
            text.push('\n');
        }
        for assertion in self.profile.predefined_assertions(&flags) {
            text.push_str("#assert ");
            text.push_str(&assertion_operand(&assertion));
            text.push('\n');
        }
        text
    }

    /// The text that applies `-D`, `-U` and `-A`.
    pub(crate) fn command_line_text(&self) -> String {
        let mut text = String::new();
        for m in &self.macros {
            match m {
                CommandMacro::Define(define) => {
                    let (name, value) = define.split_once('=').unwrap_or((define, "1"));
                    text.push_str("#define ");
                    text.push_str(name);
                    text.push(' ');
                    text.push_str(value);
                }
                CommandMacro::Undef(name) => {
                    text.push_str("#undef ");
                    text.push_str(name);
                }
                CommandMacro::Assert(assertion) => {
                    text.push_str("#assert ");
                    text.push_str(&assertion_operand(assertion));
                }
                CommandMacro::Unassert(assertion) => {
                    text.push_str("#unassert ");
                    text.push_str(&assertion_operand(assertion));
                }
            }
            text.push('\n');
        }
        text
    }

    /// A fingerprint of everything in the configuration that can change how a header
    /// reads, other than macros: the cache of headers is keyed by it.
    pub(crate) fn fingerprint(&self) -> Fingerprint {
        let mut hasher = StableHasher::new("tx0 c preprocess config v2");
        let (path, start, system) = self.search_path();
        hasher.write(&(path.len() as u64));
        for dir in &path {
            hasher.write(&dir.to_string_lossy().into_owned());
        }
        hasher.write(&(start as u64));
        hasher.write(&(system as u64));
        hasher.write(&self.std.year);
        hasher.write(&self.std.gnu);
        hasher.write(&self.profile.to_text());
        hasher.write(&matches!(self.embed, EmbedMode::Opaque));
        hasher.write(&self.replaces_trigraphs());
        hasher.write(&self.dollars);
        hasher.write(&self.dialect().extended);
        hasher.write(&self.source_date_epoch.as_deref().unwrap_or("\0"));
        hasher.write(&(self.macro_dump as u8));
        hasher.write(&self.dump_includes);
        hasher.write(&self.main_tokens_only);
        hasher.finish()
    }
}

/// An entry of `compile_commands.json`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CompileCommand {
    pub directory: PathBuf,
    pub file: PathBuf,
    /// The compiler and its arguments.
    pub arguments: Vec<String>,
}

impl CompileCommand {
    /// The source file, with a relative path taken from the directory.
    #[must_use]
    pub fn path(&self) -> PathBuf {
        if self.file.is_absolute() { self.file.clone() } else { normalize(&self.directory.join(&self.file)) }
    }
}

/// Reads `compile_commands.json`. Each entry has `directory`, `file`, and either
/// `arguments` or a `command` string, which is split as the shell of the system that wrote
/// it would: as a POSIX shell, or on Windows as programs there read their command line, so
/// that paths such as `C:\src\include` keep their backslashes.
///
/// # Errors
///
/// If the text is not JSON or an entry lacks one of these fields.
pub fn read_compile_commands(text: &str) -> Result<Vec<CompileCommand>, String> {
    let value = tx0_json::parse(text).map_err(|e| format!("compile_commands.json: {e:?}"))?;
    let entries = value.as_array().ok_or("compile_commands.json: not an array")?;
    let mut out = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let field = |name: &str| entry.get(name).and_then(tx0_json::Value::as_str);
        let directory = field("directory").ok_or(format!("entry {i}: no directory"))?;
        let file = field("file").ok_or(format!("entry {i}: no file"))?;
        let arguments = if let Some(args) = entry.get("arguments").and_then(tx0_json::Value::as_array) {
            args.iter().filter_map(|a| a.as_str().map(str::to_owned)).collect()
        } else if let Some(command) = field("command") {
            if cfg!(windows) { split_windows_command(command) } else { split_command(command) }
        } else {
            return Err(format!("entry {i}: neither arguments nor command"));
        };
        out.push(CompileCommand {
            directory: PathBuf::from(directory),
            file: PathBuf::from(file),
            arguments,
        });
    }
    Ok(out)
}

/// Splits a command line as a POSIX shell would, without expansions.
#[must_use]
pub fn split_command(command: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_word = true;
                for c in chars.by_ref() {
                    if c == '\'' {
                        break;
                    }
                    word.push(c);
                }
            }
            '"' => {
                in_word = true;
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some(next @ ('"' | '\\' | '$' | '`')) => word.push(next),
                            Some('\n') => {}
                            Some(next) => {
                                word.push('\\');
                                word.push(next);
                            }
                            None => word.push('\\'),
                        },
                        _ => word.push(c),
                    }
                }
            }
            '\\' => {
                in_word = true;
                match chars.next() {
                    Some('\n') | None => {}
                    Some(next) => word.push(next),
                }
            }
            c if c.is_whitespace() => {
                if in_word {
                    out.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }
    if in_word {
        out.push(word);
    }
    out
}

/// Splits a command line as programs on Windows read theirs (`CommandLineToArgvW`):
/// whitespace separates arguments outside double quotes, and a backslash is an ordinary
/// character unless backslashes precede a double quote, where each pair stands for one
/// backslash and an odd one quotes the double quote. Two double quotes within quotes are
/// one.
#[must_use]
pub fn split_windows_command(command: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quoted = false;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                in_word = true;
                let mut backslashes = 1;
                while chars.peek() == Some(&'\\') {
                    chars.next();
                    backslashes += 1;
                }
                if chars.peek() == Some(&'"') {
                    word.extend(std::iter::repeat_n('\\', backslashes / 2));
                    if backslashes % 2 == 1 {
                        chars.next();
                        word.push('"');
                    }
                } else {
                    word.extend(std::iter::repeat_n('\\', backslashes));
                }
            }
            '"' => {
                in_word = true;
                if quoted && chars.peek() == Some(&'"') {
                    chars.next();
                    word.push('"');
                } else {
                    quoted = !quoted;
                }
            }
            c if c.is_whitespace() && !quoted => {
                if in_word {
                    out.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }
    if in_word {
        out.push(word);
    }
    out
}

/// Whether `driver`, the first word of a compile command, is Microsoft's compiler or
/// clang's driver for its options: `cl` or `clang-cl`, with any directory and `.exe`.
fn is_msvc_driver(driver: &str) -> bool {
    let name = driver.rsplit(['/', '\\']).next().unwrap_or(driver).to_ascii_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    matches!(name, "cl" | "clang-cl")
}

/// The options of `cl` that concern the preprocessor, as the GNU options [`Config::from_args`]
/// reads: `/I`, `/D`, `/U` (also written with `-`, joined or with the value apart),
/// `/external:I` as a system directory, `/FI` as a forced include, `/std:`, and `/TP` or
/// `/TC` for the language. Other arguments are passed on as they are.
fn msvc_to_gnu(args: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let Some(option) = arg.strip_prefix('/').or_else(|| arg.strip_prefix('-')) else {
            out.push(arg.clone());
            i += 1;
            continue;
        };
        // An option of cl and its value, joined or as the next argument.
        let mut value = |name: &str| -> Option<String> {
            let rest = option.strip_prefix(name)?;
            if !rest.is_empty() {
                return Some(rest.to_owned());
            }
            i += 1;
            args.get(i).cloned()
        };
        if let Some(dir) = value("external:I") {
            out.extend(["-isystem".to_owned(), dir]);
        } else if let Some(file) = value("FI") {
            out.extend(["-include".to_owned(), file]);
        } else if option.starts_with('I') {
            if let Some(dir) = value("I") {
                out.extend(["-I".to_owned(), dir]);
            }
        } else if option.starts_with('D') {
            if let Some(define) = value("D") {
                // cl also takes `NAME#VALUE`, for command lines where `=` is awkward.
                let define = if define.contains('=') { define } else { define.replacen('#', "=", 1) };
                out.extend(["-D".to_owned(), define]);
            }
        } else if option.starts_with('U') {
            if let Some(name) = value("U") {
                out.extend(["-U".to_owned(), name]);
            }
        } else if let Some(std) = option.strip_prefix("std:") {
            out.push(format!("-std={std}"));
        } else if option == "TP" {
            out.extend(["-x".to_owned(), "c++".to_owned()]);
        } else if option == "TC" {
            out.extend(["-x".to_owned(), "c".to_owned()]);
        } else {
            out.push(arg.clone());
        }
        i += 1;
    }
    out
}

/// The C++ standard of g++ when none is given.
const DEFAULT_CXX_STD: &str = "-std=gnu++17";

/// Whether a flag chooses a C++ standard.
fn is_cxx_std(flag: &str) -> bool {
    flag.strip_prefix("-std=").is_some_and(|s| s.contains("++"))
}
