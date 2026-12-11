use tx0_config::{
    Catalog, Config, Depth, Level, Origin, Reason, RuleInfo, Selection, Tier, resolve, resolve_rule,
};

fn rule(id: &str, tier: Tier, tags: &[&str], depth: Depth) -> RuleInfo {
    RuleInfo {
        id: id.into(),
        tier,
        level: Level::Warning,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: String::new(),
        version: 1,
        depth,
    }
}

/// Rules of several packs, tiers and depths.
fn catalog() -> Catalog {
    let mut catalog = Catalog::new();
    for info in [
        rule("tx0/go:sql-from-strings", Tier::Default, &["security", "cwe-89"], Depth::Fast),
        rule("tx0/go:sql-query-from-request", Tier::Recommended, &["security", "cwe-89"], Depth::Deep),
        rule("tx0/go:weak-hash", Tier::All, &["security", "cwe-328"], Depth::Fast),
        rule("tx0/go:nil-map-write", Tier::Default, &["bug"], Depth::Fast),
        rule("tx0/go:nil-across-files", Tier::Strict, &["bug"], Depth::Project),
        rule("tx0/go:method-naming", Tier::Recommended, &["style"], Depth::Fast),
        rule("tx0/go:cognitive-complexity", Tier::Strict, &["maintainability"], Depth::Fast),
    ] {
        catalog.add_rule(info);
    }
    catalog.add_builtin_presets();
    catalog
}

fn running(config: &Config) -> Vec<String> {
    resolve(&catalog(), config, "a.go")
        .into_iter()
        .map(|e| e.rule.trim_start_matches("tx0/go:").to_owned())
        .collect()
}

fn parse(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn the_packs_of_the_rules() {
    let packs: Vec<(String, &str)> =
        catalog().rules_with_packs().map(|(r, p)| (r.id.clone(), p.id)).collect();
    let pack = |id: &str| packs.iter().find(|(r, _)| r.ends_with(id)).unwrap().1;
    assert_eq!(pack("sql-from-strings"), "security/injection");
    assert_eq!(pack("weak-hash"), "security/crypto");
    assert_eq!(pack("nil-map-write"), "reliability/null-safety");
    assert_eq!(pack("method-naming"), "style/naming");
    assert_eq!(pack("cognitive-complexity"), "maintainability/complexity");
}

#[test]
fn a_tier_alone_means_what_it_meant() {
    let config = parse("tier = \"recommended\"\n");
    assert_eq!(
        running(&config),
        ["method-naming", "nil-map-write", "sql-from-strings", "sql-query-from-request"]
    );
    for effective in resolve(&catalog(), &config, "a.go") {
        assert!(matches!(effective.because.as_slice(), [Reason::Tier { .. }]), "{effective:?}");
    }
}

#[test]
fn packs_win_over_the_tier_and_presets_and_lose_to_rules() {
    let config = parse(
        r#"
tier = "recommended"
presets = ["cwe-top-25"]
[packs]
security = "all"
"style/*" = "off"
"reliability/null-safety" = "strict"
[rules]
"tx0/go:method-naming" = "error"
"tx0/go:*" = "note"
"#,
    );
    assert_eq!(
        running(&config),
        [
            "method-naming",
            "nil-across-files",
            "nil-map-write",
            "sql-from-strings",
            "sql-query-from-request",
            "weak-hash"
        ]
    );
    let naming = resolve_rule(&catalog(), &config, "a.go", "tx0/go:method-naming").unwrap();
    assert_eq!(naming.level, Level::Error);
    let kinds: Vec<&str> = naming
        .because
        .iter()
        .map(|r| match r {
            Reason::Tier { .. } => "tier",
            Reason::Pack { .. } => "pack",
            Reason::Rule { .. } => "rule",
            _ => "other",
        })
        .collect();
    assert_eq!(kinds, ["tier", "pack", "rule", "rule"]);
    let Reason::Pack { pattern, selection, at, origin, .. } = &naming.because[1] else { panic!() };
    assert_eq!(
        (pattern.as_str(), *selection, at.unwrap().line, origin),
        ("style/*", Selection::Off, 6, &Origin::File)
    );
    // A pack beats its theme, and `off` beats a preset.
    let off = parse(
        "presets = [\"cwe-top-25\"]\n[packs]\n\"security/*\" = \"all\"\n\"security/injection\" = \"off\"\n",
    );
    assert_eq!(running(&off), ["nil-map-write", "weak-hash"]);
    // `*` is everything, below every theme and pack.
    let only = parse("[packs]\n\"*\" = \"off\"\nsecurity = \"default\"\n");
    assert_eq!(running(&only), ["sql-from-strings"]);
}

#[test]
fn depth_caps_globally_and_per_pack() {
    let config = parse(
        r#"
tier = "all"
[packs]
"security/injection" = { tier = "all", depth = "deep" }
"reliability/*" = { depth = "fast" }
[depth]
default = "fast"
"#,
    );
    assert_eq!(
        running(&config),
        [
            "cognitive-complexity",
            "method-naming",
            "nil-map-write",
            "sql-from-strings",
            "sql-query-from-request",
            "weak-hash"
        ]
    );
    let capped = resolve_rule(&catalog(), &config, "a.go", "tx0/go:nil-across-files").unwrap();
    let Some(Reason::DepthCap { rule_depth, cap, pattern, .. }) = capped.because.last() else { panic!() };
    assert_eq!((*rule_depth, *cap, pattern.as_deref()), (Depth::Project, Depth::Fast, Some("reliability/*")));
    let deep = resolve_rule(&catalog(), &config, "a.go", "tx0/go:sql-query-from-request").unwrap();
    assert!(deep.enabled());
    // Without a pack of its own, the cap of `[depth]` applies.
    let global = parse("tier = \"all\"\n[depth]\ndefault = \"project\"\n");
    assert!(!running(&global).contains(&"sql-query-from-request".to_owned()));
    assert!(running(&global).contains(&"nil-across-files".to_owned()));
    // An exact rule id still turns on what the cap leaves out.
    let exact =
        parse("[depth]\ndefault = \"fast\"\n[rules]\n\"tx0/go:sql-query-from-request\" = \"error\"\n");
    assert!(running(&exact).contains(&"sql-query-from-request".to_owned()));
    // Rules of one depth by tier: deep rules only up to default.
    let level = parse("tier = \"all\"\n[depth]\ndeep = \"default\"\n");
    assert!(!running(&level).contains(&"sql-query-from-request".to_owned()));
    let off = parse("tier = \"all\"\n[depth]\nproject = \"off\"\n");
    assert!(!running(&off).contains(&"nil-across-files".to_owned()));
}

#[test]
fn profiles_sit_below_the_file_and_the_command_line_above() {
    let mut agent = parse("tier = \"strict\"\n");
    agent.use_profile("agent", None).unwrap();
    // Every pack, nothing deeper than the project.
    let mut expected = running(&parse("tier = \"strict\"\n"));
    assert!(expected.contains(&"method-naming".to_owned()));
    expected.retain(|r| r != "sql-query-from-request");
    assert_eq!(running(&agent), expected);
    let mut kept = parse("tier = \"strict\"\n[packs]\nstyle = \"off\"\n");
    kept.use_profile("agent", None).unwrap();
    assert!(!running(&kept).contains(&"method-naming".to_owned()));
    // `none` is no profile, in tx0.toml as on the command line.
    let none = parse("profile = \"none\"\n");
    assert_eq!((none.profile, none.tier), (None, Tier::Default));
    assert_eq!(running(&none), running(&parse("")));
    let mut cleared = parse("profile = \"ci\"\n");
    cleared.use_profile("none", None).unwrap();
    assert_eq!(cleared, parse(""));
    // The profile of the hook is read, and only read: the hook applies it.
    let hook = parse("[hook]\nprofile = \"agent\"\n");
    assert_eq!(hook.hook_profile.map(|(n, _)| n), Some("agent"));
    assert_eq!(hook.profile, None);
    assert_eq!(parse("[hook]\nprofile = \"none\"\n").hook_profile.map(|(n, _)| n), Some("none"));
    let errors = Config::parse("[hook]\nprofile = \"agnet\"\nprofil = \"ci\"\n").unwrap_err();
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors.iter().any(|e| e.suggestion.as_deref() == Some("agent")), "{errors:?}");
    assert!(errors.iter().any(|e| e.suggestion.as_deref() == Some("profile")), "{errors:?}");
    let message = Config::parse("profile = \"nonee\"\n").unwrap_err()[0].to_string();
    assert!(message.contains("or none") && message.contains("did you mean `none`"), "{message}");
    // The tier of a profile applies only when tx0.toml sets none.
    let ci = parse("profile = \"ci\"\n");
    assert_eq!(ci.tier, Tier::Recommended);
    let ci_reason = resolve_rule(&catalog(), &ci, "a.go", "tx0/go:method-naming").unwrap();
    assert!(matches!(ci_reason.because[0], Reason::ProfileTier { profile: "ci", .. }));
    let ci_strict = parse("tier = \"strict\"\nprofile = \"ci\"\n");
    assert_eq!(ci_strict.tier, Tier::Strict);
    let mut audit = parse("profile = \"audit\"\n");
    assert!(running(&audit).contains(&"weak-hash".to_owned()));
    audit.apply_uses("security/injection:off").unwrap();
    assert!(!running(&audit).contains(&"sql-from-strings".to_owned()));
    // The command line wins over tx0.toml whatever the pattern.
    let mut cli = parse("[packs]\n\"security/injection\" = \"all\"\n");
    cli.apply_uses("security:off").unwrap();
    assert!(!running(&cli).iter().any(|r| r.starts_with("sql")));
    let errors = Config::parse("profile = \"agnet\"\n").unwrap_err();
    assert_eq!(errors[0].suggestion.as_deref(), Some("agent"));
}

#[test]
fn the_command_line_items() {
    let mut config = Config::default();
    config
        .apply_uses("security:all, style:off,deep:off,depth:project,security/injection:all:deep,reliability/*:project")
        .unwrap();
    let packs: Vec<(String, Option<Selection>, Option<Depth>)> =
        config.packs.iter().map(|p| (p.pattern.clone(), p.selection, p.depth)).collect();
    assert_eq!(
        packs,
        [
            ("security/*".into(), Some(Selection::Tier(Tier::All)), None),
            ("style/*".into(), Some(Selection::Off), None),
            ("security/injection".into(), Some(Selection::Tier(Tier::All)), Some(Depth::Deep)),
            ("reliability/*".into(), None, Some(Depth::Project)),
        ]
    );
    assert_eq!(config.depth.len(), 2);
    assert!(config.packs.iter().all(|p| p.origin == Origin::Command));
    for bad in
        ["security", "nothing:all", "security:loud", "depth:deeper", "deep:x", "security:all:deep:x", "a:b:c"]
    {
        assert!(Config::default().apply_uses(bad).is_err(), "{bad}");
    }
}

#[test]
fn mistakes_in_packs_and_depth_are_reported() {
    let errors = Config::parse(
        "[packs]\n\"securty/*\" = \"all\"\n\"style/*\" = \"loud\"\n\"security/xss\" = { tier = \"all\", deep = \"x\" }\n[depth]\ndefault = \"deeper\"\nquick = \"off\"\n",
    )
    .unwrap_err();
    let messages: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert_eq!(messages.len(), 5, "{messages:?}");
    assert!(messages[0].contains("securty/*"), "{messages:?}");
    assert!(messages.iter().any(|m| m.contains("unknown tier `loud`")));
    assert!(messages.iter().any(|m| m.contains("unknown key `deep`")));
    assert!(messages.iter().any(|m| m.contains("unknown depth `deeper`")));
    assert!(messages.iter().any(|m| m.contains("unknown key `quick`")));
}

#[test]
fn builtin_presets_select_by_weakness() {
    let config = parse("tier = \"default\"\npresets = [\"owasp-top-10\"]\n");
    assert!(running(&config).contains(&"sql-query-from-request".to_owned()));
    assert!(running(&config).contains(&"weak-hash".to_owned()));
    let top = parse("presets = [\"cwe-top-25\"]\n");
    assert!(!running(&top).contains(&"weak-hash".to_owned()));
    assert!(running(&top).contains(&"sql-query-from-request".to_owned()));
}

#[test]
fn the_checks_of_an_agent_add_security_hints_only_where_they_add_rules() {
    let with_hints = |text: &str| {
        let mut config = parse(text);
        config.add_agent_hints();
        config
    };
    let plain = parse("");
    let hinted = with_hints("");
    assert!(hinted.agent_hints_apply());
    let added: Vec<String> = running(&hinted).into_iter().filter(|r| !running(&plain).contains(r)).collect();
    // A recommended security rule that follows values; not a rule of tier all, not style.
    assert_eq!(added, ["sql-query-from-request"]);
    let packs: Vec<&str> =
        hinted.packs.iter().filter(|s| s.origin == Origin::Agent).map(|s| s.pattern.as_str()).collect();
    assert!(packs.contains(&"security/injection") && !packs.contains(&"security/open-redirect"), "{packs:?}");
    // Off by [hook], and not added over a profile or a tier of the project.
    for text in ["[hook]\nsecurity-hints = false\n", "profile = \"agent\"\n", "tier = \"recommended\"\n"] {
        let config = with_hints(text);
        assert!(!config.agent_hints_apply(), "{text}");
        assert_eq!(running(&config), running(&parse(text)), "{text}");
    }
    // An entry of tx0.toml wins over them.
    let kept = with_hints("[packs]\n\"security/injection\" = \"default\"\n");
    assert!(!running(&kept).contains(&"sql-query-from-request".to_owned()));
    // The narrow rules of tier strict come as exact rule entries before those of tx0.toml,
    // which keeps the last word, and are not added where tx0.toml names them.
    let ids: Vec<&str> = hinted.rules.iter().map(|r| r.pattern.as_str()).collect();
    let listed: Vec<&str> = tx0_config::AGENT_HINT_RULES.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, listed);
    // A pack that tx0.toml turns off keeps its rules off, and so does a theme; a more specific
    // entry that turns the pack on again wins.
    let off = with_hints("[packs]\n\"reliability/memory-safety\" = \"off\"\n");
    assert!(!off.rules.iter().any(|r| r.pattern.starts_with("tx0/c:")), "{:?}", off.rules);
    assert!(off.rules.iter().any(|r| r.pattern == "tx0/python:jwt-none-algorithm"));
    let theme = with_hints("[packs]\nsecurity = \"off\"\n");
    let kept: Vec<&str> = theme.rules.iter().map(|r| r.pattern.as_str()).collect();
    let reliability: Vec<&str> = tx0_config::AGENT_HINT_RULES
        .iter()
        .filter(|(_, pack)| pack.starts_with("reliability/"))
        .map(|(id, _)| *id)
        .collect();
    assert_eq!(kept, reliability);
    let again = with_hints("[packs]\nsecurity = \"off\"\n\"security/crypto\" = \"recommended\"\n");
    assert!(again.rules.iter().any(|r| r.pattern == "tx0/python:jwt-none-algorithm"));
    let own = with_hints("[rules]\n\"tx0/c:use-after-free\" = \"off\"\n");
    let last = own.rules.last().unwrap();
    assert_eq!((last.pattern.as_str(), last.setting.level), ("tx0/c:use-after-free", Some(Level::Off)));
    assert_eq!(own.rules.iter().filter(|r| r.pattern == "tx0/c:use-after-free").count(), 1);
    assert!(with_hints("tier = \"recommended\"\n").rules.is_empty());
    let errors = Config::parse("[hook]\nsecurity-hints = \"no\"\n").unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
}
