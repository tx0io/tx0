use tx0_config::{
    Catalog, Config, Level, Param, ParamValue, Preset, Reason, RuleInfo, Tier, closest, resolve, resolve_key,
    resolve_rule,
};
use tx0_testkit::{Rng, for_each_seed};

fn rule(id: &str, tier: Tier, tags: &[&str]) -> RuleInfo {
    RuleInfo {
        id: id.into(),
        tier,
        level: Level::Warning,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: String::new(),
        version: 1,
        depth: tx0_config::Depth::Fast,
    }
}

fn catalog() -> Catalog {
    let mut catalog = Catalog::new();
    catalog.add_rule(rule("tx0/go:unchecked-error", Tier::Default, &["bug"]));
    catalog.add_rule(rule("tx0/go:sql-injection", Tier::Default, &["security", "cwe-89", "owasp-a03"]));
    catalog.add_rule(rule("tx0/go:shadow", Tier::Strict, &[]));
    catalog.add_rule(rule("tx0/go:weak-hash", Tier::All, &["security", "owasp-a02"]));
    let mut length = rule("tx0/go:function-length", Tier::Recommended, &[]);
    length.params.push(Param {
        name: "max".into(),
        default: ParamValue::Integer(60),
        description: String::new(),
    });
    catalog.add_rule(length);
    catalog.add_preset(Preset {
        name: "owasp".into(),
        tag_prefixes: vec!["owasp-".into()],
        tags: Vec::new(),
        description: String::new(),
    });
    catalog
}

fn enabled(config: &Config, path: &str) -> Vec<(String, Level)> {
    resolve(&catalog(), config, path).into_iter().map(|e| (e.rule, e.level)).collect()
}

const EXAMPLE: &str = r#"
tier = "recommended"
presets = ["owasp"]
exclude = ["vendor/**", "testdata"]

[rules]
"tx0/go:*" = "note"
"tx0/go:unchecked-error" = "error"
"tx0/go:function-length" = { level = "warning", max = 80 }

[[overrides]]
paths = ["**/*_test.go"]
rules = { "tx0/go:unchecked-error" = "off" }
"#;

#[test]
fn tiers_presets_rules_and_overrides_combine() {
    let config = Config::parse(EXAMPLE).unwrap();
    assert!(config.check(&catalog()).is_empty());
    assert_eq!(
        enabled(&config, "server/conn.go"),
        [
            ("tx0/go:function-length".to_owned(), Level::Warning),
            ("tx0/go:sql-injection".to_owned(), Level::Note),
            ("tx0/go:unchecked-error".to_owned(), Level::Error),
            ("tx0/go:weak-hash".to_owned(), Level::Note),
        ]
    );
    let test_file: Vec<String> =
        enabled(&config, "server/conn_test.go").into_iter().map(|(r, _)| r).collect();
    assert!(!test_file.contains(&"tx0/go:unchecked-error".to_owned()));
    assert!(enabled(&config, "vendor/lib/x.go").is_empty());
    assert!(enabled(&config, "pkg/testdata/x.go").is_empty());

    let length = resolve(&catalog(), &config, "a.go")
        .into_iter()
        .find(|e| e.rule == "tx0/go:function-length")
        .unwrap();
    assert_eq!(length.params["max"], ParamValue::Integer(80));
}

#[test]
fn paths_with_the_same_key_resolve_to_the_same_rules() {
    let config = Config::parse(EXAMPLE).unwrap();
    let paths = [
        "server/conn.go",
        "a.go",
        "server/conn_test.go",
        "x/y_test.go",
        "vendor/lib/x.go",
        "pkg/testdata/x.go",
    ];
    for a in paths {
        for b in paths {
            if resolve_key(&config, a) == resolve_key(&config, b) {
                assert_eq!(resolve(&catalog(), &config, a), resolve(&catalog(), &config, b), "{a} {b}");
            }
        }
    }
    assert_eq!(resolve_key(&config, "a.go"), resolve_key(&config, "server/conn.go"));
    assert_ne!(resolve_key(&config, "a.go"), resolve_key(&config, "a_test.go"));
    assert_ne!(resolve_key(&config, "a.go"), resolve_key(&config, "vendor/a.go"));
}

#[test]
fn explanations_name_every_step() {
    let config = Config::parse(EXAMPLE).unwrap();
    let explained = resolve_rule(&catalog(), &config, "a_test.go", "tx0/go:unchecked-error").unwrap();
    assert_eq!(explained.level, Level::Off);
    let kinds: Vec<&str> = explained
        .because
        .iter()
        .map(|r| match r {
            Reason::Tier { .. } => "tier",
            Reason::Preset { .. } => "preset",
            Reason::Rule { .. } => "rule",
            Reason::Override { .. } => "override",
            Reason::Excluded { .. } => "excluded",
            Reason::ProfileTier { .. } => "profile",
            Reason::Pack { .. } => "pack",
            Reason::DepthLevel { .. } | Reason::DepthCap { .. } => "depth",
        })
        .collect();
    assert_eq!(kinds, ["tier", "rule", "rule", "override"]);
    let Reason::Override { at, .. } = explained.because[3] else { panic!() };
    assert_eq!(at.line, 13);

    let excluded = resolve_rule(&catalog(), &config, "vendor/a.go", "tx0/go:shadow").unwrap();
    assert!(matches!(excluded.because.as_slice(), [Reason::Excluded { .. }]));
}

#[test]
fn typos_are_located_and_corrected() {
    let text = "teir = \"strict\"\n[rules]\n\"tx0/go:unchecked-eror\" = \"eror\"\n";
    let errors = Config::parse(text).unwrap_err();
    let shown: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert!(shown[0].starts_with("unknown key `teir` at line 1"), "{shown:?}");
    assert!(shown[0].ends_with("did you mean `tier`?"), "{shown:?}");
    assert!(
        shown[1].contains("unknown level `eror`") && shown[1].ends_with("did you mean `error`?"),
        "{shown:?}"
    );

    let config = Config::parse(
        "[rules]\n\"tx0/go:unchecked-eror\" = \"off\"\n\"tx0/go:function-length\" = { mx = 3 }\n",
    );
    let config = config.unwrap();
    let problems: Vec<String> = config.check(&catalog()).iter().map(ToString::to_string).collect();
    assert!(
        problems[0].contains("matches no installed rule")
            && problems[0].ends_with("`tx0/go:unchecked-error`?")
    );
    assert!(problems[1].contains("no parameter `mx`") && problems[1].ends_with("did you mean `max`?"));
}

#[test]
fn the_gate_limits_counts_by_level() {
    let none = Config::default().gate;
    assert!(none.failures(0, 0, 0).is_empty());
    assert_eq!(none.failures(0, 0, 1), ["findings 1 > 0"], "without [gate], any finding fails");

    let gate = Config::parse("[gate]\nerrors = 0\nwarnings = 2\n").unwrap().gate;
    assert_eq!(gate.at.map(|at| at.line), Some(1));
    assert!(gate.failures(0, 2, 40).is_empty(), "notes are not limited");
    assert_eq!(gate.failures(1, 3, 0), ["errors 1 > 0", "warnings 3 > 2"]);
    let total = Config::parse("[gate]\nfindings = 1\n").unwrap().gate;
    assert_eq!(total.failures(1, 1, 0), ["findings 2 > 1"]);
    assert!(Config::parse("[gate]\n").unwrap().gate.failures(5, 5, 5).is_empty(), "an empty gate passes");

    let shown: Vec<String> = Config::parse("[gate]\nerors = 0\nwarnings = -1\nnotes = \"x\"\n")
        .unwrap_err()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(shown.len(), 3, "{shown:?}");
    assert!(
        shown[0].starts_with("unknown key `erors`") && shown[0].ends_with("did you mean `errors`?"),
        "{shown:?}"
    );
    assert!(shown[1].contains("cannot be negative"), "{shown:?}");
}

#[test]
fn wrong_types_are_reported() {
    let config = Config::parse("[rules]\n\"tx0/go:function-length\" = { max = \"long\" }\n").unwrap();
    let problems = config.check(&catalog());
    assert_eq!(problems[0].message, "parameter `max` of `tx0/go:function-length` is a integer, not a string");
    assert!(Config::parse("tier = 3").is_err());
    assert!(Config::parse("[rules]\n\"go:x\" = \"off\"\n").is_err());
    assert!(Config::parse("[[overrides]]\nrules = {}\n").is_err(), "paths are required");
}

#[test]
fn closest_suggests_only_plausible_words() {
    assert_eq!(closest("recomended", ["default", "recommended", "strict"]), Some("recommended"));
    assert_eq!(closest("tier", ["tier", "presets"]), Some("tier"));
    assert_eq!(closest("xyz", ["tier", "presets"]), None);
    assert_eq!(closest("tiere", ["tier"]), Some("tier"));
}

/// Without explicit settings, a higher tier enables everything a lower tier does.
#[test]
fn tiers_only_add_rules() {
    for_each_seed(200, |seed| {
        let mut rng = Rng::new(seed);
        let mut catalog = Catalog::new();
        for i in 0..rng.below(12) {
            catalog.add_rule(rule(&format!("tx0/go:r{i}"), *rng.pick(&Tier::ALL), &[]));
        }
        let mut previous: Vec<String> = Vec::new();
        for tier in Tier::ALL {
            let config = Config { tier, ..Config::default() };
            let now: Vec<String> = resolve(&catalog, &config, "a.go").into_iter().map(|e| e.rule).collect();
            assert!(previous.iter().all(|r| now.contains(r)));
            previous = now;
        }
        assert_eq!(previous.len(), catalog.rules().count(), "`all` enables every rule");
    });
}

#[test]
fn sql_dialects_are_read_by_any_of_their_names() {
    for (text, expected) in [
        ("[sql]\ndialect = \"postgresql\"\n", "postgresql"),
        ("[sql]\ndialect = \"MariaDB\"\n", "mysql"),
        ("[sql]\ndialect = \"mssql\"\n", "tsql"),
        ("[sql]\ndialect = \"oracle\"\n", "plsql"),
    ] {
        let config = Config::parse(text).unwrap();
        assert_eq!(config.dialects.get("sql").map(String::as_str), Some(expected), "{text}");
    }
    assert!(Config::parse("tier = \"default\"\n").unwrap().dialects.is_empty());
    let errors = Config::parse("[sql]\ndialect = \"postgress\"\n").unwrap_err();
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message.contains("unknown SQL dialect"), "{}", errors[0]);
    assert_eq!(errors[0].suggestion.as_deref(), Some("postgresql"));
    let errors = Config::parse("[sql]\nflavor = \"tsql\"\n").unwrap_err();
    assert!(errors[0].message.contains("unknown key `flavor`"), "{}", errors[0]);
}

#[test]
fn update_check_is_a_boolean() {
    assert_eq!(Config::parse("update_check = false\n").unwrap().update_check, Some(false));
    assert_eq!(Config::parse("update_check = true\n").unwrap().update_check, Some(true));
    assert_eq!(Config::parse("tier = \"default\"\n").unwrap().update_check, None);
    assert_eq!(Config::parse("update_check = \"no\"\n").unwrap_err().len(), 1);
}
