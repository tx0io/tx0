use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};
use crate::syntax::{string_value, unparen};

use super::info;

/// `rearrange`, `reduce` and `repeat` take a pattern such as `"b c h w -> b (c h w)"`. It has one
/// `->`, parentheses that are not nested, and no axis twice on one side; `rearrange` keeps the
/// same axes on both sides, `reduce` only drops axes and `repeat` only adds them. A literal
/// that breaks this raises an error when the call runs.
pub(crate) struct EinopsExpressionMalformed(RuleInfo);

impl EinopsExpressionMalformed {
    pub(crate) fn new() -> Self {
        Self(info(
            "einops-expression-malformed",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an `einops` pattern is malformed or its axes do not match between input and output",
        ))
    }
}

impl Default for EinopsExpressionMalformed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EinopsExpressionMalformed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("einops") {
            return;
        }
        let mut scopes = None;
        let names = ["einops.rearrange", "einops.reduce", "einops.repeat"];
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            let Some(literal) = args.get(1, "pattern").map(unparen) else { continue };
            let Some(text) = string_value(literal).and_then(|v| String::from_utf8(v.value).ok()) else {
                continue;
            };
            if let Some(problem) = problem(&text, name.trim_start_matches("einops.")) {
                cx.report(literal, problem).emit();
            }
        }
    }
}

/// What is wrong with a pattern for the function, if anything.
fn problem(pattern: &str, function: &str) -> Option<String> {
    let sides: Vec<&str> = pattern.split("->").collect();
    let [left, right] = sides.as_slice() else {
        return Some("the pattern needs exactly one `->`".to_owned());
    };
    let left = match axes(left) {
        Ok(axes) => axes,
        Err(problem) => return Some(problem),
    };
    let right = match axes(right) {
        Ok(axes) => axes,
        Err(problem) => return Some(problem),
    };
    let only_left = left.iter().find(|a| !right.contains(a));
    let only_right = right.iter().find(|a| !left.contains(a));
    match (function, only_left, only_right) {
        ("rearrange" | "repeat", Some(axis), _) => {
            Some(format!("axis `{axis}` is on the left of the pattern but not on the right"))
        }
        ("rearrange" | "reduce", _, Some(axis)) => {
            Some(format!("axis `{axis}` is on the right of the pattern but not on the left"))
        }
        _ => None,
    }
}

/// The named axes of one side of a pattern, or what is wrong with it.
fn axes(side: &str) -> Result<Vec<String>, String> {
    let spaced = side.replace('(', " ( ").replace(')', " ) ");
    let mut names: Vec<String> = Vec::new();
    let mut depth = 0;
    for token in spaced.split_whitespace() {
        match token {
            "(" if depth > 0 => return Err("the pattern nests parentheses".to_owned()),
            "(" => depth += 1,
            ")" if depth == 0 => return Err("the pattern closes a parenthesis it did not open".to_owned()),
            ")" => depth -= 1,
            "..." | "_" => {}
            t if t.bytes().all(|b| b.is_ascii_digit()) => {}
            t if t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                && !t.as_bytes()[0].is_ascii_digit() =>
            {
                if names.iter().any(|n| n == t) {
                    return Err(format!("axis `{t}` appears twice on one side of the pattern"));
                }
                names.push(t.to_owned());
            }
            t => return Err(format!("`{t}` is not an axis name")),
        }
    }
    if depth > 0 {
        return Err("the pattern leaves a parenthesis open".to_owned());
    }
    Ok(names)
}
