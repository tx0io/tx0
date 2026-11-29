//! How certain a finding of a rule is to be right, and so whether a hook may block on it.
//!
//! Each rule has a certainty: high, medium or low. Where a rule has stored verdicts from
//! calibration (findings on held-out code that were judged true or false), the certainty
//! comes from the lower bound of the 95 % Wilson interval of its precision: high from 0.95,
//! medium from 0.80, low below. A rule with fewer verdicts than [`MIN_VERDICTS`] has too few
//! to say more than its tier, so the tier decides: rules enter the default tier only with
//! measured precision and no false positive outside tests on the corpus, so they are high;
//! recommended rules have rare deliberate hits and are medium; strict and the rest are low.
//!
//! Problems with suppression comments are certain: tx0 reads its own comments. Findings of
//! the internal rule say that tx0 failed on a file, which is nothing the agent did, so they
//! are low. A rule outside the catalog is medium.
//!
//! A hook blocks only on findings of at least the certainty it is given (high by default);
//! the others are shown as hints that do not send the agent back.

use tx0_check::Checker;
use tx0_config::Tier;

/// Verdicts a rule needs before calibration rather than its tier decides its certainty.
pub(crate) const MIN_VERDICTS: u32 = 30;

// Stored verdicts per rule: true and false findings on held-out code, outside tests, as
// `CALIBRATION`. Written by `cargo xtask calibrate certainty` from the calibration runs; a rule
// that is not listed, or has fewer than `MIN_VERDICTS`, takes its certainty from its tier.
include!("../../../docs/calibration/certainty.rs");

/// The certainty of a rule's findings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Certainty {
    Low,
    Medium,
    High,
}

impl Certainty {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        [Self::Low, Self::Medium, Self::High].into_iter().find(|c| c.as_str() == text)
    }
}

/// Where a certainty comes from, for `explain` and `rules_for`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Basis {
    /// Stored verdicts: true, false, and the lower bound of the precision.
    Calibration {
        true_findings: u32,
        false_findings: u32,
        lower: f64,
    },
    Tier(Tier),
    /// Rules of tx0 itself, such as problems with suppressions.
    Builtin,
    Unknown,
}

impl Basis {
    pub(crate) fn describe(self) -> String {
        match self {
            Self::Calibration { true_findings, false_findings, lower } => format!(
                "calibration: {true_findings} true and {false_findings} false findings, precision at least {lower:.2}"
            ),
            Self::Tier(tier) => format!("tier {tier}: not enough calibration verdicts yet"),
            Self::Builtin => "a rule of tx0 itself".to_owned(),
            Self::Unknown => "a rule outside the catalog".to_owned(),
        }
    }
}

/// The certainty of `rule` and what it is based on.
pub(crate) fn of_rule(checker: &Checker, rule: &str) -> (Certainty, Basis) {
    if rule == tx0_rule::SUPPRESSION_RULE {
        return (Certainty::High, Basis::Builtin);
    }
    if rule == tx0_rule::INTERNAL_RULE {
        return (Certainty::Low, Basis::Builtin);
    }
    if let Some(&(_, true_findings, false_findings)) = CALIBRATION.iter().find(|(id, ..)| *id == rule)
        && true_findings + false_findings >= MIN_VERDICTS
    {
        let lower = wilson_lower(true_findings, false_findings);
        return (from_precision(lower), Basis::Calibration { true_findings, false_findings, lower });
    }
    match checker.catalog().rule(rule) {
        Some(info) => (of_tier(info.tier), Basis::Tier(info.tier)),
        None => (Certainty::Medium, Basis::Unknown),
    }
}

pub(crate) const fn of_tier(tier: Tier) -> Certainty {
    match tier {
        Tier::Default => Certainty::High,
        Tier::Recommended => Certainty::Medium,
        Tier::Strict | Tier::All => Certainty::Low,
    }
}

fn from_precision(lower: f64) -> Certainty {
    if lower >= 0.95 {
        Certainty::High
    } else if lower >= 0.80 {
        Certainty::Medium
    } else {
        Certainty::Low
    }
}

/// The lower bound of the 95 % Wilson score interval of a proportion.
pub(crate) fn wilson_lower(good: u32, bad: u32) -> f64 {
    let n = f64::from(good + bad);
    if n == 0.0 {
        return 0.0;
    }
    let z = 1.959_963_984_540_054_f64;
    let p = f64::from(good) / n;
    let z2 = z * z;
    let centre = p + z2 / (2.0 * n);
    let margin = z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt();
    (centre - margin) / (1.0 + z2 / n)
}

#[cfg(test)]
mod tests {
    use super::{Certainty, MIN_VERDICTS, from_precision, of_tier, wilson_lower};
    use tx0_config::Tier;

    #[test]
    fn the_wilson_bound_is_right_and_small_samples_say_little() {
        assert!((wilson_lower(100, 0) - 0.963).abs() < 0.001, "{}", wilson_lower(100, 0));
        assert!((wilson_lower(95, 5) - 0.888).abs() < 0.001, "{}", wilson_lower(95, 5));
        assert!(wilson_lower(3, 0) < 0.5, "three true findings prove little");
        assert!(wilson_lower(0, 0).abs() < f64::EPSILON);
        // The fewest verdicts with no false one that can reach high.
        let needed = (1..1000).find(|&n| from_precision(wilson_lower(n, 0)) == Certainty::High).unwrap();
        assert!(needed >= MIN_VERDICTS, "{needed}");
    }

    #[test]
    fn tiers_order_certainty() {
        assert_eq!(of_tier(Tier::Default), Certainty::High);
        assert_eq!(of_tier(Tier::Recommended), Certainty::Medium);
        assert_eq!(of_tier(Tier::Strict), Certainty::Low);
        assert!(Certainty::High > Certainty::Medium && Certainty::Medium > Certainty::Low);
        assert_eq!(Certainty::parse("medium"), Some(Certainty::Medium));
    }
}
