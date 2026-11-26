use tx0_go_rules::rules;

#[test]
fn every_rule_has_an_id_in_the_go_package_and_a_summary() {
    for rule in rules() {
        let info = rule.info();
        assert!(info.id.starts_with("tx0/go:"), "{}", info.id);
        assert!(!info.summary.is_empty(), "{}", info.id);
        assert!(info.version > 0, "{}", info.id);
    }
}
