//! Syntax fingerprints: stable under layout and comments, sensitive to every token, and
//! local to the item that changed, also inside namespaces.

mod support;

use support::check_clean;
use tx0_fingerprint::Fingerprint;
use tx0_syntax::SyntaxFingerprint;

fn fingerprint(text: &str) -> SyntaxFingerprint {
    check_clean(text).fingerprint()
}

fn items(text: &str) -> Vec<Fingerprint> {
    fingerprint(text).items.into_iter().map(|(_, fingerprint)| fingerprint).collect()
}

#[test]
fn reformatting_keeps_the_fingerprint() {
    let compact = "namespace n{template<class T>T f(T a,T b){return a<b?a:b;}}\n";
    let formatted = "// The smaller.\nnamespace n {\n\ntemplate <class T>\nT f(T a, T b) {\n  return a < b ? a \
                     : b;  /* min */\n}\n\n}  // namespace n\n";
    assert_eq!(fingerprint(compact), fingerprint(formatted));
}

#[test]
fn every_token_counts() {
    let base = fingerprint("int f() { return std::max<int>(1, 2); }\n").file;
    for changed in [
        "int g() { return std::max<int>(1, 2); }\n",
        "long f() { return std::max<int>(1, 2); }\n",
        "int f() { return std::min<int>(1, 2); }\n",
        "int f() { return std::max<long>(1, 2); }\n",
        "int f() { return ::max<int>(1, 2); }\n",
        "int f() { return std::max<int>(1, 3); }\n",
        "int f() noexcept { return std::max<int>(1, 2); }\n",
        "int f() { return static_cast<int>(std::max<int>(1, 2)); }\n",
    ] {
        assert_ne!(fingerprint(changed).file, base, "{changed}");
    }
}

#[test]
fn an_edit_in_one_function_leaves_the_others() {
    let before = "namespace a {\nint f() { return 1; }\nint g() { return 2; }\nclass C { void h(); };\n}\n";
    let after = "namespace a {\nint f() { return 1; }\nint g() { return 3; }\nclass C { void h(); };\n}\n";
    let (before, after) = (items(before), items(after));
    assert_eq!(before.len(), 4, "the namespace and the three declarations in it");
    assert_eq!(after.len(), 4);
    assert_ne!(before[0], after[0], "the namespace changed");
    assert_eq!(before[1], after[1], "f is unchanged");
    assert_ne!(before[2], after[2], "g changed");
    assert_eq!(before[3], after[3], "C is unchanged");
}

#[test]
fn spellings_count() {
    // Alternative tokens mean the same operator; keywords with several spellings keep
    // their text.
    assert_eq!(fingerprint("bool b = x && y;\n"), fingerprint("bool b = x and y;\n"));
    assert_ne!(
        fingerprint("auto p = static_cast<T*>(q);\n"),
        fingerprint("auto p = reinterpret_cast<T*>(q);\n")
    );
    assert_ne!(fingerprint("wchar_t c;\n"), fingerprint("char16_t c;\n"));
}
