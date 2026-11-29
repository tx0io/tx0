//! Toolchain profiles: what a compiler predefines, where it looks for headers, and how it
//! answers `__has_attribute`, `__has_builtin` and the like.
//!
//! A profile is a small text file, one fact per line:
//!
//! ```text
//! # tx0 toolchain profile
//! compiler gcc 15.2.0 x86_64-linux-gnu
//! std gnu23
//! system /usr/include
//! define __GNUC__ 15
//! flag opt -O2 define __OPTIMIZE__ 1
//! flag pic -fno-PIE undef __PIE__
//! assert cpu=x86_64
//! flag m32 -m32 unassert cpu=x86_64
//! flag m32 -m32 assert cpu=i386
//! standard __STDC_VERSION__
//! attribute packed 1
//! c-attribute nodiscard 202003
//! builtin __builtin_expect 1
//! ```
//!
//! C++ is a language standard among the others: `flag std -std=gnu++20` lines say how
//! g++ predefines differently from the C compiler, and `cxx-builtin` and `cxx-attribute`
//! lines are its answers to `__has_builtin` and `__has_cpp_attribute`, which apply to C++
//! only. The built-in profile has them from `profiles/capture_cxx.py`.
//!
//! `define` lines are as `gcc -dM` prints them, without `#define`. A `flag` line says how
//! one command-line flag changes the predefined macros; of the flags of one group, such as
//! the optimization levels or the language standards, the last on a command line counts.
//! `assert` lines are the assertions GCC predefines for `#if #cpu(x86_64)` and the like,
//! which no compiler option lists; [`Profile::capture`] finds them by asking about the
//! predicates `system`, `cpu` and `machine` with known answers. `standard` lines name
//! the predefined macros that `-undef` keeps.
//! [`Profile::capture`] records a profile from an installed compiler by running it a few
//! times; this happens once, at setup, and never while analysing.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// A toolchain profile. See the [module documentation](self).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Profile {
    /// What the profile describes, for people.
    pub compiler: String,
    /// The language standard when no `-std` is given, such as `gnu23`.
    pub std: String,
    /// Directories searched for `#include <...>` after those of the command line.
    pub system_dirs: Vec<PathBuf>,
    /// Directories searched for `#include "..."` before the angle-bracket ones.
    pub quote_dirs: Vec<PathBuf>,
    /// Predefined macros, as `gcc -dM` prints them without `#define`.
    pub defines: Vec<String>,
    /// Predefined assertions, as `predicate=answer`.
    pub assertions: Vec<String>,
    /// The predefined macros that `-undef` keeps.
    pub standard: Vec<String>,
    pub flags: Vec<FlagEffect>,
    /// `__has_attribute`, by attribute name.
    pub attributes: BTreeMap<String, u64>,
    /// `__has_c_attribute`, by attribute name.
    pub c_attributes: BTreeMap<String, u64>,
    /// `__has_builtin`, by name.
    pub builtins: BTreeMap<String, u64>,
    /// `__has_builtin` in C++, by name, besides [`Profile::builtins`].
    pub cxx_builtins: BTreeMap<String, u64>,
    /// `__has_cpp_attribute`, by attribute name as written.
    pub cxx_attributes: BTreeMap<String, u64>,
    /// `__has_feature`, by name.
    pub features: BTreeMap<String, u64>,
    /// `__has_extension`, by name.
    pub extensions: BTreeMap<String, u64>,
}

/// How one command-line flag changes the predefined macros.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FlagEffect {
    /// Flags of one group replace each other; the last on a command line counts.
    pub group: String,
    pub flag: String,
    /// Macros the flag defines or redefines, as in [`Profile::defines`].
    pub defines: Vec<String>,
    /// Macros the flag removes.
    pub undefs: Vec<String>,
    /// Assertions the flag adds, as `predicate=answer`.
    pub asserts: Vec<String>,
    /// Assertions the flag removes.
    pub unasserts: Vec<String>,
}

/// The name of the macro of a `define` line.
pub(crate) fn define_name(define: &str) -> &str {
    let end = define.find(['(', ' ']).unwrap_or(define.len());
    &define[..end]
}

/// The built-in profile: GCC 15 on x86-64 Linux, as captured from a Debian-style
/// installation.
const GCC_X86_64_LINUX: &str = include_str!("../profiles/gcc-x86_64-linux-gnu.txt");
const GCC_X86_64_LINUX_CXX: &str = include_str!("../profiles/gcc-x86_64-linux-gnu-cxx.txt");

impl Profile {
    /// The built-in GCC-like profile for x86-64 Linux.
    ///
    /// # Panics
    ///
    /// If the built-in profile did not parse, which a test rules out.
    #[must_use]
    pub fn gcc() -> Self {
        Self::parse(&format!("{GCC_X86_64_LINUX}{GCC_X86_64_LINUX_CXX}"))
            .expect("the built-in profile parses")
    }

    /// Reads a profile from its text.
    ///
    /// # Errors
    ///
    /// For a line that is not one of the forms in the [module documentation](self), with
    /// its number.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut profile = Self::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim_end();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            let bad = || format!("line {}: cannot read `{line}`", number + 1);
            let value = |rest: &str| -> Result<(String, u64), String> {
                let (name, value) = rest.rsplit_once(' ').ok_or_else(bad)?;
                Ok((name.to_owned(), value.parse().map_err(|_| bad())?))
            };
            match word {
                "compiler" => rest.clone_into(&mut profile.compiler),
                "std" => rest.clone_into(&mut profile.std),
                "system" => profile.system_dirs.push(PathBuf::from(rest)),
                "quote" => profile.quote_dirs.push(PathBuf::from(rest)),
                "define" => profile.defines.push(rest.to_owned()),
                "assert" => profile.assertions.push(rest.to_owned()),
                "standard" => profile.standard.push(rest.to_owned()),
                "flag" => {
                    let mut parts = rest.splitn(4, ' ');
                    let (Some(group), Some(flag), Some(action)) = (parts.next(), parts.next(), parts.next())
                    else {
                        return Err(bad());
                    };
                    let operand = parts.next().unwrap_or("");
                    let index = profile.flags.iter().rposition(|f| f.flag == flag).unwrap_or_else(|| {
                        profile.flags.push(FlagEffect::new(group, flag));
                        profile.flags.len() - 1
                    });
                    let effect = &mut profile.flags[index];
                    match action {
                        "define" => effect.defines.push(operand.to_owned()),
                        "undef" => effect.undefs.push(operand.to_owned()),
                        "assert" => effect.asserts.push(operand.to_owned()),
                        "unassert" => effect.unasserts.push(operand.to_owned()),
                        "none" => {}
                        _ => return Err(bad()),
                    }
                }
                "attribute" | "c-attribute" | "builtin" | "cxx-builtin" | "cxx-attribute" | "feature"
                | "extension" => {
                    let (name, value) = value(rest)?;
                    let map = match word {
                        "attribute" => &mut profile.attributes,
                        "c-attribute" => &mut profile.c_attributes,
                        "builtin" => &mut profile.builtins,
                        "cxx-builtin" => &mut profile.cxx_builtins,
                        "cxx-attribute" => &mut profile.cxx_attributes,
                        "feature" => &mut profile.features,
                        _ => &mut profile.extensions,
                    };
                    map.insert(name, value);
                }
                _ => return Err(bad()),
            }
        }
        Ok(profile)
    }

    /// The profile as text, in the form [`Profile::parse`] reads.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut out = String::from("# tx0 toolchain profile\n");
        let _ = writeln!(out, "compiler {}", self.compiler);
        let _ = writeln!(out, "std {}", self.std);
        for dir in &self.quote_dirs {
            let _ = writeln!(out, "quote {}", dir.display());
        }
        for dir in &self.system_dirs {
            let _ = writeln!(out, "system {}", dir.display());
        }
        for define in &self.defines {
            let _ = writeln!(out, "define {define}");
        }
        for assertion in &self.assertions {
            let _ = writeln!(out, "assert {assertion}");
        }
        for name in &self.standard {
            let _ = writeln!(out, "standard {name}");
        }
        for effect in &self.flags {
            if effect.defines.is_empty()
                && effect.undefs.is_empty()
                && effect.asserts.is_empty()
                && effect.unasserts.is_empty()
            {
                let _ = writeln!(out, "flag {} {} none", effect.group, effect.flag);
            }
            for define in &effect.defines {
                let _ = writeln!(out, "flag {} {} define {define}", effect.group, effect.flag);
            }
            for undef in &effect.undefs {
                let _ = writeln!(out, "flag {} {} undef {undef}", effect.group, effect.flag);
            }
            for assertion in &effect.asserts {
                let _ = writeln!(out, "flag {} {} assert {assertion}", effect.group, effect.flag);
            }
            for assertion in &effect.unasserts {
                let _ = writeln!(out, "flag {} {} unassert {assertion}", effect.group, effect.flag);
            }
        }
        for (word, map) in [
            ("attribute", &self.attributes),
            ("c-attribute", &self.c_attributes),
            ("builtin", &self.builtins),
            ("cxx-builtin", &self.cxx_builtins),
            ("cxx-attribute", &self.cxx_attributes),
            ("feature", &self.features),
            ("extension", &self.extensions),
        ] {
            for (name, value) in map {
                let _ = writeln!(out, "{word} {name} {value}");
            }
        }
        out
    }

    /// The group of a command-line flag, if the profile knows how it changes the
    /// predefined macros.
    #[must_use]
    pub fn flag_group(&self, flag: &str) -> Option<&str> {
        self.flags.iter().find(|f| f.flag == flag).map(|f| f.group.as_str())
    }

    /// The effects of the flags given: of each group, the last flag counts, and groups
    /// apply in the profile's order.
    fn effects<'a>(&'a self, flags: &'a [String]) -> impl Iterator<Item = &'a FlagEffect> {
        let mut chosen: BTreeMap<&str, &str> = BTreeMap::new();
        for flag in flags {
            if let Some(group) = self.flag_group(flag) {
                chosen.insert(group, flag);
            }
        }
        self.flags.iter().filter(move |e| chosen.get(e.group.as_str()) == Some(&e.flag.as_str()))
    }

    /// The predefined macros with the given flags in effect, as `define` lines, in a
    /// stable order. With `-undef` among the flags, only the standard ones.
    #[must_use]
    pub fn predefined(&self, flags: &[String]) -> Vec<String> {
        let mut macros: BTreeMap<String, String> =
            self.defines.iter().map(|d| (define_name(d).to_owned(), d.clone())).collect();
        for effect in self.effects(flags) {
            for undef in &effect.undefs {
                macros.remove(undef);
            }
            for define in &effect.defines {
                macros.insert(define_name(define).to_owned(), define.clone());
            }
        }
        if flags.iter().any(|f| f == "-undef") {
            macros.retain(|name, _| self.standard.contains(name));
        }
        macros.into_values().collect()
    }

    /// The predefined assertions with the given flags in effect, as `predicate=answer`.
    /// With `-undef` among the flags, none.
    #[must_use]
    pub fn predefined_assertions(&self, flags: &[String]) -> Vec<String> {
        if flags.iter().any(|f| f == "-undef") {
            return Vec::new();
        }
        let mut out = self.assertions.clone();
        for effect in self.effects(flags) {
            out.retain(|a| !effect.unasserts.contains(a));
            for assertion in &effect.asserts {
                if !out.contains(assertion) {
                    out.push(assertion.clone());
                }
            }
        }
        out
    }

    /// The answer to `__has_attribute(name)`; `name` may carry the scope `gnu::`.
    pub(crate) fn has_attribute(&self, name: &str) -> u64 {
        let name = name.strip_prefix("gnu::").or_else(|| name.strip_prefix("__gnu__::")).unwrap_or(name);
        let bare = name.strip_prefix("__").and_then(|n| n.strip_suffix("__")).unwrap_or(name);
        self.attributes.get(bare).copied().unwrap_or(0)
    }

    /// The answer to `__has_cpp_attribute(name)` in C++. Spellings with and without the
    /// underscores around the name are the same attribute.
    pub(crate) fn has_cpp_attribute(&self, name: &str) -> u64 {
        if let Some(&value) = self.cxx_attributes.get(name) {
            return value;
        }
        let (scope, attribute) = name.rsplit_once("::").map_or(("", name), |(s, a)| (s, a));
        let bare = attribute.strip_prefix("__").and_then(|n| n.strip_suffix("__")).unwrap_or(attribute);
        let scope = scope.strip_prefix("__").and_then(|n| n.strip_suffix("__")).unwrap_or(scope);
        let key = if scope.is_empty() { bare.to_owned() } else { format!("{scope}::{bare}") };
        self.cxx_attributes.get(&key).copied().unwrap_or(0)
    }

    /// The answer to `__has_c_attribute(name)`.
    pub(crate) fn has_c_attribute(&self, name: &str) -> u64 {
        if let Some(gnu) = name.strip_prefix("gnu::").or_else(|| name.strip_prefix("__gnu__::")) {
            return u64::from(self.has_attribute(gnu) != 0);
        }
        let bare = name.strip_prefix("__").and_then(|n| n.strip_suffix("__")).unwrap_or(name);
        self.c_attributes.get(bare).copied().unwrap_or(0)
    }

    /// Records the profile of an installed GCC-compatible compiler, such as `gcc` or
    /// `clang`: its predefined macros for each language standard and for the flags that
    /// change them, its include directories, and its answers to `__has_attribute` and the
    /// like for the names in this crate's lists.
    ///
    /// # Errors
    ///
    /// If the compiler cannot be run or its output cannot be read.
    pub fn capture(compiler: &str) -> Result<Self, String> {
        let version = run(compiler, &["-dumpfullversion"], b"").unwrap_or_default();
        let machine = run(compiler, &["-dumpmachine"], b"").unwrap_or_default();
        let defines = dump_macros(compiler, &[])?;
        let mut profile = Self {
            compiler: format!("{compiler} {} {}", version.trim(), machine.trim()).trim().to_owned(),
            defines: defines.values().cloned().collect(),
            ..Self::default()
        };
        let base_assertions = probe_assertions(compiler, &[])?;
        profile.assertions.clone_from(&base_assertions);
        profile.standard = dump_macros(compiler, &["-undef"])?.into_keys().collect();
        let (quote, system) = include_dirs(compiler)?;
        profile.quote_dirs = quote;
        profile.system_dirs = system;
        let version = defines.get("__STDC_VERSION__").map_or("", String::as_str);
        let gnu = !defines.contains_key("__STRICT_ANSI__");
        STDS.iter()
            .find(|(name, value)| value_of(version) == *value && name.starts_with("gnu") == gnu)
            .map_or("gnu17", |(name, _)| *name)
            .clone_into(&mut profile.std);
        let groups = STDS
            .iter()
            .map(|(name, _)| ("std", format!("-std={name}")))
            .chain(PROBED_FLAGS.iter().map(|(group, flag)| (*group, (*flag).to_owned())));
        for (group, flag) in groups {
            let Ok(with) = dump_macros(compiler, &[flag.as_str()]) else { continue };
            let mut effect = FlagEffect::new(group, &flag);
            for (name, define) in &with {
                if defines.get(name) != Some(define) {
                    effect.defines.push(define.clone());
                }
            }
            for name in defines.keys() {
                if !with.contains_key(name) {
                    effect.undefs.push(name.clone());
                }
            }
            if ASSERTION_FLAGS.contains(&effect.flag.as_str()) {
                let with = probe_assertions(compiler, &[effect.flag.as_str()])?;
                effect.asserts = with.iter().filter(|a| !base_assertions.contains(a)).cloned().collect();
                effect.unasserts = base_assertions.iter().filter(|a| !with.contains(a)).cloned().collect();
            }
            profile.flags.push(effect);
        }
        probe(compiler, &mut profile)?;
        Ok(profile)
    }
}

impl FlagEffect {
    fn new(group: &str, flag: &str) -> Self {
        Self {
            group: group.to_owned(),
            flag: flag.to_owned(),
            defines: Vec::new(),
            undefs: Vec::new(),
            asserts: Vec::new(),
            unasserts: Vec::new(),
        }
    }
}

/// Targets asked about for the predicates `cpu` and `machine`.
const TARGETS: &[&str] = &[
    "x86_64",
    "i386",
    "aarch64",
    "arm",
    "riscv",
    "powerpc",
    "powerpc64",
    "mips",
    "s390",
    "sparc",
    "sparc64",
    "ia64",
    "m68k",
    "alpha",
    "loongarch",
];

/// Systems asked about for the predicate `system`.
const SYSTEMS: &[&str] = &[
    "linux", "unix", "posix", "gnu", "bsd", "freebsd", "netbsd", "openbsd", "darwin", "mach", "hurd",
    "windows", "winnt", "svr4", "solaris",
];

/// Flags whose effect on the predefined assertions is recorded: those that change the
/// target.
const ASSERTION_FLAGS: &[&str] = &["-m32", "-mx32", "-m64"];

/// The predefined assertions among the known answers, as `predicate=answer`.
fn probe_assertions(compiler: &str, flags: &[&str]) -> Result<Vec<String>, String> {
    let mut input = String::new();
    let questions = SYSTEMS
        .iter()
        .map(|s| ("system", *s))
        .chain(TARGETS.iter().flat_map(|t| [("cpu", *t), ("machine", *t)]));
    for (predicate, answer) in questions {
        let _ = writeln!(input, "#if #{predicate}({answer})\n\"{predicate}={answer}\"\n#endif");
    }
    let mut args = flags.to_vec();
    args.extend(["-w", "-E", "-P", "-x", "c", "-"]);
    let text = run(compiler, &args, input.as_bytes())?;
    Ok(text
        .lines()
        .filter_map(|l| l.trim().strip_prefix('"')?.strip_suffix('"'))
        .map(str::to_owned)
        .collect())
}

fn value_of(define_value: &str) -> &str {
    define_value.split_once(' ').map_or("", |(_, v)| v)
}

/// The language standards a profile knows, with the value of `__STDC_VERSION__`.
const STDS: &[(&str, &str)] = &[
    ("c89", ""),
    ("iso9899:199409", "199409L"),
    ("c99", "199901L"),
    ("c11", "201112L"),
    ("c17", "201710L"),
    ("c23", "202311L"),
    ("c2y", "202500L"),
    ("gnu89", ""),
    ("gnu99", "199901L"),
    ("gnu11", "201112L"),
    ("gnu17", "201710L"),
    ("gnu23", "202311L"),
    ("gnu2y", "202500L"),
];

/// Flags that change predefined macros, by group.
const PROBED_FLAGS: &[(&str, &str)] = &[
    ("opt", "-O0"),
    ("opt", "-O"),
    ("opt", "-O1"),
    ("opt", "-O2"),
    ("opt", "-O3"),
    ("opt", "-Os"),
    ("opt", "-Oz"),
    ("opt", "-Og"),
    ("opt", "-Ofast"),
    ("pic", "-fPIC"),
    ("pic", "-fpic"),
    ("pic", "-fPIE"),
    ("pic", "-fpie"),
    ("pic", "-fno-PIC"),
    ("pic", "-fno-pic"),
    ("pic", "-fno-PIE"),
    ("pic", "-fno-pie"),
    ("char", "-funsigned-char"),
    ("char", "-fsigned-char"),
    ("char", "-fno-unsigned-char"),
    ("char", "-fno-signed-char"),
    ("wchar", "-fshort-wchar"),
    ("wchar", "-fno-short-wchar"),
    ("hosted", "-ffreestanding"),
    ("hosted", "-fhosted"),
    ("cmodel", "-mcmodel=small"),
    ("cmodel", "-mcmodel=kernel"),
    ("cmodel", "-mcmodel=medium"),
    ("cmodel", "-mcmodel=large"),
    ("sse", "-mno-sse"),
    ("sse2", "-mno-sse2"),
    ("mmx", "-mno-mmx"),
    ("x87", "-mno-80387"),
    ("avx", "-mno-avx"),
    ("3dnow", "-mno-3dnow"),
    ("fpmath", "-msoft-float"),
    ("general-regs", "-mgeneral-regs-only"),
    ("thread", "-pthread"),
    ("ssp", "-fstack-protector"),
    ("ssp", "-fstack-protector-strong"),
    ("ssp", "-fstack-protector-all"),
    ("ssp", "-fno-stack-protector"),
    ("openmp", "-fopenmp"),
    ("fast-math", "-ffast-math"),
    ("finite-math", "-ffinite-math-only"),
    ("math-errno", "-fno-math-errno"),
    ("exceptions", "-fexceptions"),
    ("inline", "-fno-inline"),
    ("gnu-inline", "-fgnu89-inline"),
    ("asan", "-fsanitize=address"),
    ("tsan", "-fsanitize=thread"),
    ("ubsan", "-fsanitize=undefined"),
    ("march", "-march=x86-64"),
    ("march", "-march=x86-64-v2"),
    ("march", "-march=x86-64-v3"),
    ("march", "-march=x86-64-v4"),
    ("march", "-march=native"),
    ("sse4", "-msse4.2"),
    ("avx2", "-mavx2"),
    ("avx512", "-mavx512f"),
    ("m32", "-m32"),
    ("mx32", "-mx32"),
    ("m64", "-m64"),
    ("cet", "-fcf-protection"),
    ("retpoline", "-mindirect-branch=thunk-extern"),
    ("trapv", "-ftrapv"),
    ("wrapv", "-fwrapv"),
    ("no-builtin", "-fno-builtin"),
    ("lto", "-flto"),
    ("profile", "-pg"),
    ("gnu-tm", "-fgnu-tm"),
];

fn run(compiler: &str, args: &[&str], input: &[u8]) -> Result<String, String> {
    let mut child = Command::new(compiler)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run {compiler}: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input).map_err(|e| format!("cannot write to {compiler}: {e}"))?;
    }
    let output = child.wait_with_output().map_err(|e| format!("cannot run {compiler}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "{compiler} {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok(text)
}

/// `compiler -dM -E` with `flags`, by macro name.
fn dump_macros(compiler: &str, flags: &[&str]) -> Result<BTreeMap<String, String>, String> {
    let mut args = flags.to_vec();
    args.extend(["-dM", "-E", "-x", "c", "-"]);
    let text = run(compiler, &args, b"")?;
    Ok(text
        .lines()
        .filter_map(|line| line.strip_prefix("#define "))
        .map(|define| (define_name(define).to_owned(), define.to_owned()))
        .collect())
}

/// The quote and angle-bracket include directories from `compiler -E -v`.
fn include_dirs(compiler: &str) -> Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
    let text = run(compiler, &["-E", "-v", "-x", "c", "-"], b"")?;
    let (mut quote, mut system) = (Vec::new(), Vec::new());
    let mut target = None;
    for line in text.lines() {
        if line.starts_with("#include \"...\" search starts here") {
            target = Some(true);
        } else if line.starts_with("#include <...> search starts here") {
            target = Some(false);
        } else if line.starts_with("End of search list") {
            target = None;
        } else if let (Some(is_quote), Some(dir)) = (target, line.strip_prefix(' ')) {
            let dir = dir.trim_end_matches(" (framework directory)");
            if is_quote { &mut quote } else { &mut system }.push(PathBuf::from(dir));
        }
    }
    Ok((quote, system))
}

/// Asks the compiler about each name of the lists below and records the answers.
fn probe(compiler: &str, profile: &mut Profile) -> Result<(), String> {
    let mut input = String::new();
    for name in ATTRIBUTES {
        let _ = writeln!(input, "\"attribute {name}\" __has_attribute({name})");
    }
    for name in C_ATTRIBUTES {
        let _ = writeln!(input, "\"c-attribute {name}\" __has_c_attribute({name})");
    }
    let library = LIBRARY.iter().flat_map(|name| [(*name).to_owned(), format!("__builtin_{name}")]);
    for name in BUILTINS.iter().map(|n| (*n).to_owned()).chain(library) {
        let _ = writeln!(input, "\"builtin {name}\" __has_builtin({name})");
    }
    for name in FEATURES {
        let _ = writeln!(input, "\"feature {name}\" __has_feature({name})");
        let _ = writeln!(input, "\"extension {name}\" __has_extension({name})");
    }
    let text = run(compiler, &["-E", "-P", "-x", "c", "-"], input.as_bytes())?;
    for line in text.lines() {
        let Some(rest) = line.strip_prefix('"') else { continue };
        let Some((key, value)) = rest.split_once('"') else { continue };
        let Some((word, name)) = key.split_once(' ') else { continue };
        let Ok(value) = value.trim().parse::<u64>() else { continue };
        if value == 0 {
            continue;
        }
        let map = match word {
            "attribute" => &mut profile.attributes,
            "c-attribute" => &mut profile.c_attributes,
            "builtin" => &mut profile.builtins,
            "feature" => &mut profile.features,
            "extension" => &mut profile.extensions,
            _ => continue,
        };
        map.insert(name.to_owned(), value);
    }
    Ok(())
}

/// GNU attributes asked about when capturing a profile.
const ATTRIBUTES: &[&str] = &[
    "access",
    "alias",
    "aligned",
    "alloc_align",
    "alloc_size",
    "always_inline",
    "artificial",
    "assume",
    "assume_aligned",
    "cleanup",
    "cold",
    "common",
    "const",
    "constructor",
    "copy",
    "counted_by",
    "deprecated",
    "designated_init",
    "destructor",
    "error",
    "externally_visible",
    "fallthrough",
    "flag_enum",
    "flatten",
    "format",
    "format_arg",
    "gnu_inline",
    "hardbool",
    "hot",
    "ifunc",
    "interrupt",
    "leaf",
    "malloc",
    "may_alias",
    "mode",
    "no_icf",
    "no_instrument_function",
    "no_profile_instrument_function",
    "no_reorder",
    "no_sanitize",
    "no_sanitize_address",
    "no_sanitize_coverage",
    "no_sanitize_thread",
    "no_sanitize_undefined",
    "no_split_stack",
    "no_stack_limit",
    "no_stack_protector",
    "noclone",
    "nocommon",
    "noinit",
    "noinline",
    "noipa",
    "nonnull",
    "nonstring",
    "noplt",
    "noreturn",
    "nothrow",
    "null_terminated_string_arg",
    "objc_root_class",
    "optimize",
    "packed",
    "patchable_function_entry",
    "persistent",
    "pure",
    "retain",
    "returns_nonnull",
    "returns_twice",
    "scalar_storage_order",
    "section",
    "sentinel",
    "simd",
    "stack_protect",
    "strict_flex_array",
    "symver",
    "tainted_args",
    "target",
    "target_clones",
    "tls_model",
    "transparent_union",
    "unavailable",
    "uninitialized",
    "unused",
    "used",
    "vector_size",
    "visibility",
    "warn_if_not_aligned",
    "warn_unused_result",
    "warning",
    "weak",
    "weakref",
    "zero_call_used_regs",
    "musttail",
    "nodiscard",
    "maybe_unused",
    "unsequenced",
    "reproducible",
    "fd_arg",
    "fd_arg_read",
    "fd_arg_write",
    "expected_throw",
    "indirect_branch",
    "function_return",
    "naked",
    "ms_abi",
    "sysv_abi",
    "regparm",
    "stdcall",
    "cdecl",
    "fastcall",
    "thiscall",
    "force_align_arg_pointer",
    "ms_struct",
    "gcc_struct",
    "nocf_check",
    "cf_check",
    "indirect_return",
    "fentry_name",
    "fentry_section",
    "min_vector_width",
    "btf_decl_tag",
    "btf_type_tag",
    "preserve_access_index",
    "enum_extensibility",
    "diagnose_if",
    "overloadable",
    "availability",
    "objc_boxable",
    "swift_name",
    "address_space",
    "noderef",
    "no_caller_saved_registers",
];

/// Standard attributes asked about with `__has_c_attribute`.
const C_ATTRIBUTES: &[&str] = &[
    "deprecated",
    "fallthrough",
    "maybe_unused",
    "nodiscard",
    "noreturn",
    "_Noreturn",
    "unsequenced",
    "reproducible",
    "assume",
    "nodiscard",
];

/// Builtins asked about when capturing a profile.
const BUILTINS: &[&str] = &[
    "__builtin_abs",
    "__builtin_add_overflow",
    "__builtin_add_overflow_p",
    "__builtin_alloca",
    "__builtin_alloca_with_align",
    "__builtin_assume_aligned",
    "__builtin_bitreverse32",
    "__builtin_bswap16",
    "__builtin_bswap32",
    "__builtin_bswap64",
    "__builtin_bswap128",
    "__builtin_call_with_static_chain",
    "__builtin_choose_expr",
    "__builtin_classify_type",
    "__builtin_clear_padding",
    "__builtin_clz",
    "__builtin_clzg",
    "__builtin_clzl",
    "__builtin_clzll",
    "__builtin_complex",
    "__builtin_constant_p",
    "__builtin_convertvector",
    "__builtin_counted_by_ref",
    "__builtin_cpu_init",
    "__builtin_cpu_is",
    "__builtin_cpu_supports",
    "__builtin_ctz",
    "__builtin_ctzg",
    "__builtin_ctzl",
    "__builtin_ctzll",
    "__builtin_dynamic_object_size",
    "__builtin_expect",
    "__builtin_expect_with_probability",
    "__builtin_extend_pointer",
    "__builtin_extract_return_addr",
    "__builtin_ffs",
    "__builtin_ffsg",
    "__builtin_ffsl",
    "__builtin_ffsll",
    "__builtin_FILE",
    "__builtin_FUNCTION",
    "__builtin_LINE",
    "__builtin_frame_address",
    "__builtin_free",
    "__builtin_has_attribute",
    "__builtin_huge_val",
    "__builtin_huge_valf",
    "__builtin_inf",
    "__builtin_inff",
    "__builtin_is_constant_evaluated",
    "__builtin_isfinite",
    "__builtin_isinf",
    "__builtin_isinf_sign",
    "__builtin_isnan",
    "__builtin_isnormal",
    "__builtin_issignaling",
    "__builtin_launder",
    "__builtin_malloc",
    "__builtin_memcmp",
    "__builtin_memcpy",
    "__builtin_memmove",
    "__builtin_memset",
    "__builtin_mul_overflow",
    "__builtin_mul_overflow_p",
    "__builtin_nan",
    "__builtin_nanf",
    "__builtin_object_size",
    "__builtin_offsetof",
    "__builtin_parity",
    "__builtin_parityg",
    "__builtin_parityl",
    "__builtin_parityll",
    "__builtin_popcount",
    "__builtin_popcountg",
    "__builtin_popcountl",
    "__builtin_popcountll",
    "__builtin_prefetch",
    "__builtin_preserve_access_index",
    "__builtin_return_address",
    "__builtin_rotateleft32",
    "__builtin_shuffle",
    "__builtin_shufflevector",
    "__builtin_speculation_safe_value",
    "__builtin_stdc_bit_ceil",
    "__builtin_stdc_bit_floor",
    "__builtin_stdc_bit_width",
    "__builtin_stdc_count_ones",
    "__builtin_stdc_count_zeros",
    "__builtin_stdc_first_leading_one",
    "__builtin_stdc_first_leading_zero",
    "__builtin_stdc_first_trailing_one",
    "__builtin_stdc_first_trailing_zero",
    "__builtin_stdc_has_single_bit",
    "__builtin_stdc_leading_ones",
    "__builtin_stdc_leading_zeros",
    "__builtin_stdc_trailing_ones",
    "__builtin_stdc_trailing_zeros",
    "__builtin_strcmp",
    "__builtin_strcpy",
    "__builtin_strlen",
    "__builtin_strncmp",
    "__builtin_sub_overflow",
    "__builtin_sub_overflow_p",
    "__builtin_tgmath",
    "__builtin_trap",
    "__builtin_types_compatible_p",
    "__builtin_unreachable",
    "__builtin_va_arg",
    "__builtin_va_arg_pack",
    "__builtin_va_copy",
    "__builtin_va_end",
    "__builtin_va_list",
    "__builtin_va_start",
    "__builtin_assoc_barrier",
    "__builtin_bit_cast",
    "__builtin_operator_new",
    "__builtin_ia32_pause",
    "__builtin_ia32_rdtsc",
    "__builtin_ia32_lfence",
    "__builtin_ia32_mfence",
    "__builtin_ia32_sfence",
    "__builtin_ia32_crc32di",
    "__builtin_ia32_crc32si",
    "__builtin_ia32_xgetbv",
    "__builtin_ia32_rdrand64_step",
    "__builtin_ia32_rdseed_di_step",
    "__builtin_elementwise_abs",
    "__builtin_reduce_add",
    "__builtin_memcpy_inline",
    "__builtin_dump_struct",
    "__builtin_nondeterministic_value",
    "__builtin_assume",
    "__builtin_allow_runtime_check",
    "__builtin_os_log_format",
    "__builtin_align_up",
    "__builtin_align_down",
    "__builtin_is_aligned",
    "__builtin_wrapping_add",
    "__atomic_load",
    "__atomic_load_n",
    "__atomic_store",
    "__atomic_store_n",
    "__atomic_exchange",
    "__atomic_exchange_n",
    "__atomic_compare_exchange",
    "__atomic_compare_exchange_n",
    "__atomic_add_fetch",
    "__atomic_sub_fetch",
    "__atomic_and_fetch",
    "__atomic_or_fetch",
    "__atomic_xor_fetch",
    "__atomic_nand_fetch",
    "__atomic_fetch_add",
    "__atomic_fetch_sub",
    "__atomic_fetch_and",
    "__atomic_fetch_or",
    "__atomic_fetch_xor",
    "__atomic_fetch_nand",
    "__atomic_test_and_set",
    "__atomic_clear",
    "__atomic_thread_fence",
    "__atomic_signal_fence",
    "__atomic_always_lock_free",
    "__atomic_is_lock_free",
    "__sync_synchronize",
    "__sync_fetch_and_add",
    "__sync_fetch_and_sub",
    "__sync_fetch_and_or",
    "__sync_fetch_and_and",
    "__sync_fetch_and_xor",
    "__sync_fetch_and_nand",
    "__sync_add_and_fetch",
    "__sync_sub_and_fetch",
    "__sync_or_and_fetch",
    "__sync_and_and_fetch",
    "__sync_xor_and_fetch",
    "__sync_nand_and_fetch",
    "__sync_bool_compare_and_swap",
    "__sync_val_compare_and_swap",
    "__sync_lock_test_and_set",
    "__sync_lock_release",
    "__c11_atomic_load",
    "__builtin_amdgcn_s_barrier",
    "abort",
    "abs",
    "alloca",
    "calloc",
    "exit",
    "fabs",
    "free",
    "malloc",
    "memcmp",
    "memcpy",
    "memmove",
    "memset",
    "printf",
    "puts",
    "realloc",
    "snprintf",
    "sprintf",
    "strcat",
    "strchr",
    "strcmp",
    "strcpy",
    "strlen",
    "strncmp",
    "strncpy",
    "strrchr",
    "strstr",
    "unreachable",
    "__builtin_isgreater",
    "__builtin_isless",
    "__builtin_fpclassify",
    "__builtin_signbit",
    "__builtin_copysign",
    "__builtin_fabs",
    "__builtin_sqrt",
    "__builtin_floor",
    "__builtin_ceil",
    "__builtin_round",
    "__builtin_trunc",
    "__builtin_fmax",
    "__builtin_fmin",
    "__builtin_sin",
    "__builtin_cos",
    "__builtin_exp",
    "__builtin_log",
    "__builtin_pow",
    "__builtin_setjmp",
    "__builtin_longjmp",
    "__builtin_apply",
    "__builtin_return",
    "__builtin_eh_return",
    "__builtin_unwind_init",
    "__builtin_dwarf_cfa",
    "__builtin_aggregate_incoming_address",
    "__builtin_next_arg",
    "__builtin_saveregs",
    "__builtin_stack_address",
    "__builtin_thread_pointer",
    "__builtin_set_thread_pointer",
    "__builtin_trap",
    "__builtin_bitreverse8",
    "__builtin_bitreverse16",
    "__builtin_bitreverse64",
    "__builtin_rotateright64",
    "__builtin_addc",
    "__builtin_subc",
    "__builtin_elementwise_max",
    "__builtin_ia32_readeflags_u64",
    "__builtin_ia32_writeeflags_u64",
    "__builtin_ia32_movnti",
    "__builtin_ia32_clflush",
    "__builtin_ia32_wbinvd",
    "__builtin_ia32_rdpid",
    "__builtin_ia32_rdpmc",
    "__builtin_ia32_xsave",
    "__builtin_ia32_xrstor",
    "__builtin_ia32_fxsave",
    "__builtin_ia32_fxrstor",
];

/// Functions of the C library, asked about as they are and with `__builtin_` in front.
const LIBRARY: &[&str] = &[
    "isalnum",
    "isalpha",
    "isascii",
    "isblank",
    "iscntrl",
    "isdigit",
    "isgraph",
    "islower",
    "isprint",
    "ispunct",
    "isspace",
    "isupper",
    "isxdigit",
    "tolower",
    "toupper",
    "toascii",
    "iswalnum",
    "iswalpha",
    "iswdigit",
    "iswspace",
    "iswupper",
    "iswlower",
    "towlower",
    "towupper",
    "memchr",
    "memcmp",
    "memcpy",
    "memmove",
    "mempcpy",
    "memset",
    "bcmp",
    "bcopy",
    "bzero",
    "index",
    "rindex",
    "stpcpy",
    "stpncpy",
    "strcasecmp",
    "strcat",
    "strchr",
    "strcmp",
    "strcpy",
    "strcspn",
    "strdup",
    "strndup",
    "strlen",
    "strncasecmp",
    "strncat",
    "strncmp",
    "strncpy",
    "strnlen",
    "strpbrk",
    "strrchr",
    "strspn",
    "strstr",
    "strfmon",
    "strftime",
    "abort",
    "abs",
    "labs",
    "llabs",
    "imaxabs",
    "uabs",
    "ulabs",
    "ullabs",
    "uimaxabs",
    "calloc",
    "exit",
    "_exit",
    "_Exit",
    "free",
    "malloc",
    "realloc",
    "aligned_alloc",
    "posix_memalign",
    "alloca",
    "atoi",
    "atol",
    "atoll",
    "strtol",
    "strtoul",
    "qsort",
    "printf",
    "fprintf",
    "sprintf",
    "snprintf",
    "vprintf",
    "vfprintf",
    "vsprintf",
    "vsnprintf",
    "scanf",
    "fscanf",
    "sscanf",
    "vscanf",
    "vfscanf",
    "vsscanf",
    "puts",
    "fputs",
    "putchar",
    "fputc",
    "putc",
    "fwrite",
    "printf_unlocked",
    "fprintf_unlocked",
    "fputs_unlocked",
    "putchar_unlocked",
    "fputc_unlocked",
    "putc_unlocked",
    "fwrite_unlocked",
    "puts_unlocked",
    "acos",
    "acosf",
    "acosl",
    "acosh",
    "acoshf",
    "acoshl",
    "asin",
    "asinf",
    "asinl",
    "asinh",
    "asinhf",
    "asinhl",
    "atan",
    "atanf",
    "atanl",
    "atan2",
    "atan2f",
    "atan2l",
    "atanh",
    "atanhf",
    "atanhl",
    "cbrt",
    "cbrtf",
    "cbrtl",
    "ceil",
    "ceilf",
    "ceill",
    "copysign",
    "copysignf",
    "copysignl",
    "cos",
    "cosf",
    "cosl",
    "cosh",
    "coshf",
    "coshl",
    "erf",
    "erff",
    "erfl",
    "erfc",
    "erfcf",
    "erfcl",
    "exp",
    "expf",
    "expl",
    "exp2",
    "exp2f",
    "exp2l",
    "expm1",
    "expm1f",
    "expm1l",
    "fabs",
    "fabsf",
    "fabsl",
    "fdim",
    "fdimf",
    "fdiml",
    "floor",
    "floorf",
    "floorl",
    "fma",
    "fmaf",
    "fmal",
    "fmax",
    "fmaxf",
    "fmaxl",
    "fmin",
    "fminf",
    "fminl",
    "fmod",
    "fmodf",
    "fmodl",
    "frexp",
    "frexpf",
    "frexpl",
    "hypot",
    "hypotf",
    "hypotl",
    "ilogb",
    "ilogbf",
    "ilogbl",
    "ldexp",
    "ldexpf",
    "ldexpl",
    "lgamma",
    "lgammaf",
    "lgammal",
    "llrint",
    "llrintf",
    "llrintl",
    "llround",
    "llroundf",
    "llroundl",
    "log",
    "logf",
    "logl",
    "log10",
    "log10f",
    "log10l",
    "log1p",
    "log1pf",
    "log1pl",
    "log2",
    "log2f",
    "log2l",
    "logb",
    "logbf",
    "logbl",
    "lrint",
    "lrintf",
    "lrintl",
    "lround",
    "lroundf",
    "lroundl",
    "modf",
    "modff",
    "modfl",
    "nan",
    "nanf",
    "nanl",
    "nans",
    "nansf",
    "nansl",
    "nearbyint",
    "nearbyintf",
    "nearbyintl",
    "nextafter",
    "nextafterf",
    "nextafterl",
    "nexttoward",
    "nexttowardf",
    "nexttowardl",
    "pow",
    "powf",
    "powl",
    "remainder",
    "remainderf",
    "remainderl",
    "remquo",
    "remquof",
    "remquol",
    "rint",
    "rintf",
    "rintl",
    "round",
    "roundf",
    "roundl",
    "roundeven",
    "roundevenf",
    "roundevenl",
    "scalbln",
    "scalblnf",
    "scalblnl",
    "scalbn",
    "scalbnf",
    "scalbnl",
    "signbit",
    "signbitf",
    "signbitl",
    "sin",
    "sinf",
    "sinl",
    "sincos",
    "sincosf",
    "sincosl",
    "sinh",
    "sinhf",
    "sinhl",
    "sqrt",
    "sqrtf",
    "sqrtl",
    "tan",
    "tanf",
    "tanl",
    "tanh",
    "tanhf",
    "tanhl",
    "tgamma",
    "tgammaf",
    "tgammal",
    "trunc",
    "truncf",
    "truncl",
    "huge_val",
    "huge_valf",
    "huge_vall",
    "inf",
    "inff",
    "infl",
    "isinf",
    "isinff",
    "isinfl",
    "isnan",
    "isnanf",
    "isnanl",
    "isfinite",
    "isnormal",
    "isgreater",
    "isgreaterequal",
    "isless",
    "islessequal",
    "islessgreater",
    "isunordered",
    "iseqsig",
    "fpclassify",
    "cabs",
    "cabsf",
    "cabsl",
    "carg",
    "cargf",
    "cargl",
    "cimag",
    "cimagf",
    "cimagl",
    "conj",
    "conjf",
    "conjl",
    "creal",
    "crealf",
    "creall",
    "cexp",
    "clog",
    "cpow",
    "csqrt",
    "setjmp",
    "longjmp",
    "sigsetjmp",
    "siglongjmp",
    "va_start",
    "va_end",
    "va_copy",
    "va_arg",
    "unreachable",
    "memcpy_chk",
    "memmove_chk",
    "memset_chk",
    "strcpy_chk",
    "strcat_chk",
    "snprintf_chk",
    "sprintf_chk",
    "object_size",
    "__memcpy_chk",
    "__memset_chk",
    "__strcpy_chk",
    "__sprintf_chk",
    "__snprintf_chk",
    "__vsprintf_chk",
    "__vsnprintf_chk",
    "__printf_chk",
    "__fprintf_chk",
    "gettext",
    "dgettext",
    "dcgettext",
    "execl",
    "execlp",
    "execle",
    "execv",
    "execvp",
    "execve",
    "fork",
    "ffs",
    "ffsl",
    "ffsll",
    "clz",
    "ctz",
    "popcount",
    "parity",
    "bswap16",
    "bswap32",
    "bswap64",
];

/// Names asked about with `__has_feature` and `__has_extension`.
const FEATURES: &[&str] = &[
    "address_sanitizer",
    "attribute_deprecated_with_message",
    "attribute_unavailable_with_message",
    "c_alignas",
    "c_alignof",
    "c_atomic",
    "c_generic_selections",
    "c_generic_selection_with_controlling_type",
    "c_static_assert",
    "c_thread_local",
    "cxx_binary_literals",
    "cxx_constexpr",
    "dataflow_sanitizer",
    "enumerator_attributes",
    "hwaddress_sanitizer",
    "kernel_address_sanitizer",
    "kernel_hwaddress_sanitizer",
    "leak_sanitizer",
    "memory_sanitizer",
    "modules",
    "objc_arc",
    "safe_stack",
    "thread_sanitizer",
    "tls",
    "type_sanitizer",
    "undefined_behavior_sanitizer",
    "gnu_asm_goto_with_outputs",
    "gnu_asm_goto_with_outputs_full",
    "cfi_sanitizer",
    "shadow_call_stack",
    "nullability",
    "ptrauth_intrinsics",
    "realtime_sanitizer",
    "numerical_stability_sanitizer",
    "c_fixed_enum",
    "overloadable_unmarked",
    "statement_attributes_with_gnu_syntax",
];
