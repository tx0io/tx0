//! `tx0 explain RULE` and `tx0 explain ID`: a short card about a rule, and for a finding
//! also the finding with its fix, which is the before and after on real code.

use std::fmt::Write as _;

use tx0_check::Checker;
use tx0_config::{RuleInfo, Tier};

use crate::check::{Tree, checker};
use crate::{Context, Error, Target};

/// What each tier promises, in the words of the catalog.
fn tier_text(tier: Tier) -> &'static str {
    match tier {
        Tier::Default => {
            "on unless turned off; bugs and security problems whose precision was measured on code the rule's authors had not seen"
        }
        Tier::Recommended => {
            "on with tier = \"recommended\"; what most projects want once they have the default set"
        }
        Tier::Strict => "on with tier = \"strict\"; right for some projects and noisy for others",
        Tier::All => "on with tier = \"all\"",
    }
}

/// The card for a rule id or a finding id.
pub(crate) fn card(target: &Target, subject: &str, context: &Context) -> Result<String, Error> {
    let checker = checker();
    if subject.contains(':') {
        return rule_card(&checker, subject);
    }
    let tree = Tree::open(&target.root, &checker, context, &crate::check::Choice::default())?
        .with_recorded_rules(&[subject]);
    finding_card(&tree, subject)
}

pub(crate) fn finding_card(tree: &Tree<'_>, id: &str) -> Result<String, Error> {
    let checked = tree.check_ids(&[id], &[])?;
    let index = checked.find(id)?;
    let finding = &checked.all[index];
    let mut out = format!("finding {} in {}\n", checked.ids[index], finding.path);
    out.push_str(&tx0_diagnostics::agent_finding(finding, &checked.ids[index], &checked.sources()));
    out.push('\n');
    if finding.rule == tx0_rule::SUPPRESSION_RULE {
        out.push_str(
            "tx0/core:suppression\nfinds: suppression comments that cannot be read, give no reason, have expired or match no finding\nfix: correct or remove the comment\n",
        );
        return Ok(out);
    }
    if finding.rule == tx0_rule::INTERNAL_RULE {
        out.push_str(
            "tx0/core:internal\nfinds: files on which part of tx0 failed, so findings there are missing\nfix: report it with the file, if you can share it; the other rules still ran\n",
        );
        return Ok(out);
    }
    out.push_str(&fix_line(finding, &checked.ids[index]));
    out.push('\n');
    out.push_str(&rule_card(tree.checker, &finding.rule)?);
    let _ = writeln!(out, "suppress this one: tx0 suppress {} --reason \"...\"", checked.ids[index]);
    Ok(out)
}

/// What the card says about the fix of a finding: where the corrected code is and how to
/// apply it, or plainly that there is no automatic fix and what to do instead.
fn fix_line(finding: &tx0_diagnostics::Finding, id: &str) -> String {
    use tx0_diagnostics::Applicability;
    match &finding.fix {
        Some(fix) if fix.applicability == Applicability::Safe => {
            format!("corrected code: the diff above, a safe fix; tx0 fix --finding {id} applies it\n")
        }
        Some(fix) if fix.applicability == Applicability::Unsafe => format!(
            "corrected code: the diff above, a fix that may change behaviour; check it, then tx0 fix --finding {id} --unsafe\n"
        ),
        Some(_) => "corrected code: the diff above is a suggestion to complete by hand\n".to_owned(),
        None => "no automatic fix: change the code by hand so that the message above no longer holds; what the rule finds is below\n".to_owned(),
    }
}

/// A finding for an agent, briefly: the finding with its line, one line of why, the
/// corrected code as a diff when it has a fix, and how to suppress it.
pub(crate) fn short_card(tree: &Tree<'_>, id: &str) -> Result<String, Error> {
    let checked = tree.check_ids(&[id], &[])?;
    let index = checked.find(id)?;
    let finding = &checked.all[index];
    let id = &checked.ids[index];
    let mut out = format!("{}\n", finding.path);
    out.push_str(&crate::introduced::finding_text(tree.checker, finding, id, &checked.sources()));
    let (certainty, _) = crate::certainty::of_rule(tree.checker, &finding.rule);
    match &finding.fix {
        Some(fix) if fix.applicability == tx0_diagnostics::Applicability::Safe => {
            out.push_str("corrected: the diff above, a safe fix; apply it with `fix`\n");
        }
        Some(_) => out.push_str(
            "corrected: the diff above, a fix that may change behaviour; check it, then `fix` with unsafe: true\n",
        ),
        None => out.push_str("no automatic fix: change the code so that the why no longer holds\n"),
    }
    let directive = format!("tx0: ignore[{}] reason=\"...\"", finding.rule);
    let text = std::fs::read_to_string(tree.root.join(&finding.path)).unwrap_or_default();
    let syntax = crate::suppress::syntax(tree, &finding.path, &text);
    let how = if syntax.has_comments() {
        format!("`suppress` with a reason writes {}", syntax.advice(&directive))
    } else {
        format!(
            "the file has no comments: turn the rule off for it in tx0.toml with an [[overrides]] entry: paths = [\"{}\"] and rules = {{ \"{}\" = \"off\" }}",
            finding.path, finding.rule
        )
    };
    let _ = writeln!(out, "certainty: {}; if it is wrong or intended, {how}", certainty.as_str());
    Ok(out)
}

pub(crate) fn rule_card(checker: &Checker, id: &str) -> Result<String, Error> {
    let rule = checker.catalog().rule(id).ok_or_else(|| {
        let suggestion = tx0_config::closest(id, checker.catalog().rules().map(|r| r.id.as_str()));
        let hint = suggestion.map_or(String::new(), |s| format!("; did you mean `{s}`?"));
        Error::Invalid(format!("no rule `{id}` is installed{hint}"))
    })?;
    Ok(describe(checker, rule))
}

fn describe(checker: &Checker, rule: &RuleInfo) -> String {
    let packs: Vec<_> =
        checker.packs().iter().filter(|p| p.rules.iter().any(|r| r.info().id == rule.id)).collect();
    // Languages by the name people write, once each: the dialects of a language, such as
    // those of SQL, are packs of their own.
    let mut by_name: Vec<(String, Vec<String>)> = Vec::new();
    for p in &packs {
        let name = crate::ui::words::language_name(p.language.name);
        let index = by_name.iter().position(|(n, _)| *n == name).unwrap_or_else(|| {
            by_name.push((name, Vec::new()));
            by_name.len() - 1
        });
        for e in p.extensions {
            // Entries that start with an uppercase letter are file names, such as Dockerfile.
            let e = if *e == tx0_rule::FIRST_LINE {
                "files without an extension that start with #!".to_owned()
            } else if e.starts_with(char::is_uppercase) {
                (*e).to_owned()
            } else {
                format!(".{e}")
            };
            if !by_name[index].1.contains(&e) {
                by_name[index].1.push(e);
            }
        }
    }
    let mut languages: Vec<String> =
        by_name.iter().map(|(name, extensions)| format!("{name} ({})", extensions.join(" "))).collect();
    if checker.overlays().iter().any(|o| o.rules.iter().any(|r| r.info().id == rule.id)) {
        languages.push("every text file".to_owned());
    }
    // The comment as the files of the rule write it, when they all write it alike.
    let directive = format!("tx0: ignore[{}] reason=\"...\"", rule.id);
    let mut forms: Vec<String> = packs.iter().map(|p| p.comments.comment(&directive)).collect();
    if checker.overlays().iter().any(|o| o.rules.iter().any(|r| r.info().id == rule.id)) {
        forms.push(tx0_rule::comments::TEXT.comment(&directive));
    }
    forms.sort();
    forms.dedup();
    // Languages that differ in their line comments may share block comments, as CSS and SCSS.
    let blocks: Vec<Option<String>> = packs.iter().map(|p| p.comments.block_comment(&directive)).collect();
    if forms.len() > 1 && !packs.is_empty() && blocks.iter().all(|b| b.is_some() && *b == blocks[0]) {
        forms = blocks.into_iter().take(1).flatten().collect();
    }
    let jsx = packs.iter().find_map(|p| p.comments.jsx_comment(&directive));
    let written = match (forms.as_slice(), jsx) {
        ([one], None) => format!("writes `{one}` above the line"),
        ([one], Some(jsx)) => format!("writes `{one}` above the line, or `{jsx}` between JSX elements"),
        _ => format!("writes `{directive}` in a comment of the file's language above the line"),
    };
    let mut out = String::new();
    let _ = writeln!(out, "{}", rule.id);
    let _ = writeln!(out, "finds: {}", rule.summary);
    let _ = writeln!(out, "languages: {}", languages.join(", "));
    let _ = writeln!(out, "tier: {} ({})", rule.tier.as_str(), tier_text(rule.tier));
    let _ = writeln!(out, "level: {}", rule.level.as_str());
    let _ = writeln!(out, "pack: {} ({})", rule.pack().id, rule.pack().description);
    let _ = writeln!(out, "depth: {}", rule.depth.as_str());
    let (certainty, basis) = crate::certainty::of_rule(checker, &rule.id);
    let _ = writeln!(out, "certainty: {} ({})", certainty.as_str(), basis.describe());
    if !rule.tags.is_empty() {
        let _ = writeln!(out, "tags: {}", rule.tags.join(", "));
    }
    for param in &rule.params {
        let _ = writeln!(
            out,
            "parameter: {} = {} ({})",
            param.name,
            crate::check::param_value(&param.default),
            param.description
        );
    }
    let _ = writeln!(
        out,
        "configure in tx0.toml: [rules] \"{}\" = \"off\", \"note\", \"warning\" or \"error\"",
        rule.id
    );
    let _ = writeln!(out, "suppress: tx0 suppress ID --reason \"...\" {written}");
    out
}
