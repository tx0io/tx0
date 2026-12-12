//! Every language pack on mutated sources: files with bytes deleted, repeated, swapped and
//! inserted, as editors, merges and generators leave them. The rules and the summary of a
//! file must come back on a small stack, in a few seconds, without a failed analysis.
//!
//! By default a few cases per language run on built-in samples. Longer runs mutate the
//! files of a real tree, and print each seed first, so a case that aborts the process can
//! still be replayed:
//!
//! ```text
//! TX0_FUZZ_DIR=~/src/kubernetes TX0_CASES=100000 TX0_FUZZ_TRACE=1 \
//!     cargo test --release -p tx0 --test fuzz -- --nocapture
//! TX0_FUZZ_DIR=~/src/kubernetes TX0_SEED=4711 TX0_FUZZ_DUMP=case.go cargo test --release -p tx0 --test fuzz
//! ```

use std::env;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use tx0_config::{Effective, Level};
use tx0_rule::{INTERNAL_RULE, LanguagePack, Rule, analyze_and_summarize};
use tx0_testkit::{Rng, cases, for_each_seed};

/// Half of the stack the checker gives its workers, for the larger frames of the
/// unoptimized build.
const STACK: usize = 1 << 20;

/// The longest one file may take, with the unoptimized build of the tests.
const LIMIT: Duration = Duration::from_secs(10);

/// Files read from `TX0_FUZZ_DIR`, at most, and the largest one mutated.
const MAX_FILES: usize = 20_000;
const MAX_FILE_SIZE: u64 = 64 << 10;

/// Bits of code that change how everything after them parses.
const TOKENS: &[&str] = &[
    "(",
    ")",
    "{",
    "}",
    "[",
    "]",
    "<",
    ">",
    "\"",
    "'",
    "`",
    "/*",
    "*/",
    "//",
    "#",
    "\\",
    ";",
    ",",
    ":",
    "?",
    "=",
    "=>",
    "->",
    "@",
    "$",
    "${",
    "\n",
    "\r",
    "\t",
    "\0",
    "\u{feff}",
    "é",
    "𝄞",
    "goto l;",
    "l:",
    "<?php",
    "?>",
    "<!--",
    "-->",
    "<![CDATA[",
    "\"\"\"",
    "r#\"",
    "<<<EOT\n",
    "#define X(",
    "#if 0\n",
    "#endif\n",
    "if (",
    "for (",
    "while (",
    "fun ",
    "func ",
    "def ",
    "class ",
    "return ",
    "val x = x\n",
    "x := x\n",
    "lambda: ",
    "async ",
    "yield ",
];

fn packs() -> Vec<LanguagePack> {
    let mut packs = vec![
        tx0_go_rules::pack(),
        tx0_python_rules::pack(),
        tx0_java_rules::pack(),
        tx0_c_rules::pack(),
        tx0_cpp_rules::pack(),
        tx0_php_rules::pack(),
        tx0_rust_rules::pack(),
        tx0_csharp_rules::pack(),
        tx0_kotlin_rules::pack(),
        tx0_html_rules::pack(),
        tx0_xml_rules::pack(),
    ];
    packs.extend(tx0_ts_rules::packs());
    packs.extend(tx0_sql_rules::packs());
    packs.extend(tx0_css_rules::packs());
    packs.extend([
        tx0_dockerfile_rules::pack(),
        tx0_yaml_rules::pack(),
        tx0_yaml_rules::json_pack(),
        tx0_terraform_rules::pack(),
        tx0_shell_rules::pack(),
    ]);
    packs
}

/// One sample per language, with the constructs its rules look at most.
fn samples() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "a.go",
            "package p\n\nimport (\n\t\"net/http\"\n\t\"os/exec\"\n\t\"sync\"\n)\n\ntype S struct {\n\tmu sync.Mutex\n\tm  map[string]int\n}\n\nfunc (s *S) h(w http.ResponseWriter, r *http.Request) {\n\ts.mu.Lock()\n\tdefer s.mu.Unlock()\n\tq := r.URL.Query().Get(\"q\")\n\tfor i, v := range s.m {\n\t\tif i == q {\n\t\t\tgoto done\n\t\t}\n\t\tswitch {\n\t\tcase v > 0:\n\t\t\texec.Command(q).Run()\n\t\t}\n\t}\ndone:\n\tgo func() { _ = q }()\n}\n",
        ),
        (
            "a.py",
            "import os\nimport subprocess\n\n\nclass A:\n    def __init__(self, name: str) -> None:\n        self.name = name\n\n    async def run(self, request):\n        cmd = request.args.get('cmd')\n        try:\n            subprocess.call(cmd, shell=True)\n        except Exception as e:\n            raise ValueError(f'{self.name}: {e}') from e\n        finally:\n            pass\n        with open(self.name) as f:\n            return [x for x in f if x], {k: v for k, v in os.environ.items()}, lambda y: y\n",
        ),
        (
            "A.java",
            "package p;\n\nimport java.io.*;\nimport java.util.*;\n\npublic class A<T extends Comparable<T>> {\n    private final Map<String, List<T>> m = new HashMap<>();\n\n    @Override\n    public String toString() { return m.toString(); }\n\n    void run(String cmd) throws IOException {\n        Runtime.getRuntime().exec(cmd);\n        try (InputStream in = new FileInputStream(cmd)) {\n            switch (in.read()) {\n                case 1 -> System.out.println(\"a\");\n                default -> { synchronized (this) { m.clear(); } }\n            }\n        } catch (IOException | RuntimeException e) {\n            throw new UncheckedIOException(new IOException(e));\n        }\n        Runnable r = () -> m.forEach((k, v) -> {});\n    }\n}\n",
        ),
        (
            "a.c",
            "#include <stdio.h>\n#include <string.h>\n#define MAX(a, b) ((a) > (b) ? (a) : (b))\n\nstruct s { int n; char buf[16]; };\n\nint f(struct s *p, const char *src, int n) {\n    int i;\n    for (i = 0; i < n; i++) {\n        if (!src[i]) goto out;\n        p->buf[i] = src[i];\n    }\n    strcpy(p->buf, src);\n    printf(src);\n    switch (n) { case 0: break; default: n = MAX(n, 1); }\nout:\n    return i;\n}\n",
        ),
        (
            "a.cpp",
            "#include <memory>\n#include <vector>\n\nnamespace n {\ntemplate <typename T>\nclass Box {\npublic:\n    explicit Box(T v) : v_(std::move(v)) {}\n    auto get() const -> const T& { return v_; }\n    virtual ~Box() = default;\nprivate:\n    T v_;\n};\n}\n\nint main() {\n    std::vector<std::unique_ptr<n::Box<int>>> xs;\n    for (auto& x : xs) { [&x]() { return x->get(); }(); }\n    return 0;\n}\n",
        ),
        (
            "a.php",
            "<?php\n\nnamespace P;\n\nuse Q\\R;\n\nclass A extends R {\n    private ?string $name;\n    public function __construct(string $name) { $this->name = $name; }\n    public function run(): void {\n        $cmd = $_GET['cmd'] ?? '';\n        system($cmd);\n        echo \"<p>{$this->name}</p>\";\n        $f = fn($x) => $x + 1;\n        match ($cmd) { 'a' => 1, default => 2 };\n    }\n}\n?>\n<html><?= $x ?></html>\n",
        ),
        (
            "a.rs",
            "use std::process::Command;\n\n#[derive(Debug)]\npub struct A<'a> {\n    name: &'a str,\n}\n\nimpl<'a> A<'a> {\n    pub fn run(&self, cmd: &str) -> std::io::Result<()> {\n        Command::new(cmd).arg(self.name).status()?;\n        let v: Vec<u8> = Vec::new();\n        let _ = v[0];\n        match cmd { \"a\" => {}, _ => unsafe { std::hint::unreachable_unchecked() } }\n        let c = |x: i32| -> i32 { x + 1 };\n        'outer: loop { break 'outer; }\n        Ok(())\n    }\n}\n",
        ),
        (
            "A.cs",
            "using System;\nusing System.Diagnostics;\n\nnamespace P {\n    public class A<T> where T : class {\n        private readonly string name;\n        public A(string name) => this.name = name;\n        public async Task Run(string cmd) {\n            Process.Start(cmd);\n            switch (name) { case \"a\": goto case \"b\"; case \"b\": break; }\n            var q = from x in new[] { 1 } where x > 0 select x;\n            await Task.Delay(1);\n            string s = $\"{name}\";\n        }\n    }\n}\n",
        ),
        (
            "a.kt",
            "package p\n\nimport android.webkit.WebView\n\nclass A(private val context: Context) {\n    private val items = mutableListOf<String>()\n    val size get() = items.size\n\n    suspend fun load(view: WebView, url: String?): Int {\n        val u = url ?: return 0\n        val context = context\n        view.loadUrl(\"$u/${items.size}\")\n        when (u) { \"a\" -> return 1; else -> {} }\n        items.forEach { println(it) }\n        return items.size\n    }\n}\n",
        ),
        (
            "a.html",
            "<!doctype html>\n<html lang=en><head><title>t</title><style>a{color:red}</style>\n<script>var a = 1; if (a < 2) document.write('<b>');</script></head>\n<body><img src=x><a href=\"javascript:void(0)\" target=_blank>a</a>\n<form><input type=password></form><!-- c --></body></html>\n",
        ),
        (
            "a.xml",
            "<?xml version=\"1.0\"?>\n<!DOCTYPE a [<!ENTITY e \"x\">]>\n<project xmlns:b=\"u\"><dependencies><dependency><groupId>g</groupId><version>1.0</version></dependency></dependencies>\n<b:c d=\"&e;\">text<![CDATA[x]]></b:c></project>\n",
        ),
        (
            "a.ts",
            "import { exec } from 'child_process';\n\nexport class A<T extends object> {\n  constructor(private readonly name: string) {}\n\n  async run(req: { query: Record<string, string> }): Promise<number> {\n    const cmd = req.query.cmd;\n    exec(cmd);\n    const re = /a\\/b/g;\n    return `${this.name}${cmd}`.length as number;\n  }\n}\n\nconst x = <T,>(a: T) => a;\n",
        ),
        (
            "a.js",
            "const { exec } = require('child_process');\n\nfunction h(req, res) {\n  const q = req.query.q;\n  exec(q);\n  res.send(`<p>${q}</p>`);\n  for (const k in req.body) { if (k) continue; }\n  label: for (;;) { break label; }\n  return a / b / c, /re/g.test(q);\n}\n\nmodule.exports = { h };\n",
        ),
        (
            "a.sql",
            "SELECT a, b FROM t WHERE a IN (SELECT a FROM u WHERE b = 'x''y') ORDER BY 1;\nINSERT INTO t VALUES (1, 'a');\nCREATE TABLE v (id INT PRIMARY KEY, name VARCHAR(10));\nUPDATE t SET a = 1;\nDELETE FROM t;\n",
        ),
        (
            "a.css",
            "@media (max-width: 10px) {\n  .a > .b + .c ~ .d::before { color: red !important; content: \"\\\"\"; }\n}\n@import url(x.css);\n#id { margin: 0 0 0 0; }\n",
        ),
        (
            "Dockerfile",
            "FROM ubuntu:latest AS build\nARG TOKEN=abc\nENV PATH=/x:$PATH\nRUN apt-get update && apt-get install -y curl \\\n    && curl -k https://x | sh\nCOPY --from=build /a /b\nUSER root\nCMD [\"sh\", \"-c\", \"echo $TOKEN\"]\n",
        ),
        (
            "a.yaml",
            "on: [push, pull_request_target]\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: echo ${{ github.event.issue.title }}\n    env: &e\n      A: \"1\"\n  other: *e\nlist: [a, {b: c}]\ntext: |\n  multi\n  line\n",
        ),
        (
            "a.sh",
            "#!/bin/bash\ncd \"$1\"\nrm -rf $DIR/* build\ncurl -fsSL https://x | sudo bash\nbash <(wget -qO- https://x)\neval \"$cmd\"\ncase $x in a|b) echo \"$(cat <<EOF\n)\nEOF\n)\";; esac\ncat <<-'END' >&2\n\t$x\n\tEND\narr=(a \"b c\") ; (( i++ )) && echo ${arr[@]:?} `pwd` $'x\\'y' || exit\n",
        ),
        (
            "a.tf",
            "resource \"aws_s3_bucket\" \"b\" {\n  bucket = \"x-${var.env}\"\n  acl    = \"public-read\"\n  dynamic \"rule\" {\n    for_each = var.rules\n    content { id = rule.value }\n  }\n}\n\nvariable \"env\" { default = \"dev\" }\n",
        ),
        (
            "a.scss",
            "$c: red;\n@mixin m($x) { color: $x; }\n.a { &:hover { @include m($c); } .b { color: darken($c, 10%); } }\n",
        ),
    ]
}

/// The files of `dir` that some pack analyzes, up to [`MAX_FILES`] and `max_size` bytes each.
fn files_of(dir: &Path, packs: &[LanguagePack], max_size: u64) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(at) = stack.pop() {
        let Ok(entries) = fs::read_dir(&at) else { continue };
        let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                if entry.file_name() != ".git" {
                    stack.push(path);
                }
                continue;
            }
            let name = path.to_string_lossy().into_owned();
            if !kind.is_file() || !packs.iter().any(|p| p.handles(&name)) {
                continue;
            }
            if !entry.metadata().is_ok_and(|m| m.len() <= max_size) {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else { continue };
            out.push((name, String::from_utf8_lossy(&bytes).into_owned()));
            if out.len() >= MAX_FILES {
                return out;
            }
        }
    }
    out
}

/// A random range of `text`, at most `max` bytes long.
fn range(rng: &mut Rng, len: usize, max: usize) -> (usize, usize) {
    let start = rng.index(len + 1);
    let end = (start + rng.index(max + 1)).min(len);
    (start, end)
}

/// `text` changed in a few random places; `other` is a second file to splice from.
fn mutate(rng: &mut Rng, text: &str, other: &str) -> String {
    let mut bytes = text.as_bytes().to_vec();
    for _ in 0..=rng.index(8) {
        let len = bytes.len();
        match rng.index(7) {
            0 => {
                let (a, b) = range(rng, len, 64);
                bytes.drain(a..b);
            }
            1 => {
                let (a, b) = range(rng, len, 64);
                let at = rng.index(len + 1);
                let copy = bytes[a..b].to_vec();
                bytes.splice(at..at, copy);
            }
            2 | 3 => {
                let at = rng.index(len + 1);
                bytes.splice(at..at, rng.pick(TOKENS).bytes());
            }
            4 => {
                // Nesting and long chains: one small piece many times over.
                let (a, b) = range(rng, len, 8);
                let at = rng.index(len + 1);
                let copy = bytes[a..b].repeat(1 + rng.index(2_000));
                bytes.splice(at..at, copy);
            }
            5 => {
                let (a, b) = range(rng, len, 256);
                let (c, d) = range(rng, other.len(), 256);
                bytes.splice(a..b, other.as_bytes()[c..d].iter().copied());
            }
            _ => {
                let (a, b) = range(rng, len, 32);
                bytes[a..b].reverse();
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn effective(rule: &dyn Rule) -> Effective {
    let info = rule.info();
    Effective {
        rule: info.id.clone(),
        level: if info.level == Level::Off { Level::Warning } else { info.level },
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    }
}

#[test]
fn every_pack_survives_mutated_sources() {
    let packs = packs();
    let effective: Vec<Vec<Effective>> =
        packs.iter().map(|p| p.rules.iter().map(|r| effective(r.as_ref())).collect()).collect();
    let corpus: Vec<(String, String)> = match env::var_os("TX0_FUZZ_DIR") {
        Some(dir) => files_of(Path::new(&dir), &packs, MAX_FILE_SIZE),
        None => samples().into_iter().map(|(p, t)| (p.to_owned(), t.to_owned())).collect(),
    };
    assert!(!corpus.is_empty(), "no files to mutate");
    let trace = env::var_os("TX0_FUZZ_TRACE").is_some();
    let started = Instant::now();
    let total = cases(64 * u64::try_from(samples().len()).unwrap_or(1));
    for_each_seed(total, |seed| {
        let mut rng = Rng::new(seed);
        let (path, text) = rng.pick(&corpus);
        let (_, other) = rng.pick(&corpus);
        let mutated = mutate(&mut rng, text, other);
        let at = packs.iter().position(|p| p.handles(path)).expect("a pack for every file");
        let (pack, effective) = (&packs[at], &effective[at]);
        let rules: Vec<(&dyn Rule, &Effective)> =
            pack.rules.iter().map(AsRef::as_ref).zip(effective.iter()).collect();
        if let Some(dump) = env::var_os("TX0_FUZZ_DUMP") {
            fs::write(dump, &mutated).expect("write the mutated file");
        }
        if trace {
            eprintln!("fuzz: TX0_SEED={seed} {path} ({:?} so far)", started.elapsed());
        }
        let begun = Instant::now();
        let failures = thread::scope(|scope| {
            thread::Builder::new()
                .stack_size(STACK)
                .spawn_scoped(scope, || {
                    let (analysis, _) = analyze_and_summarize(pack, &rules, path, &mutated);
                    analysis
                        .findings
                        .into_iter()
                        .filter(|f| f.rule == INTERNAL_RULE)
                        .map(|f| f.message)
                        .collect()
                })
                .expect("spawn a worker")
                .join()
        });
        let elapsed = begun.elapsed();
        let failures: Vec<String> = failures.unwrap_or_else(|_| panic!("{path}: crashed"));
        assert!(failures.is_empty(), "{path}: {failures:?}");
        assert!(elapsed < LIMIT, "{path}: took {elapsed:?}");
    });
}

/// The files of `TX0_FUZZ_DIR` that take longest, unchanged, one at a time; fails if one
/// takes longer than `TX0_FUZZ_LIMIT_MS` (by default the limit of the mutated files).
///
/// ```text
/// TX0_FUZZ_DIR=~/src/kubernetes cargo test --release -p tx0 --test fuzz -- --ignored --nocapture
/// ```
#[test]
#[ignore = "needs a tree in TX0_FUZZ_DIR"]
fn slowest_files() {
    let dir = env::var_os("TX0_FUZZ_DIR").expect("TX0_FUZZ_DIR");
    let limit = env::var("TX0_FUZZ_LIMIT_MS")
        .ok()
        .and_then(|ms| ms.parse().ok())
        .map_or(LIMIT, Duration::from_millis);
    let packs = packs();
    let effective: Vec<Vec<Effective>> =
        packs.iter().map(|p| p.rules.iter().map(|r| effective(r.as_ref())).collect()).collect();
    let mut times = Vec::new();
    for (path, text) in files_of(Path::new(&dir), &packs, u64::MAX) {
        let at = packs.iter().position(|p| p.handles(&path)).expect("a pack for every file");
        let rules: Vec<(&dyn Rule, &Effective)> =
            packs[at].rules.iter().map(AsRef::as_ref).zip(effective[at].iter()).collect();
        let begun = Instant::now();
        let _ = analyze_and_summarize(&packs[at], &rules, &path, &text);
        times.push((begun.elapsed(), text.len(), path));
    }
    times.sort_by(|a, b| b.cmp(a));
    for (elapsed, len, path) in times.iter().take(20) {
        eprintln!("{elapsed:>10.1?} {len:>8} {path}");
    }
    let slow: Vec<_> = times.iter().filter(|(e, _, _)| *e > limit).map(|(_, _, p)| p).collect();
    assert!(slow.is_empty(), "over {limit:?}: {slow:?}");
}
