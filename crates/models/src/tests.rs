use tx0_ir::FuncKey;
use tx0_summary::{Nullness, Purity, ResOp, Root, TaintFrom, TaintTo};

use crate::taint::{self, Models};
use crate::*;

/// The taint model files of the language packs, per language.
const TAINT_FILES: [(&str, &[&str]); 6] = [
    (
        "go",
        &[include_str!("../../rules-go/models/stdlib.txt"), include_str!("../../rules-go/models/web.txt")],
    ),
    (
        "java",
        &[
            include_str!("../../rules-java/models/jdk.txt"),
            include_str!("../../rules-java/models/frameworks.txt"),
        ],
    ),
    (
        "python",
        &[
            include_str!("../../rules-python/models/stdlib.txt"),
            include_str!("../../rules-python/models/frameworks.txt"),
        ],
    ),
    (
        "ts",
        &[
            include_str!("../../rules-ts/models/node.txt"),
            include_str!("../../rules-ts/models/frameworks.txt"),
        ],
    ),
    (
        "php",
        &[
            include_str!("../../rules-php/models/php.txt"),
            include_str!("../../rules-php/models/frameworks.txt"),
        ],
    ),
    (
        "csharp",
        &[
            include_str!("../../rules-csharp/models/dotnet.txt"),
            include_str!("../../rules-csharp/models/frameworks.txt"),
        ],
    ),
];

#[test]
fn every_taint_model_file_compiles_to_the_same_behaviour() {
    for (lang, files) in TAINT_FILES {
        let parsed = Models::parse(files).unwrap_or_else(|e| panic!("{lang}: {e:?}"));
        let pack = compile_all(files, &AnyLibrary).unwrap_or_else(|e| panic!("{lang}: {e}"));
        let from_pack = pack.taint_models();
        assert_eq!(from_pack.rows(), parsed.rows(), "{lang}");
        assert_eq!(from_pack.inputs(), parsed.inputs(), "{lang}");
        // The same rows match every call, in the same order.
        for row in parsed.rows() {
            let key = format!("{}.{}{}", row.owner, row.method, if row.prefix { "X" } else { "" });
            for arity in 0..5 {
                let (mut a, mut b) = (Vec::new(), Vec::new());
                parsed.matching(&key, arity, &mut a);
                from_pack.matching(&key, arity, &mut b);
                assert_eq!(a, b, "{lang}: {key}/{arity}");
            }
        }
        // Each row reads back from its text.
        for row in parsed.rows() {
            let line = taint::parse_line(&row.to_string()).unwrap();
            assert_eq!(line, taint::Line::Row(row.clone()), "{lang}: {row}");
        }
        // And the pack is the same however often it is compiled.
        assert_eq!(compile_all(files, &AnyLibrary).unwrap().bytes(), pack.bytes(), "{lang}");
    }
}

#[test]
fn taint_rows_become_transfers_where_they_hold_unconditionally() {
    let pack = compile(
        "sink os/exec.Command arg0 command
sink fmt.Fprintf args1 html if:arg0=net/http.ResponseWriter
propagate strings.ToLower/1 arg0 -> return
sanitize strconv.Atoi/1 all
source os.Getenv
returns net/http.Request.URL net/url.URL
",
        &AnyLibrary,
    )
    .unwrap();
    let get = |q: &str, arity| pack.lookup(q, arity).unwrap().summary().unwrap();
    let t = get("os/exec.Command", Some(1)).effects.taint;
    assert_eq!(t.transfers.len(), 1);
    assert!(matches!(&t.transfers[0].to, TaintTo::Sink(k) if &**k == "command"));
    // Conditional: kept as a row, no transfer.
    assert!(get("fmt.Fprintf", None).effects.taint.transfers.is_empty());
    let t = get("strings.ToLower", Some(1)).effects.taint;
    assert!(matches!(&t.transfers[0].from, TaintFrom::Path(p) if p.root == Root::Param(0)));
    let t = get("strconv.Atoi", Some(1)).effects.taint;
    assert!(t.transfers.iter().all(|x| x.kill.len() == 13));
    let t = get("os.Getenv", None).effects.taint;
    assert!(matches!(&t.transfers[0].from, TaintFrom::Source(_)));
    let s = get("net/http.Request.URL", Some(0));
    assert_eq!(&*s.specs[0].post.ret[0].types[0], "net/url.URL");
}

const BEHAVIOUR: &str = "package test 1
lang java
nullable   java.util.Map.get/1                return
nonnull    java.util.Objects.requireNonNull/1 return ensures=arg0 != null throws-if=arg0 == null
resource   java.io.FileInputStream.<init>/1   return acquire=file
resource   java.io.Closeable.close/0          receiver release=file subtypes
range      java.lang.String.length/0          return [0, 2147483647]
pure       java.lang.String.*                 except=getBytes,intern
lock       java.util.concurrent.locks.Lock.lock/0  receiver acquire
spec       java.util.List.get/1   pre: arg0 >= 0 && arg0 < len(receiver)  post: ret=elem(receiver)
           latent=OutOfBounds when: arg0 < 0 || arg0 >= len(receiver)
";

#[test]
fn rows_of_behaviour_become_summaries() {
    let pack = compile(BEHAVIOUR, &AnyLibrary).unwrap();
    assert_eq!(pack.header().package, "test");
    let func = |package: &str, path: &str| FuncKey { package: package.into(), path: path.into() };
    let s = pack.get(&func("java.util", "Map.get(Object)")).unwrap().summary().unwrap();
    assert_eq!(s.specs[0].post.ret[0].null, Nullness::MaybeNull);
    let s = pack.lookup("java.util.Objects.requireNonNull", Some(1)).unwrap().summary().unwrap();
    assert_eq!(s.specs.len(), 2);
    assert!(s.specs.iter().any(|sp| sp.exn.is_some()));
    assert!(s.specs.iter().any(|sp| sp.post.ret.first().is_some_and(|r| r.null == Nullness::NonNull)));
    let s = pack.lookup("java.io.FileInputStream.<init>", Some(1)).unwrap().summary().unwrap();
    assert_eq!(s.specs[0].post.res[0].op, ResOp::Acquire);
    assert!(s.specs[0].post.ret[0].fresh);
    // Inherited through a row that covers subtypes.
    let close = pack.get_inherited(
        "java.io.FileInputStream",
        "close",
        Some(0),
        &["java.io.InputStream", "java.io.Closeable"],
    );
    assert_eq!(close.unwrap().summary().unwrap().specs[0].post.res[0].op, ResOp::Release);
    assert!(pack.get_inherited("java.util.Map", "get", Some(1), &["java.util.Objects"]).is_some());
    let s = pack.lookup("java.lang.String.length", Some(0)).unwrap().summary().unwrap();
    assert_eq!(s.specs[0].post.ret[0].range, Some((0, 2_147_483_647)));
    // Patterns, with exceptions.
    assert_eq!(
        pack.lookup("java.lang.String.trim", Some(0)).unwrap().summary().unwrap().effects.purity,
        Purity::Pure
    );
    assert!(pack.lookup("java.lang.String.intern", Some(0)).is_none());
    let s = pack.lookup("java.util.List.get", Some(1)).unwrap().summary().unwrap();
    assert_eq!(s.specs[0].latent.len(), 2);
    assert!(pack.lookup("java.util.List.get", Some(2)).is_none());
    assert!(pack.lookup("java.util.List.size", None).is_none());
    // Every entry has a fingerprint of its own.
    let fps: std::collections::HashSet<_> = pack.entries().map(|(_, _, e)| e.fingerprint).collect();
    assert_eq!(fps.len(), pack.len().0);
}

#[test]
fn written_rows_replace_generated_ones() {
    let generated = "provenance generated
nullable java.util.Map.get/1 return
resource java.io.StringReader.<init>/1 return acquire=resource
";
    let written = "nonnull java.util.Map.get/1 return\n";
    let pack = compile_all(&[generated, written], &AnyLibrary).unwrap();
    let e = pack.lookup("java.util.Map.get", Some(1)).unwrap();
    assert_eq!(e.provenance, Provenance::Written);
    assert_eq!(e.summary().unwrap().specs[0].post.ret[0].null, Nullness::NonNull);
    let e = pack.lookup("java.io.StringReader.<init>", Some(1)).unwrap();
    assert_eq!(e.provenance, Provenance::Generated);
}

fn sig_types() -> Vec<SigType> {
    use SigKind::{Class, Interface};
    use SigMemberKind::{Constructor, Method};
    let member = |name: &str, kind, params: &[&str], ret: &str| SigMember {
        name: name.into(),
        kind,
        is_static: false,
        varargs: false,
        params: params.iter().map(|p| (*p).to_owned()).collect(),
        ret: ret.into(),
        nullable: None,
    };
    let ty = |name: &str, kind, is_abstract, supers: &[&str], members| SigType {
        name: name.into(),
        kind,
        is_abstract,
        supers: supers.iter().map(|s| (*s).to_owned()).collect(),
        members,
    };
    let mut get = member("get", Method, &["java.lang.Object"], "java.lang.Object");
    get.nullable = Some(true);
    vec![
        ty("java.lang.Object", Class, false, &[], vec![member("toString", Method, &[], "java.lang.String")]),
        ty("java.lang.AutoCloseable", Interface, true, &[], vec![member("close", Method, &[], "void")]),
        ty(
            "java.io.Closeable",
            Interface,
            true,
            &["java.lang.AutoCloseable"],
            vec![member("close", Method, &[], "void")],
        ),
        ty(
            "java.io.Reader",
            Class,
            true,
            &["java.lang.Object", "java.io.Closeable"],
            vec![member("read", Method, &[], "int")],
        ),
        ty(
            "java.io.BufferedReader",
            Class,
            false,
            &["java.io.Reader"],
            vec![
                member("<init>", Constructor, &["java.io.Reader"], "void"),
                member("<init>", Constructor, &["java.io.Reader", "int"], "void"),
                member("readLine", Method, &[], "java.lang.String"),
                member("close", Method, &[], "void"),
            ],
        ),
        ty(
            "java.io.FileReader",
            Class,
            false,
            &["java.io.Reader"],
            vec![
                member("<init>", Constructor, &["java.lang.String"], "void"),
                member("<init>", Constructor, &["java.io.File"], "void"),
            ],
        ),
        ty(
            "java.util.Map",
            Interface,
            true,
            &[],
            vec![get, member("findAny", Method, &[], "java.util.Optional")],
        ),
    ]
}

#[test]
fn generated_rows_compile_and_round_trip() {
    let types = sig_types();
    let header = Header { package: "jdk".into(), version: "21".into(), lang: "java".into() };
    let text = from_signatures(&header, &types);
    assert!(text.contains("resource java.io.BufferedReader.<init>/1 return acquire=resource\n"), "{text}");
    assert!(text.contains("resource java.io.BufferedReader.<init>/1 arg0 takes=resource\n"));
    assert!(!text.contains("<init>/2 arg1"));
    // Two constructors of one arity give one row.
    assert_eq!(text.matches("resource java.io.FileReader.<init>/1 return").count(), 1);
    assert!(text.contains("resource java.lang.AutoCloseable.close/0 receiver release=resource subtypes\n"));
    assert!(!text.contains("java.io.Reader.<init>"), "abstract classes acquire nothing");
    assert!(text.contains("nullable java.util.Map.get/1 return\n"));
    assert!(text.contains("nonnull java.util.Map.findAny/0 return\n"));
    let resolver = SignatureResolver::new(&types);
    let pack = compile(&text, &resolver).unwrap();
    // Round trip: rows read back, written again, give the same text and the same pack.
    let (h, rows) = parse(&text, 0).unwrap();
    let again = render(&h, &rows);
    let (h2, rows2) = parse(&again, 0).unwrap();
    assert_eq!(render(&h2, &rows2), again);
    assert_eq!(compile(&again, &resolver).unwrap().bytes(), pack.bytes());
    assert_eq!(from_signatures(&header, &types), text, "deterministic");
    let e = pack.get_inherited(
        "java.io.BufferedReader",
        "close",
        Some(0),
        &["java.io.Reader", "java.io.Closeable", "java.lang.AutoCloseable"],
    );
    assert_eq!(e.unwrap().provenance, Provenance::Generated);
}

#[test]
fn selectors_the_library_lacks_are_errors() {
    let types = sig_types();
    let resolver = SignatureResolver::new(&types);
    for (row, ok) in [
        ("nullable java.util.Map.get/1 return", true),
        ("nullable java.util.Map.get return", true),
        ("nullable java.util.Map.toString/0 return", true),
        ("resource java.io.BufferedReader.close/0 receiver release=file", true),
        ("resource java.io.BufferedReader.read/0 receiver release=file", true),
        ("resource java.io.FileReader.<init>/1 return acquire=file", true),
        ("nullable com.example.Thing.get return", true),
        ("pure java.io.BufferedReader.read* ", true),
        ("nullable java.util.Map.get/2 return", false),
        ("nullable java.util.Map.fetch return", false),
        ("nullable java.util.Mapp.get return", false),
        ("resource java.io.FileReader.<init>/3 return acquire=file", false),
        ("pure java.io.BufferedReader.xyz*", false),
        ("sink java.util.Map.put arg0 sql", false),
    ] {
        let result = compile(&format!("lang java\n{row}\n"), &resolver);
        assert_eq!(result.is_ok(), ok, "{row}: {:?}", result.err());
        if let Err(e) = result {
            assert_eq!(e.line, 2);
        }
    }
}

/// Compile time, size and lookup cost of a pack of generated-like rows, in thread CPU
/// time. Run with `cargo test --release -p tx0-models -- --ignored --nocapture pack_cost`.
#[test]
#[ignore = "a measurement, not a test"]
fn pack_cost() {
    let cpu = || tx0_sys::cpu::thread_time().map_or(0.0, |d| d.as_secs_f64());
    let n = 60_000;
    let mut text = String::from("package bench 1\nlang java\nprovenance generated\n");
    for i in 0..n {
        let (p, t) = (i % 97, i % 1013);
        let row = match i % 4 {
            0 => format!("nullable p{p}.T{t}.m{i}/1 return"),
            1 => format!("resource p{p}.T{t}.c{i}/{} return acquire=resource", i % 5),
            2 => format!("nonnull p{p}.T{t}.m{i}/0 return ensures=arg0 != null throws-if=arg1 == null"),
            _ => format!("range p{p}.T{t}.m{i}/0 return [0, {i}]"),
        };
        text.push_str(&row);
        text.push('\n');
    }
    let t0 = cpu();
    let pack = compile(&text, &AnyLibrary).unwrap();
    let compile_s = cpu() - t0;
    let keys: Vec<(String, Option<usize>)> = pack.entries().map(|(k, a, _)| (k, a)).collect();
    let rounds = 10;
    let t0 = cpu();
    let mut found = 0usize;
    for _ in 0..rounds {
        for (k, a) in &keys {
            found += usize::from(pack.lookup(k, *a).is_some());
        }
    }
    let lookup_s = cpu() - t0;
    assert_eq!(found, keys.len() * rounds);
    let t0 = cpu();
    for (k, a) in keys.iter().take(10_000) {
        let _ = pack.lookup(k, *a).unwrap().summary().unwrap();
    }
    let decode_s = cpu() - t0;
    #[allow(clippy::cast_precision_loss)]
    let per = |s: f64, k: usize| s * 1e9 / k as f64;
    println!(
        "rows {n}, entries {}, text {} B, pack {} B, compile {:.1} ms, lookup {:.0} ns, lookup+decode {:.0} ns",
        keys.len(),
        text.len(),
        pack.bytes().len(),
        compile_s * 1e3,
        per(lookup_s, keys.len() * rounds),
        per(decode_s, 10_000),
    );
}

#[test]
fn damaged_packs_are_errors_or_misses() {
    let pack = compile(BEHAVIOUR, &AnyLibrary).unwrap();
    let bytes = pack.bytes().to_vec();
    assert!(ModelPack::open(&bytes[..10]).is_err());
    let reopened = ModelPack::open(bytes.as_slice()).unwrap();
    assert_eq!(reopened.fingerprint(), pack.fingerprint());
    let mut flipped = bytes.clone();
    for i in (40..flipped.len()).step_by(11) {
        flipped[i] ^= 0x5a;
    }
    if let Ok(p) = ModelPack::open(flipped.as_slice()) {
        for q in ["java.util.Map.get", "java.lang.String.trim", "java.util.List.get"] {
            if let Some(e) = p.lookup(q, Some(1)) {
                let _ = e.summary();
            }
        }
    }
}

#[test]
fn protocols_compile_into_transitions_of_their_methods() {
    let text = "lang java
protocol javax.crypto.Cipher  states: New Init Done  start: New  new: getInstance
         New -init*-> Init   Init -update*-> Init   Init -doFinal*-> Done   Done -init*-> Init
         error: New -update*|doFinal*->
";
    let (header, rows) = parse(text, 0).unwrap();
    let Rule::Protocol(p) = &rows[0].rule else { panic!("{:?}", rows[0].rule) };
    assert_eq!(p.step("New", "init"), Some(Some("Init")));
    assert_eq!(p.step("New", "update"), Some(None));
    assert_eq!(p.step("Done", "update"), None);
    assert_eq!(p.creators, ["getInstance"]);
    // The row reads back from its text.
    let again = parse(&render(&header, &rows), 0).unwrap().1;
    assert_eq!(again[0].rule, rows[0].rule);
    let pack = compile(text, &AnyLibrary).unwrap();
    let update = pack.lookup("javax.crypto.Cipher.update", None).expect("update").summary().unwrap();
    let violations = update
        .specs
        .iter()
        .filter(|s| s.latent.iter().any(|l| l.kind == tx0_summary::IssueKind::TypestateViolation))
        .count();
    assert_eq!(violations, 1);
    assert!(update.specs.iter().any(|s| s.post.res.iter().any(|r| r.op == ResOp::ToState("Init".into()))));
}
