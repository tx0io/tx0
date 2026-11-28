use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, EQ_EQ};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{operator, unparen};

/// `runtime.GOOS == "macos"`: the operating system of macOS is called `darwin` in Go, so
/// this comparison is never true and the branch never runs. The same goes for `"win32"`
/// or `"x86_64"` as an architecture.
///
/// Reported is a comparison of `runtime.GOOS` or `runtime.GOARCH` with a constant string
/// that is not one of the values Go knows for it.
pub(crate) struct UnknownGoosValue(RuleInfo);

impl UnknownGoosValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "unknown-goos-value",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`runtime.GOOS` or `runtime.GOARCH` is compared with a value it never has",
        ))
    }
}

impl Default for UnknownGoosValue {
    fn default() -> Self {
        Self::new()
    }
}

const GOOS: [&[u8]; 18] = [
    b"aix",
    b"android",
    b"darwin",
    b"dragonfly",
    b"freebsd",
    b"hurd",
    b"illumos",
    b"ios",
    b"js",
    b"linux",
    b"nacl",
    b"netbsd",
    b"openbsd",
    b"plan9",
    b"solaris",
    b"wasip1",
    b"windows",
    b"zos",
];

const GOARCH: [&[u8]; 26] = [
    b"386",
    b"amd64",
    b"amd64p32",
    b"arm",
    b"armbe",
    b"arm64",
    b"arm64be",
    b"loong64",
    b"mips",
    b"mipsle",
    b"mips64",
    b"mips64le",
    b"mips64p32",
    b"mips64p32le",
    b"ppc",
    b"ppc64",
    b"ppc64le",
    b"riscv",
    b"riscv64",
    b"s390",
    b"s390x",
    b"sparc",
    b"sparc64",
    b"wasm",
    b"sw64",
    b"loong32",
];

impl Rule for UnknownGoosValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"runtime") || !cx.text().contains("runtime.GO") {
            return;
        }
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !matches!(operator(expr), Some(op) if op == EQ_EQ || op == BANG_EQ) {
                continue;
            }
            let mut operands = expr.children();
            let (Some(a), Some(b)) = (operands.next(), operands.next()) else { continue };
            for (var, value) in [(a, b), (b, a)] {
                let known: &[&[u8]] = match scopes.imported(unparen(var)) {
                    Some((b"runtime", b"GOOS")) => &GOOS,
                    Some((b"runtime", b"GOARCH")) => &GOARCH,
                    _ => continue,
                };
                let Some(text) = scopes.constant_string(value) else { continue };
                if !known.contains(&text.as_slice()) {
                    cx.report(
                        value,
                        format!("`{}` is never `{}`", cx.text_of(var), String::from_utf8_lossy(&text)),
                    )
                    .emit();
                }
            }
        }
    }
}
