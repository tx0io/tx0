use tx0_config::Tier;
use tx0_rule::Rule;
use tx0_rule::testing::run;
use tx0_sql::Dialect;
use tx0_sql_rules::{pack, pack_with, packs, rules};

#[test]
fn every_rule_has_an_id_in_the_sql_package_and_a_summary() {
    let rules = rules();
    for rule in &rules {
        let info = rule.info();
        assert!(info.id.starts_with("tx0/sql:"), "{}", info.id);
        assert!(!info.summary.is_empty(), "{}", info.id);
        assert!(info.version > 0, "{}", info.id);
    }
    let mut ids: Vec<&str> = rules.iter().map(|r| r.info().id.as_str()).collect();
    ids.sort_unstable();
    let count = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), count, "rule ids are unique");
    for tier in [Tier::Default, Tier::Recommended, Tier::Strict] {
        assert!(rules.iter().any(|r| r.info().tier == tier), "{tier:?}");
    }
}

#[test]
fn files_go_to_the_pack_of_their_dialect() {
    let packs = packs();
    let handler = |path: &str| packs.iter().find(|p| p.handles(path)).map(|p| p.language.name);
    assert_eq!(handler("db/schema.sql"), Some("sql"));
    assert_eq!(handler("db/ddl/x.ddl"), Some("sql"));
    assert_eq!(handler("pkg/emp.pks"), Some("sql-plsql"));
    assert_eq!(handler("pkg/emp.pkb"), Some("sql-plsql"));
    assert_eq!(handler("proc/x.tsql"), Some("sql-tsql"));
    assert_eq!(handler("f.pgsql"), Some("sql-postgresql"));
    assert_eq!(handler("node_modules/x/schema.sql"), None);
    assert_eq!(handler("a.py"), None);
    for dialect in Dialect::ALL {
        assert!(packs.iter().any(|p| p.language.name == dialect.language().name), "{dialect:?}");
    }
    assert!(!pack(None).handles("x.pks"));
}

#[test]
fn the_pack_for_sql_files_finds_the_dialect() {
    let pack = pack(None);
    let tree = (pack.parse)(b"SET NOCOUNT ON\nGO\nSELECT TOP 1 * FROM [dbo].[t]\n");
    assert_eq!(Dialect::of(&tree), Dialect::TSql);
    let tree = (pack.parse)(b"CREATE TABLE t (id int);\n");
    assert_eq!(Dialect::of(&tree), Dialect::Ansi);
}

#[test]
fn generated_files_are_not_checked() {
    let pack = pack_with(Some(Dialect::Ansi), Vec::new());
    let rule = rule("null-comparison");
    let body = "SELECT 1 FROM t WHERE a = NULL;\n";
    assert_eq!(run(&pack, rule.as_ref(), body).findings.len(), 1);
    let dump = format!("--\n-- PostgreSQL database dump\n--\n{body}");
    assert!(run(&pack, rule.as_ref(), &dump).findings.is_empty());
}

#[test]
fn findings_are_named_after_the_enclosing_routines() {
    let pack = pack_with(Some(Dialect::PlSql), Vec::new());
    let rule = rule("null-comparison");
    let identities = |text: &str| -> Vec<_> {
        run(&pack, rule.as_ref(), text).findings.into_iter().map(|f| f.identity).collect()
    };
    let text = "CREATE OR REPLACE PACKAGE BODY p AS\n  PROCEDURE q IS\n  BEGIN\n    UPDATE t SET a = 1 WHERE b = NULL;\n  END q;\nEND p;\n/\n";
    assert_eq!(identities(text).len(), 1);
    assert_eq!(identities(text), identities(&format!("SELECT 1 FROM dual;\n\n{text}")));
    assert_ne!(
        identities(text),
        identities(&text.replace("PROCEDURE q IS", "PROCEDURE r IS").replace("END q;", "END r;"))
    );
}

#[test]
fn suppressions_use_line_and_block_comments() {
    let pack = pack_with(Some(Dialect::Ansi), Vec::new());
    let rule = rule("null-comparison");
    for comment in [
        "-- tx0: ignore[tx0/sql:null-comparison] reason=\"kept for the test\"",
        "/* tx0: ignore[tx0/sql:null-comparison] reason=\"kept for the test\" */",
    ] {
        let text = format!("{comment}\nSELECT 1 FROM t WHERE a = NULL;\n");
        let report = run(&pack, rule.as_ref(), &text);
        assert!(report.findings.is_empty() && report.problems.is_empty(), "{comment}: {report:?}");
        assert_eq!(report.suppressed, 1);
    }
}

#[test]
fn files_with_syntax_errors_are_checked_where_they_can_be_read() {
    let pack = pack_with(Some(Dialect::Ansi), Vec::new());
    let rule = rule("null-comparison");
    let text = "SELECT 1 FROM t WHERE a = NULL;\nSELECT ) FROM (;\n";
    let report = run(&pack, rule.as_ref(), text);
    assert!(report.syntax_errors > 0);
    assert_eq!(report.findings.len(), 1);
}

fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/sql:{name}")).expect("rule exists")
}
