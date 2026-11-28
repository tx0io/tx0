use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Elements such as `<meta>`, `<script>`, `<style>` and `<head>` are not shown and are not part
/// of what assistive technology presents. A role or ARIA attribute on them has no effect and
/// was likely meant for another element.
///
/// Reported are `role` and `aria-` attributes on `<base>`, `<col>`, `<colgroup>`, `<head>`,
/// `<html>`, `<link>`, `<meta>`, `<noscript>`, `<param>`, `<script>`, `<source>`, `<style>`,
/// `<template>`, `<title>` and `<track>`.
pub(crate) struct AriaOnHiddenElement(RuleInfo);

impl AriaOnHiddenElement {
    pub(crate) fn new() -> Self {
        Self(info(
            "aria-on-hidden-element",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an element that is never rendered, such as `<meta>` or `<script>`, has a role or ARIA attribute",
        ))
    }
}

impl Default for AriaOnHiddenElement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AriaOnHiddenElement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const HIDDEN: &[&str] = &[
            "base", "col", "colgroup", "head", "html", "link", "meta", "noscript", "param", "script",
            "source", "style", "template", "title", "track",
        ];
        for tag in a11y::tags(cx) {
            if !HIDDEN.contains(&tag.name.as_str()) {
                continue;
            }
            for attr in tag.attributes() {
                let Some(name) = crate::jsx::attribute_name(*attr) else { continue };
                if name == "role" || name.starts_with("aria-") {
                    cx.report(
                        *attr,
                        format!("`{name}` has no effect on `<{}>`, which is never presented", tag.name),
                    )
                    .emit();
                }
            }
        }
    }
}
