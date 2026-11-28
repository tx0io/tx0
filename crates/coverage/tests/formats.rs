use tx0_coverage::{Count, Format, parse};

const LCOV: &str = "TN:\nSF:/ci/work/repo/src/a.go\nDA:1,3\nDA:2,0\nDA:4,1,abc\nLF:3\nLH:2\nend_of_record\nSF:lib/b.py\nDA:10,0\nend_of_record\n";

const COBERTURA: &str = r#"<?xml version="1.0" ?>
<!DOCTYPE coverage SYSTEM "http://cobertura.sourceforge.net/xml/coverage-04.dtd">
<coverage line-rate="0.5" version="7.4">
  <sources><source>/build/project/src</source></sources>
  <packages><package name="pkg"><classes>
    <class name="m" filename="pkg/m.py" line-rate="0.5">
      <methods><method name="f"><lines><line number="1" hits="9"/></lines></method></methods>
      <lines>
        <line number="1" hits="1"/>
        <line number="2" hits="0" branch="true" condition-coverage="50% (1/2)"/>
      </lines>
    </class>
    <class name="m$Inner" filename="pkg/m.py"><lines><line number="2" hits="0"/><line number="5" hits="2"/></lines></class>
  </classes></package></packages>
</coverage>"#;

const JACOCO: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><!DOCTYPE report PUBLIC "-//JACOCO//DTD Report 1.1//EN" "report.dtd"><report name="demo"><sessioninfo id="x" start="1" dump="2"/><package name="com/acme"><class name="com/acme/Shop" sourcefilename="Shop.java"><method name="buy" desc="()V" line="3"><counter type="LINE" missed="0" covered="1"/></method></class><sourcefile name="Shop.java"><line nr="3" mi="0" ci="4" mb="0" cb="0"/><line nr="4" mi="2" ci="0" mb="1" cb="1"/><line nr="5" mi="0" ci="0"/><counter type="LINE" missed="1" covered="1"/></sourcefile></package></report>"#;

#[test]
fn lcov_tracefiles_are_read() {
    let (format, coverage) = parse(LCOV).unwrap();
    assert_eq!(format, Format::Lcov);
    let a = &coverage.files["/ci/work/repo/src/a.go"];
    assert_eq!(a.iter().map(|(l, h)| (*l, *h)).collect::<Vec<_>>(), [(1, 3), (2, 0), (4, 1)]);
    assert_eq!(coverage.files["lib/b.py"].len(), 1);
    assert!(parse("DA:1,1\n").is_err());
    assert!(parse("SF:a\nDA:x,1\n").is_err());
    assert!(parse("nothing").is_err());
}

#[test]
fn cobertura_reports_are_read_without_counting_methods_twice() {
    let (format, coverage) = parse(COBERTURA).unwrap();
    assert_eq!(format, Format::Cobertura);
    assert_eq!(coverage.sources, ["/build/project/src"]);
    let m = &coverage.files["pkg/m.py"];
    assert_eq!(m.iter().map(|(l, h)| (*l, *h)).collect::<Vec<_>>(), [(1, 1), (2, 0), (5, 2)]);
}

#[test]
fn jacoco_reports_are_read_by_package_and_instructions() {
    let (format, coverage) = parse(JACOCO).unwrap();
    assert_eq!(format, Format::Jacoco);
    let shop = &coverage.files["com/acme/Shop.java"];
    assert_eq!(shop.iter().map(|(l, h)| (*l, *h)).collect::<Vec<_>>(), [(3, 4), (4, 0)]);
    assert!(parse("<html></html>").is_err());
    assert!(parse("<report><sourcefile name=\"A.java\"><line ci=\"1\"/></sourcefile></report>").is_err());
}

#[test]
fn report_paths_are_mapped_to_the_tree() {
    let tree = [
        "src/a.go",
        "lib/b.py",
        "src/pkg/m.py",
        "core/src/main/java/com/acme/Shop.java",
        "x/util.go",
        "y/util.go",
    ];
    let (_, mut coverage) = parse(LCOV).unwrap();
    coverage.merge(parse(COBERTURA).unwrap().1);
    coverage.merge(parse(JACOCO).unwrap().1);
    coverage.files.insert("/elsewhere/util.go".into(), [(1, 1)].into_iter().collect());
    coverage.files.insert("gone.go".into(), [(1, 1)].into_iter().collect());
    let mapped = coverage.map(&tree, "/home/me/repo");
    let files: Vec<&str> = mapped.files.keys().map(String::as_str).collect();
    assert_eq!(files, ["core/src/main/java/com/acme/Shop.java", "lib/b.py", "src/a.go", "src/pkg/m.py"]);
    assert_eq!(mapped.unmapped, ["/elsewhere/util.go", "gone.go"]);
    assert_eq!(mapped.total(), Count { coverable: 9, covered: 5 });
    let under_root = coverage.map(&["work/repo/src/a.go"], "/ci");
    assert!(under_root.files.contains_key("work/repo/src/a.go"));
}
