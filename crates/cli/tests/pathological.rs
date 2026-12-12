//! Every rule pack on inputs that real trees contain now and then: files cut off in the
//! middle, stray bytes, control flow that jumps into loops, declarations that refer to
//! themselves. Each must come back on a small stack, in a few seconds, without a failed
//! analysis, both for the rules of the file and for its summary for the second phase.

use std::fmt::Write as _;
use std::thread;
use std::time::{Duration, Instant};

use tx0_config::{Effective, Level};
use tx0_rule::{INTERNAL_RULE, LanguagePack, Rule, analyze_and_summarize};

/// The stack the rules run on here, half of the one the checker gives its workers, with
/// the larger frames of the unoptimized build.
const STACK: usize = 1 << 20;

/// The longest one file may take, with the unoptimized build of the tests.
const LIMIT: Duration = Duration::from_secs(10);

fn effective(rule: &dyn Rule) -> Effective {
    let info = rule.info();
    Effective {
        rule: info.id.clone(),
        level: if info.level == Level::Off { Level::Warning } else { info.level },
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    }
}

/// Runs every rule of the pack that handles `path` on each text and builds its summary,
/// and fails if one of them does not come back, takes too long or reports a failure.
fn survives(pack: &LanguagePack, path: &str, texts: &[(&str, String)]) {
    assert!(pack.handles(path), "{path}");
    let effective: Vec<Effective> = pack.rules.iter().map(|r| effective(r.as_ref())).collect();
    let rules: Vec<(&dyn Rule, &Effective)> =
        pack.rules.iter().map(AsRef::as_ref).zip(effective.iter()).collect();
    for (name, text) in texts {
        let started = Instant::now();
        let failures = thread::scope(|scope| {
            let worker = thread::Builder::new()
                .stack_size(STACK)
                .spawn_scoped(scope, || {
                    let (analysis, _) = analyze_and_summarize(pack, &rules, path, text);
                    analysis.findings.into_iter().filter(|f| f.rule == INTERNAL_RULE).count()
                })
                .expect("spawn a worker");
            worker.join()
        });
        let elapsed = started.elapsed();
        assert!(failures.is_ok(), "{path}: {name}: crashed");
        assert_eq!(failures.ok(), Some(0), "{path}: {name}: an analysis failed");
        assert!(elapsed < LIMIT, "{path}: {name}: took {elapsed:?}");
    }
}

/// Inputs that are not code of any language, or broken code of every language.
fn garbage(sample: &str) -> Vec<(&'static str, String)> {
    let mut out = vec![
        ("empty", String::new()),
        ("byte order mark", "\u{feff}".to_owned()),
        ("NUL bytes", "\0\0\0\0".to_owned()),
        ("only newlines", "\n".repeat(10_000)),
        ("only carriage returns", "\r".repeat(10_000)),
        ("open brackets", "(".repeat(20_000)),
        ("open braces", "{".repeat(20_000)),
        ("open square brackets", "[".repeat(20_000)),
        ("close brackets", ")}]".repeat(10_000)),
        ("angle brackets", "<".repeat(20_000)),
        ("quotes", "\"".repeat(10_001)),
        ("single quotes", "'".repeat(10_001)),
        ("backticks", "`".repeat(10_001)),
        ("unterminated comment", "/*".to_owned() + &"x".repeat(10_000)),
        ("unterminated string", "x = \"".to_owned() + &"x".repeat(10_000)),
        ("long line", "a".repeat(1 << 20)),
        ("long number", "1".repeat(100_000)),
        ("non-ASCII", "äöü€𝄞\u{202e}\u{200b}".repeat(1_000)),
        ("annotations", "@ ".repeat(20_000) + "class A {}\n"),
        ("annotations with arguments", "@a(".repeat(5_000) + "class A {}\n"),
        ("attributes", "#[".repeat(10_000) + &"[".repeat(10_000)),
        ("punctuation", "!@#$%^&*-+=|\\:;,.?/~".repeat(1_000)),
    ];
    // A real file cut off at every few bytes: what an editor saves halfway, or a file
    // truncated by a full disk.
    let mut cut = 1;
    while cut < sample.len() {
        if sample.is_char_boundary(cut) {
            out.push(("cut off", sample[..cut].to_owned()));
        }
        cut += 7;
    }
    // The same file with its lines in reverse order and with a NUL byte in the middle.
    out.push(("reversed lines", sample.lines().rev().collect::<Vec<_>>().join("\n")));
    let middle = (0..=sample.len() / 2).rev().find(|&i| sample.is_char_boundary(i)).unwrap_or(0);
    out.push(("NUL in the middle", format!("{}\0{}", &sample[..middle], &sample[middle..])));
    out
}

/// `line` at `depth` levels of indentation, one deeper each, then `last`.
fn indented(depth: usize, line: &str, last: &str) -> String {
    let mut out = String::new();
    for i in 0..depth {
        let _ = writeln!(out, "{}{line}", " ".repeat(i));
    }
    let _ = writeln!(out, "{}{last}", " ".repeat(depth));
    out
}

/// A regular expression of groups within each other, as deep as no person writes one.
fn deep_regex() -> String {
    format!("{}a{}", "(".repeat(5_000), ")".repeat(5_000))
}

fn with_garbage(sample: &str, specific: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    let mut texts = garbage(sample);
    texts.push(("sample", sample.to_owned()));
    texts.extend(specific);
    texts
}

#[test]
fn go_rules_survive_pathological_input() {
    let sample = "package p\n\nimport (\n\t\"fmt\"\n\t\"net/http\"\n\t\"os/exec\"\n)\n\nfunc h(w http.ResponseWriter, r *http.Request) {\n\tq := r.URL.Query().Get(\"q\")\n\tfor i, s := range []string{q} {\n\t\tif i > 0 {\n\t\t\tcontinue\n\t\t}\n\t\texec.Command(s).Run()\n\t}\n\tfmt.Fprintf(w, \"%s\", q)\n}\n";
    let specific = vec![
        // From the Go repository's own tests: the iterator of the loop is defined before
        // it, in code the `goto` skips.
        (
            "goto into a range loop",
            "package main\n\nimport \"fmt\"\n\nfunc main() {\n\ti := 42\n\ta := []*int{&i, &i}\n\tx := a[0]\n\tgoto start\n\tz := 1\n\t_ = z\n\tfor _, x = range a {\n\tstart:\n\t\tfmt.Sprint(*x)\n\t}\n}\n".to_owned(),
        ),
        (
            "goto into a counting loop",
            "package p\n\nfunc f(n int) int {\n\ts := 0\n\tgoto inner\n\tfor i := 0; i < n; i++ {\n\tinner:\n\t\ts += i\n\t}\n\treturn s\n}\n".to_owned(),
        ),
        (
            "goto into a select",
            "package p\n\nfunc f(c chan int) {\n\tgoto l\n\tselect {\n\tcase v := <-c:\n\tl:\n\t\tprintln(v)\n\t}\n}\n".to_owned(),
        ),
        // Function literals within each other, as deep as the parser goes.
        ("nested function literals", format!("package p\n\nfunc f() {{\n\tgo {}{}\n}}\n", "func() {\n".repeat(400), "}()\n".repeat(400))),
        ("open function literals", format!("package p\n\nfunc f() {{\n\tgo {}\n}}\n", "func() {\n".repeat(1_500))),
        ("deep regular expression", format!("package p\n\nimport \"regexp\"\n\nvar r = regexp.MustCompile(`{}`)\n", deep_regex())),
        ("labels without statements", "package p\n\nfunc f() {\na:\nb:\nc:\n}\n".to_owned()),
        ("recursive types", "package p\n\ntype T T\ntype U []U\ntype V struct{ V }\n\nfunc f(t T) T { return f(t) }\n".to_owned()),
        // Each constant adds up the next one many times: following them all would take
        // time exponential in their number.
        ("constants built from constants", {
            let mut text = String::from("package p\n\nconst c8 = \"x\"\n");
            for i in (0..8).rev() {
                let terms = vec![format!("c{}", i + 1); 64].join(" + ");
                let _ = writeln!(text, "const c{i} = {terms}");
            }
            text.push_str("\nvar key = []byte(c0)\n\nfunc f(s string) bool {\n\tb := []byte(c0)\n\t_ = b\n\treturn s == c0 || len(s) > 3 && s != c0\n}\n");
            text
        }),
        ("self-referential constants", "package p\n\nconst a = b\nconst b = a\n\nvar x = x\n".to_owned()),
    ];
    survives(&tx0_go_rules::pack(), "a.go", &with_garbage(sample, specific));
}

#[test]
fn kotlin_rules_survive_pathological_input() {
    let sample = "package p\n\nimport android.webkit.WebView\n\nclass A(private val context: Context) {\n    private val items = mutableListOf<String>()\n\n    suspend fun load(view: WebView, url: String?): Int {\n        val u = url ?: return 0\n        view.loadUrl(u)\n        return items.size\n    }\n}\n";
    let specific = vec![
        // A local named like the property it copies.
        (
            "local copies a property of the same name",
            "class A(val context: Any) {\n    val items = listOf(1)\n    fun f() {\n        val context = context\n        val items = items\n        println(context.hashCode() + items.size)\n    }\n}\n".to_owned(),
        ),
        ("properties initialized with each other", "val a = b\nval b = c\nval c = a\nfun f() = a.hashCode()\n".to_owned()),
        ("property initialized with itself", "class A {\n    val x = x\n    fun f() = x!!.hashCode()\n}\n".to_owned()),
        // From expo: an overriding property of an object expression initialized with the
        // parameter of the same name, which resolved to the property itself.
        (
            "overriding property copies a parameter of the same name",
            "class R {\n    fun <I : Serializable, O> register(key: String, contract: Contract<I, O>): Launcher<I, O> {\n        return object : Launcher<I, O>() {\n            override fun launch(input: I) {\n                val code = codes[key] ?: throw IllegalStateException(\"unregistered $contract and $input\")\n                callbacks[key] = Callbacks(contract)\n                onLaunch(code, contract, input)\n            }\n\n            override val contract = contract\n        }\n    }\n}\n".to_owned(),
        ),
        // The same cycles reached from a string template, which hung at tier all.
        ("template of a property initialized with itself", "class A { val x = x; fun g() = \"$x\" }\n".to_owned()),
        ("template of two properties initialized with each other", "class A { val x = y; val y = x; fun g() = \"$x\" }\n".to_owned()),
        ("template of a top-level property initialized with itself", "val x = x\nfun g() = \"$x\"\n".to_owned()),
        (
            "template of an overriding property initialized with a parameter of the same name",
            "fun f(contract: String) = object { override val contract = contract; fun g() = \"with $contract\" }\n".to_owned(),
        ),
        ("nested lambdas", format!("fun f() = {}1{}\n", "run {\n".repeat(400), "}\n".repeat(400))),
        ("nested classes", format!("{}val x = 1{}\n", "class A { ".repeat(600), " }".repeat(600))),
        // From Exposed: a property named like the constructor parameter it copies, read in
        // string templates of the class and of a subclass.
        (
            "property copies a constructor parameter of the same name",
            "abstract class SetOperation(operationName: String, val raw: List<Any>) {\n    init {\n        require(raw.isNotEmpty()) { \"$operationName is empty\" }\n    }\n    open val operationName = operationName\n    fun sql() = raw.joinToString(\" $operationName \")\n}\n\nclass Union(raw: List<Any>) : SetOperation(\"UNION\", raw) {\n    override val operationName = \"UNION ALL\"\n    fun fail(): Nothing = throw IllegalStateException(\"$operationName is unsupported\")\n}\n".to_owned(),
        ),
        ("deep regular expression", format!("val r = Regex(\"{}\")\nval s = \"{}\".toRegex()\n", deep_regex(), deep_regex())),
        ("recursive type alias", "typealias T = List<T>\nfun f(t: T): T = t\n".to_owned()),
    ];
    survives(&tx0_kotlin_rules::pack(), "a.kt", &with_garbage(sample, specific));
}

#[test]
fn c_rules_survive_pathological_input() {
    let sample = "#include <stdio.h>\n#include <string.h>\n\nint f(const char *s, int n) {\n    char buf[16];\n    int i;\n    for (i = 0; i < n; i++) {\n        if (s[i] == 0) break;\n        buf[i] = s[i];\n    }\n    strcpy(buf, s);\n    printf(s);\n    return i;\n}\n";
    let specific = vec![
        (
            "Duff's device",
            "void copy(char *to, char *from, int count) {\n    int n = (count + 7) / 8;\n    switch (count % 8) {\n    case 0: do { *to++ = *from++;\n    case 7: *to++ = *from++;\n    case 6: *to++ = *from++;\n    case 5: *to++ = *from++;\n    case 4: *to++ = *from++;\n    case 3: *to++ = *from++;\n    case 2: *to++ = *from++;\n    case 1: *to++ = *from++;\n            } while (--n > 0);\n    }\n}\n".to_owned(),
        ),
        (
            "goto into a loop",
            "int f(int n) {\n    int s = 0, i = 0;\n    goto inner;\n    for (i = 0; i < n; i++) {\n        int t = i * 2;\n    inner:\n        s += t;\n    }\n    return s;\n}\n".to_owned(),
        ),
        ("unbalanced preprocessor", "#if A\nint f(void) {\n#else\nint g(void) {\n#endif\n    return 0;\n}\n#endif\n#endif\n".to_owned()),
        ("recursive macros", "#define A B\n#define B A\n#define F(x) F(x)\nint f(void) { return A + F(1); }\n".to_owned()),
    ];
    survives(&tx0_c_rules::pack(), "a.c", &with_garbage(sample, specific));
}

#[test]
fn cpp_rules_survive_pathological_input() {
    let sample = "#include <vector>\n\ntemplate <typename T>\nclass Box {\npublic:\n    explicit Box(T v) : v_(v) {}\n    T get() const { return v_; }\nprivate:\n    T v_;\n};\n\nint main() {\n    std::vector<Box<int>> xs;\n    for (auto& x : xs) { (void)x.get(); }\n    return 0;\n}\n";
    let specific = vec![
        ("typedef without a type", "typedef x;\ntypedef ;\nstruct s { typedef y; };\ntypedef".to_owned()),
        ("templates within templates", format!("{}int{} x;\n", "std::vector<".repeat(500), ">".repeat(500))),
        ("goto into a range loop", "int f(int* a, int n) {\n    int s = 0;\n    goto in;\n    for (int x : {1, 2, 3}) {\n    in:\n        s += x;\n    }\n    return s;\n}\n".to_owned()),
    ];
    survives(&tx0_cpp_rules::pack(), "a.cpp", &with_garbage(sample, specific));
}

#[test]
fn java_rules_survive_pathological_input() {
    let sample = "package p;\n\nimport java.io.*;\n\npublic class A {\n    private final String name;\n\n    A(String name) { this.name = name; }\n\n    void run(String cmd) throws IOException {\n        Runtime.getRuntime().exec(cmd);\n        try (InputStream in = new FileInputStream(name)) {\n            in.read();\n        }\n    }\n}\n";
    let specific = vec![
        ("field initialized with itself", "class A {\n    int x = this.x;\n    static int y = A.y;\n    int f() { int x = x; return x; }\n}\n".to_owned()),
        ("deep regular expression", format!("class A {{\n    java.util.regex.Pattern p = java.util.regex.Pattern.compile(\"{}\");\n    boolean m(String s) {{ return s.matches(\"{}\"); }}\n}}\n", deep_regex(), deep_regex())),
        ("labeled loops", "class A {\n    void f() {\n        a: b: c: for (;;) { break a; }\n    }\n}\n".to_owned()),
        ("nested lambdas", format!("class A {{\n    Object f() {{ return {}null; }}\n}}\n", "(Supplier<Object>) () -> ".repeat(400))),
        ("nested anonymous classes", format!("class A {{\n    Object o = {}{};\n}}\n", "new Object() { Object o = ".repeat(300), "null; }".repeat(300))),
        ("nested classes", format!("{}int x;{}\n", "class A { ".repeat(600), " }".repeat(600))),
        ("recursive generics", "class A<T extends A<T>> implements Comparable<A<A<A<T>>>> {}\n".to_owned()),
    ];
    survives(&tx0_java_rules::pack(), "A.java", &with_garbage(sample, specific));
}

#[test]
fn python_rules_survive_pathological_input() {
    let sample = "import os\nimport subprocess\n\n\nclass A:\n    def __init__(self, name):\n        self.name = name\n\n    def run(self, cmd):\n        subprocess.call(cmd, shell=True)\n        with open(self.name) as f:\n            return [line for line in f if line]\n";
    let specific = vec![
        ("nested lambdas", format!("f = {}1\n", "lambda: ".repeat(400))),
        ("nested functions", indented(300, "def f():", "pass")),
        ("nested classes", indented(300, "class A:", "pass")),
        (
            "deep regular expression",
            format!("import re\nr = re.compile(r\"{}\")\nre.match(\"{}\", s)\n", deep_regex(), deep_regex()),
        ),
        ("mixed indentation", "def f():\n\tif x:\n        return 1\n\t  return 2\n".to_owned()),
        (
            "name bound to itself",
            "x = x\nclass A:\n    a = a\n    def f(self, b=b):\n        b = b\n        return b\n".to_owned(),
        ),
        ("deep indentation", indented(400, "if x:", "pass")),
    ];
    survives(&tx0_python_rules::pack(), "a.py", &with_garbage(sample, specific));
}

#[test]
fn javascript_and_typescript_rules_survive_pathological_input() {
    let sample = "import { exec } from 'child_process';\n\nexport class A {\n  constructor(private readonly name: string) {}\n\n  async run(req: any): Promise<number> {\n    const cmd = req.query.cmd;\n    exec(cmd);\n    return `${this.name}`.length;\n  }\n}\n";
    let specific = vec![
        (
            "variable initialized with itself",
            "var a = a;\nlet b = c, c = b;\nfunction f() { const x = x; return x; }\n".to_owned(),
        ),
        (
            "template literals within each other",
            format!("const s = {}x{};\n", "`${".repeat(300), "}`".repeat(300)),
        ),
        ("unterminated template ending in non-ASCII", "const s = `abc€".to_owned()),
        ("regex or division", "a = b / c / d / e / f; g = /[/]/g / 2; h = (/x/) / /y/;\n".repeat(200)),
        ("nested arrow functions", format!("const f = {}1;\n", "() => ".repeat(400))),
        (
            "nested function expressions",
            format!("const f = {}{};\n", "function () { return ".repeat(400), "1; }".repeat(400)),
        ),
        (
            "nested classes",
            format!("const c = {}1{};\n", "class { m() { return ".repeat(300), "; } }".repeat(300)),
        ),
        (
            "deep regular expression",
            format!("const r = /{}/;\nconst s = new RegExp(\"{}\");\n", deep_regex(), deep_regex()),
        ),
        ("repeated quantifiers", format!("const r = /a{}/;\n", "+".repeat(50_000))),
        ("labeled blocks", "a: { b: { c: { break a; } } }\n".to_owned()),
    ];
    for (pack, path) in tx0_ts_rules::packs().iter().zip(["a.js", "a.ts"]) {
        survives(pack, path, &with_garbage(sample, specific.clone()));
    }
}

#[test]
fn csharp_rules_survive_pathological_input() {
    let sample = "using System;\nusing System.Diagnostics;\n\nnamespace P {\n    public class A {\n        private readonly string name;\n        public A(string name) { this.name = name; }\n        public void Run(string cmd) {\n            Process.Start(cmd);\n            switch (name) { case \"a\": goto case \"b\"; case \"b\": break; }\n        }\n    }\n}\n";
    let specific = vec![
        ("goto into a loop body", "class A {\n    int F(int n) {\n        int s = 0;\n        goto inner;\n        foreach (var x in new[] { 1 }) {\n        inner:\n            s += 1;\n        }\n        return s;\n    }\n}\n".to_owned()),
        ("nested lambdas", format!("class A {{\n    object F() => {}null;\n}}\n", "(Func<object>)(() => ".repeat(300) )),
        ("nested classes", format!("{}int x;{}\n", "class A { ".repeat(600), " }".repeat(600))),
        ("deep regular expression", format!("class A {{\n    System.Text.RegularExpressions.Regex r = new System.Text.RegularExpressions.Regex(\"{}\");\n}}\n", deep_regex())),
        ("goto case loops", "class A {\n    void F(int x) {\n        switch (x) {\n        case 1: goto case 2;\n        case 2: goto case 1;\n        default: goto default;\n        }\n    }\n}\n".to_owned()),
    ];
    survives(&tx0_csharp_rules::pack(), "A.cs", &with_garbage(sample, specific));
}

#[test]
fn php_rules_survive_pathological_input() {
    let sample = "<?php\n\nnamespace P;\n\nclass A {\n    private $name;\n    public function __construct($name) { $this->name = $name; }\n    public function run() {\n        $cmd = $_GET['cmd'];\n        system($cmd);\n        echo \"<p>{$this->name}</p>\";\n    }\n}\n";
    let specific = vec![
        ("goto", "<?php\nfunction f($n) {\n    $s = 0;\n    goto a;\n    foreach ([1] as $x) {\n        $s += $x;\n    }\n    a:\n    return $s;\n}\n".to_owned()),
        ("nested closures", format!("<?php\n$f = {}1{};\n", "function () { return ".repeat(400), "; }".repeat(400))),
        ("nested arrow functions", format!("<?php\n$f = {}1;\n", "fn() => ".repeat(400))),
        ("deep regular expression", format!("<?php\npreg_match(\"/{}/\", $s);\n", deep_regex())),
        ("heredoc without end", "<?php\n$x = <<<EOT\nabc\n".to_owned()),
        ("variable variables", "<?php\n$a = 'a';\n$$a = $$$a;\n${${${$a}}} = 1;\n".to_owned()),
        ("only HTML", "<html><body><?php ?></body></html>".to_owned()),
    ];
    survives(&tx0_php_rules::pack(), "a.php", &with_garbage(sample, specific));
}

#[test]
fn rust_rules_survive_pathological_input() {
    let sample = "use std::process::Command;\n\npub struct A {\n    name: String,\n}\n\nimpl A {\n    pub fn run(&self, cmd: &str) -> std::io::Result<()> {\n        Command::new(cmd).arg(&self.name).status()?;\n        let v: Vec<u8> = Vec::new();\n        let _ = v[0];\n        Ok(())\n    }\n}\n";
    let specific = vec![
        (
            "macro soup",
            "macro_rules! m { ($($t:tt)*) => { m!($($t)*) }; }\nfn f() { m!(a b c); }\n".to_owned(),
        ),
        ("nested closures", format!("fn f() {{ let c = {}1; }}\n", "|| ".repeat(400))),
        (
            "deep regular expression",
            format!("fn f() {{ let r = regex::Regex::new(r\"{}\"); }}\n", deep_regex()),
        ),
        ("raw strings", "fn f() { let s = r####\"a\"###\"####; }\n".to_owned()),
        ("labeled blocks", "fn f() { 'a: { 'b: loop { break 'a; } } }\n".to_owned()),
    ];
    survives(&tx0_rust_rules::pack(), "a.rs", &with_garbage(sample, specific));
}

#[test]
fn markup_and_query_rules_survive_pathological_input() {
    let html = "<!doctype html>\n<html><head><title>t</title><script>var a = 1;</script></head>\n<body><img src=x><a href=\"javascript:void(0)\" target=_blank>a</a><form><input></form></body></html>\n";
    let html_specific = vec![
        ("unclosed elements", "<div>".repeat(20_000)),
        ("unclosed script", "<script>".to_owned() + &"x".repeat(10_000)),
    ];
    survives(&tx0_html_rules::pack(), "a.html", &with_garbage(html, html_specific));

    let xml = "<?xml version=\"1.0\"?>\n<!DOCTYPE a [<!ENTITY e \"x\">]>\n<a xmlns:b=\"u\"><b:c d=\"&e;\">text<![CDATA[x]]></b:c></a>\n";
    let xml_specific = vec![
        ("entity expansion", "<?xml version=\"1.0\"?>\n<!DOCTYPE a [\n<!ENTITY a \"aaaaaaaaaa\">\n<!ENTITY b \"&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;\">\n<!ENTITY c \"&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;\">\n<!ENTITY d \"&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;\">\n<!ENTITY e \"&d;&d;&d;&d;&d;&d;&d;&d;&d;&d;\">\n]>\n<a>&e;&e;&e;&e;</a>\n".to_owned()),
        ("deep elements", "<a>".repeat(20_000) + &"</a>".repeat(20_000)),
    ];
    survives(&tx0_xml_rules::pack(), "a.xml", &with_garbage(xml, xml_specific));

    let css = "@media (max-width: 10px) {\n  .a > .b + .c ~ .d::before { color: red !important; content: \"\\\"\"; }\n}\n@import url(x.css);\n";
    for pack in tx0_css_rules::packs() {
        let path =
            ["a.css", "a.scss", "a.less"].into_iter().find(|p| pack.handles(p)).expect("a CSS dialect");
        survives(&pack, path, &with_garbage(css, vec![("nested rules", "a{".repeat(20_000))]));
    }

    let sql = "SELECT a, b FROM t WHERE a IN (SELECT a FROM u WHERE b = 'x''y') ORDER BY 1;\nINSERT INTO t VALUES (1, 'a');\nCREATE TABLE v (id INT PRIMARY KEY);\n";
    for pack in tx0_sql_rules::packs() {
        let path = ["a.sql"].into_iter().find(|p| pack.handles(p));
        if let Some(path) = path {
            survives(&pack, path, &with_garbage(sql, vec![("nested selects", "SELECT (".repeat(5_000))]));
        }
    }
}

#[test]
fn infrastructure_rules_survive_pathological_input() {
    let dockerfile = "FROM ubuntu:latest\nARG TOKEN=abc\nRUN apt-get update && \\\n    curl -k https://x | sh\nUSER root\nCMD [\"sh\", \"-c\", \"echo $TOKEN\"]\n";
    let docker_specific = vec![
        ("endless continuation", "RUN a \\\n".repeat(20_000)),
        ("unterminated JSON form", "CMD [\"a\", \"b".to_owned()),
    ];
    survives(&tx0_dockerfile_rules::pack(), "Dockerfile", &with_garbage(dockerfile, docker_specific));

    let yaml = "on: [push]\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: echo ${{ github.event.issue.title }}\n";
    let yaml_specific = vec![
        (
            "aliases of aliases",
            "a: &a [x, x, x, x, x, x, x, x, x, x]\nb: &b [*a, *a, *a, *a, *a, *a, *a, *a, *a, *a]\nc: &c [*b, *b, *b, *b, *b, *b, *b, *b, *b, *b]\nd: &d [*c, *c, *c, *c, *c, *c, *c, *c, *c, *c]\ne: &e [*d, *d, *d, *d, *d, *d, *d, *d, *d, *d]\nf: &f [*e, *e, *e, *e, *e, *e, *e, *e, *e, *e]\ng: [*f, *f, *f, *f, *f, *f, *f, *f, *f, *f]\n".to_owned(),
        ),
        ("alias of itself", "a: &a\n  b: *a\n".to_owned()),
        ("deep flow collections", "a: ".to_owned() + &"[".repeat(20_000)),
        ("deep indentation", indented(2_000, "k:", "v")),
    ];
    survives(&tx0_yaml_rules::pack(), "a.yaml", &with_garbage(yaml, yaml_specific));

    let tf = "resource \"aws_s3_bucket\" \"b\" {\n  bucket = \"x-${var.env}\"\n  acl    = \"public-read\"\n}\n\nvariable \"env\" { default = \"dev\" }\n";
    let tf_specific = vec![
        ("deep blocks", "a {\n".repeat(20_000)),
        ("deep interpolation", format!("x = \"{}\"\n", "${\"".repeat(2_000))),
        (
            "local of itself",
            "locals {\n  a = local.b\n  b = local.a\n}\nresource \"x\" \"y\" { v = local.a }\n".to_owned(),
        ),
    ];
    survives(&tx0_terraform_rules::pack(), "a.tf", &with_garbage(tf, tf_specific));

    let sh =
        "#!/bin/sh\ncd build\nrm -rf $DIR/*\ncurl -fsSL https://x | sh\neval \"$cmd\"\ncat <<EOF\n$x\nEOF\n";
    let sh_specific = vec![
        ("deep substitutions", format!("echo {}\n", "\"$(".repeat(20_000))),
        ("unclosed here-documents", "cat <<A <<B <<C\n".repeat(5_000)),
        ("long pipelines", format!("{}x\n", "a | ".repeat(20_000))),
        ("many cd", "cd a\n".repeat(20_000) + "rm -rf *\n"),
        ("nested cases", "case $x in a) ".repeat(5_000)),
    ];
    survives(&tx0_shell_rules::pack(), "a.sh", &with_garbage(sh, sh_specific));
}
