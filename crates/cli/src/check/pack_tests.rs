//! The packs and depths of the rules that ship with tx0, and what a configuration without
//! packs resolves to.

use std::collections::BTreeMap;

use tx0_config::packs::{self, Depth, MAY_BE_EMPTY, PACKS};
use tx0_config::{Config, Level, Reason, RuleInfo, resolve_rule};
use tx0_rule::Rule;

use super::{Choice, checker};

/// Every rule of the packs and overlays, as the checker has them.
fn installed(checker: &tx0_check::Checker) -> Vec<&dyn Rule> {
    checker
        .packs()
        .iter()
        .flat_map(|p| p.rules.iter())
        .chain(checker.overlays().iter().flat_map(|o| o.rules.iter()))
        .map(AsRef::as_ref)
        .collect()
}

#[test]
fn every_rule_is_placed_in_one_pack_of_its_kind() {
    let checker = checker();
    let mut unplaced = Vec::new();
    let mut misplaced = Vec::new();
    let mut by_pack: BTreeMap<&str, usize> = BTreeMap::new();
    for rule in checker.catalog().rules() {
        let Some(id) = packs::placed(rule) else {
            unplaced.push(rule.id.clone());
            continue;
        };
        *by_pack.entry(id).or_default() += 1;
        let theme = id.split('/').next().unwrap_or_default();
        let has = |tag: &str| rule.tags.iter().any(|t| t == tag);
        // Style is never a bug or a weakness, and neither are names or metrics.
        if has("style") && !has("bug") && !has("security") && matches!(theme, "reliability" | "security") {
            misplaced.push(format!("{} (style) in {id}", rule.id));
        }
        let name = rule.id.rsplit(':').next().unwrap_or_default();
        let metric = ["cyclomatic-complexity", "cognitive-complexity", "nesting-depth", "file-length"]
            .contains(&name)
            || name.ends_with("-count") && (has("maintainability") || has("smell"));
        if metric && !id.starts_with("maintainability/complexity") {
            misplaced.push(format!("{} (a metric) in {id}", rule.id));
        }
        if name.contains("naming") && has("style") && id != "style/naming" {
            misplaced.push(format!("{} (a name) in {id}", rule.id));
        }
    }
    assert!(
        unplaced.is_empty(),
        "rules no weakness and no word places; add them to packs/words.rs: {unplaced:?}"
    );
    assert!(misplaced.is_empty(), "{misplaced:#?}");
    for pack in PACKS {
        let empty_on_purpose = MAY_BE_EMPTY.iter().any(|(id, _)| *id == pack.id);
        assert!(by_pack.contains_key(pack.id) || empty_on_purpose, "{} has no rule", pack.id);
    }
}

#[test]
fn the_depth_of_every_rule_says_what_it_reads() {
    let checker = checker();
    for rule in installed(&checker) {
        let info = rule.info();
        let second_phase = rule.project().is_some();
        // A rule that reads the declarations of other files runs after all files are read:
        // it cannot answer as fast as one that reads its own file only.
        assert_eq!(
            second_phase,
            info.depth != Depth::Fast,
            "{} runs in the second phase: {second_phase}, depth {}",
            info.id,
            info.depth
        );
    }
    let deep: Vec<&str> = installed(&checker)
        .iter()
        .filter(|r| r.info().depth == Depth::Deep)
        .map(|r| r.info().id.as_str())
        .collect();
    assert!(deep.iter().any(|id| id.ends_with(":sql-query-from-request")), "{deep:?}");
}

/// What resolving decided before packs and depth existed: the tier, presets, `[rules]` and
/// overrides.
fn without_packs(catalog: &tx0_config::Catalog, config: &Config, path: &str, rule: &RuleInfo) -> Level {
    let mut level = if rule.tier <= config.tier { rule.level } else { Level::Off };
    for (name, _) in &config.presets {
        if catalog.preset(name).is_some_and(|p| p.selects(rule)) && level == Level::Off {
            level = rule.level;
        }
    }
    // Package patterns first, then exact ids, in each table; overrides after [rules].
    let mut ordered: Vec<&tx0_config::RuleSetting> = Vec::new();
    for table in std::iter::once(config.rules.as_slice()).chain(
        config
            .overrides
            .iter()
            .filter(|o| tx0_config::matches_any(&o.paths, path))
            .map(|o| o.rules.as_slice()),
    ) {
        let matching: Vec<_> = table.iter().filter(|s| s.matches(&rule.id)).collect();
        ordered.extend(matching.iter().filter(|s| s.pattern.ends_with('*')));
        ordered.extend(matching.iter().filter(|s| !s.pattern.ends_with('*')));
    }
    for setting in ordered {
        if let Some(l) = setting.setting.level
            && (!setting.pattern.ends_with('*') || level != Level::Off || l == Level::Off)
        {
            level = l;
        }
    }
    level
}

#[test]
fn configurations_without_packs_resolve_as_before() {
    let checker = checker();
    let catalog = checker.catalog();
    for text in [
        "",
        "tier = \"recommended\"\n",
        "tier = \"all\"\npresets = [\"owasp-top-10\"]\n[rules]\n\"tx0/go:*\" = \"note\"\n\"tx0/go:self-assignment\" = \"off\"\n",
        "tier = \"strict\"\n[[overrides]]\npaths = [\"**/*_test.go\"]\nrules = { \"tx0/go:*\" = \"off\" }\n",
    ] {
        let config = Config::parse(text).unwrap();
        let mut chosen = config.clone();
        Choice::default().apply(&mut chosen).unwrap();
        assert_eq!(chosen, config, "an empty choice changes nothing");
        for path in ["a.go", "a_test.go", "src/A.java"] {
            for rule in catalog.rules() {
                let effective = resolve_rule(catalog, &config, path, &rule.id).unwrap();
                assert_eq!(
                    effective.level,
                    without_packs(catalog, &config, path, rule),
                    "{} {path} {text}",
                    rule.id
                );
                assert!(
                    effective.because.iter().all(|r| matches!(
                        r,
                        Reason::Tier { .. }
                            | Reason::Preset { .. }
                            | Reason::Rule { .. }
                            | Reason::Override { .. }
                    )),
                    "{effective:?}"
                );
            }
        }
    }
}

#[test]
fn the_hook_uses_the_configuration_of_every_other_command_unless_hook_names_a_profile() {
    let hook = || Choice::default().for_hook();
    // Without [hook], the hook resolves what `tx0 check` resolves, and at the default tier
    // with no profile adds the security hints of the checks of an agent.
    for text in ["tier = \"strict\"\n", "profile = \"ci\"\n", "profile = \"none\"\n", ""] {
        let mut checked = Config::parse(text).unwrap();
        Choice::default().apply(&mut checked).unwrap();
        let mut hooked = Config::parse(text).unwrap();
        hook().apply(&mut hooked).unwrap();
        let hints = checked.agent_hints_apply();
        assert_eq!(hints, !text.starts_with("tier") && !text.contains("ci"), "{text}");
        if hints {
            checked.add_agent_hints();
        }
        assert_eq!(checked, hooked, "{text}");
        let (plain, hook_digest) = (
            Choice::default().digest_text(&Config::parse(text).unwrap()),
            hook().digest_text(&Config::parse(text).unwrap()),
        );
        assert_eq!(plain == hook_digest, !hints, "{text}");
    }
    // [hook] security-hints = false: the same as tx0 check again.
    let text = "[hook]\nsecurity-hints = false\n";
    let (mut checked, mut hooked) = (Config::parse(text).unwrap(), Config::parse(text).unwrap());
    Choice::default().apply(&mut checked).unwrap();
    hook().apply(&mut hooked).unwrap();
    assert_eq!(checked, hooked);
    // [hook] names the hook's profile; other commands do not take it.
    let text = "profile = \"ci\"\n[hook]\nprofile = \"agent\"\n";
    let mut hooked = Config::parse(text).unwrap();
    hook().apply(&mut hooked).unwrap();
    assert_eq!(hooked.profile.map(|(n, _)| n), Some("agent"));
    let mut checked = Config::parse(text).unwrap();
    Choice::default().apply(&mut checked).unwrap();
    assert_eq!(checked.profile.map(|(n, _)| n), Some("ci"));
    assert_ne!(hook().digest_text(&checked), Choice::default().digest_text(&checked));
    // `none` in [hook] takes the profile away for the hook alone; --profile wins over [hook].
    let mut none = Config::parse("profile = \"ci\"\n[hook]\nprofile = \"none\"\n").unwrap();
    hook().apply(&mut none).unwrap();
    assert_eq!((none.profile, none.tier), (None, tx0_config::Tier::Default));
    assert!(none.packs.is_empty() && none.depth.is_empty());
    let mut told = Config::parse(text).unwrap();
    Choice { profile: Some("audit".into()), ..Choice::default() }.for_hook().apply(&mut told).unwrap();
    assert_eq!(told.profile.map(|(n, _)| n), Some("audit"));
    let mut none = Config::parse("tier = \"strict\"\n").unwrap();
    Choice { profile: Some("none".into()), ..Choice::default() }.apply(&mut none).unwrap();
    assert_eq!(none.profile, None);
    assert!(none.packs.is_empty());
}

#[test]
fn the_agent_profile_leaves_no_pack_out_only_the_deepest_rules() {
    let checker = checker();
    let catalog = checker.catalog();
    let plain = Config::default();
    let mut agent = Config::default();
    agent.use_profile("agent", None).unwrap();
    for rule in catalog.rules() {
        let before = resolve_rule(catalog, &plain, "src/a", &rule.id).unwrap().enabled();
        let after = resolve_rule(catalog, &agent, "src/a", &rule.id).unwrap().enabled();
        assert_eq!(after, before && rule.depth != Depth::Deep, "{}", rule.id);
    }
}

#[test]
fn each_profile_runs_at_least_the_rules_of_the_one_before() {
    let checker = checker();
    let catalog = checker.catalog();
    let files = [
        "",
        "tier = \"strict\"\n",
        "tier = \"all\"\n",
        "[packs]\nstyle = \"off\"\nsecurity = \"strict\"\n",
        "[depth]\ndefault = \"fast\"\n",
    ];
    for text in files {
        let configs: Vec<Config> = ["agent", "none", "ci", "audit"]
            .iter()
            .map(|name| {
                let mut config = Config::parse(text).unwrap();
                Choice { profile: Some((*name).to_owned()), ..Choice::default() }.apply(&mut config).unwrap();
                config
            })
            .collect();
        for rule in catalog.rules() {
            let on: Vec<bool> = configs
                .iter()
                .map(|c| resolve_rule(catalog, c, "src/a", &rule.id).unwrap().enabled())
                .collect();
            assert!(on.windows(2).all(|w| !w[0] || w[1]), "{} under {text:?}: {on:?}", rule.id);
        }
    }
}

#[test]
fn command_line_choices_are_checked_before_any_work() {
    fn parse<'a>(args: &[&'a str]) -> Result<(Choice, Vec<&'a str>), crate::Error> {
        let mut args = args.to_vec();
        Choice::parse(&mut args).map(|c| (c, args))
    }
    let (choice, rest) = parse(&["--use", "security:all,deep:off", "--use", "style:off", "src"]).unwrap();
    assert_eq!(choice.uses, ["security:all,deep:off", "style:off"]);
    assert_eq!(rest, ["src"]);
    let (choice, _) = parse(&["--profile", "audit", "--tier", "strict"]).unwrap();
    assert_eq!((choice.profile.as_deref(), choice.tier), (Some("audit"), Some(tx0_config::Tier::Strict)));
    assert!(parse(&["--use", "securty:all"]).is_err());
    assert!(parse(&["--profile", "fast"]).is_err());
    assert!(parse(&["--tier", "loud"]).is_err());
    assert!(parse(&["--use"]).is_err());
}

/// A directory of its own with `tx0.toml` written as given.
fn project(name: &str, config: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("tx0-pack-tests-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("tx0.toml"), config).unwrap();
    dir
}

#[test]
fn presets_turn_on_their_rules_and_are_listed() {
    let checker = checker();
    let catalog = checker.catalog();
    for name in ["owasp-top-10", "cwe-top-25"] {
        let preset = catalog.preset(name).unwrap();
        let selected: Vec<&RuleInfo> = catalog.rules().filter(|r| preset.selects(r)).collect();
        assert!(selected.len() > 50, "{name} selects only {} rules", selected.len());
        let config = Config::parse(&format!("tier = \"default\"\npresets = [\"{name}\"]\n")).unwrap();
        for rule in &selected {
            let effective = resolve_rule(catalog, &config, "src/a", &rule.id).unwrap();
            assert!(effective.enabled(), "{name} leaves {} off", rule.id);
            if rule.tier > tx0_config::Tier::Default {
                assert!(effective.because.iter().any(|r| matches!(r, Reason::Preset { .. })), "{}", rule.id);
            }
        }
        // A pack entry decides again, and depth still applies.
        let mut agent = Config::parse(&format!("presets = [\"{name}\"]\n")).unwrap();
        Choice { profile: Some("agent".into()), ..Choice::default() }.apply(&mut agent).unwrap();
        for rule in selected.iter().filter(|r| r.depth == Depth::Deep) {
            assert!(!resolve_rule(catalog, &agent, "src/a", &rule.id).unwrap().enabled(), "{}", rule.id);
        }
    }

    let dir = project("presets", "presets = [\"cwe-top-25\"]\n");
    let filter = super::RuleFilter { preset: Some("cwe-top-25".into()), ..Default::default() };
    let listing =
        super::rules_listing_with(&checker, &dir, None, false, &filter, &Choice::default(), true).unwrap();
    let preset = catalog.preset("cwe-top-25").unwrap();
    assert_eq!(listing.lines().count(), catalog.rules().filter(|r| preset.selects(r)).count());
    let unknown = super::RuleFilter { preset: Some("cwe-top-52".into()), ..Default::default() };
    let error = super::rules_listing_with(&checker, &dir, None, false, &unknown, &Choice::default(), false)
        .unwrap_err();
    assert!(error.to_string().contains("cwe-top-25"), "{error}");

    let packs = super::packs_listing(&dir, &Choice::default(), false).unwrap();
    let line =
        |name: &str| packs.lines().find(|l| l.trim_start().starts_with(name)).unwrap_or_default().to_owned();
    assert!(line("cwe-top-25").contains("chosen in presets"), "{packs}");
    assert!(line("owasp-top-10").contains("not chosen"), "{packs}");
    let json = super::packs_listing(&dir, &Choice::default(), true).unwrap();
    assert_eq!(json.lines().filter(|l| l.contains("\"preset\":")).count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rule_filters_take_pack_depth_and_preset() {
    let mut args = vec!["--pack", "security", "--depth", "deep", "--preset", "owasp-top-10", "src"];
    let filter = super::RuleFilter::parse(&mut args).unwrap();
    assert_eq!(filter.pack.as_deref(), Some("security/*"));
    assert_eq!(filter.depth, Some(Depth::Deep));
    assert_eq!(filter.preset.as_deref(), Some("owasp-top-10"));
    assert_eq!(args, ["src"]);
}

#[test]
fn the_rules_of_the_agent_hints_name_their_packs() {
    let checker = checker();
    for (id, pack) in tx0_config::AGENT_HINT_RULES {
        let info = checker.catalog().rule(id).unwrap_or_else(|| panic!("{id} is not a rule"));
        assert_eq!(info.pack().id, *pack, "{id}");
    }
}
