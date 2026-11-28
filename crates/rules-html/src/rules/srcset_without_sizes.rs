//! A `srcset` with width descriptors, such as `img-800.jpg 800w`, without `sizes`. The
//! browser then assumes the image fills the whole width of the window and downloads the
//! largest candidate on wide screens.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    SrcsetWithoutSizes,
    "srcset-without-sizes",
    Recommended,
    ["performance"],
    "an image source set with width descriptors has no sizes"
);

/// The descriptors of the candidates of a `srcset`, such as `800w` or `2x`, lowercase.
pub(crate) fn descriptors(srcset: &str) -> Vec<String> {
    srcset
        .split(',')
        .filter_map(|candidate| {
            let mut parts = candidate.split_ascii_whitespace();
            parts.next()?;
            Some(parts.next().unwrap_or("1x").to_ascii_lowercase())
        })
        .collect()
}

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if !matches!(element.name.as_str(), "img" | "source") || element.bound("sizes") || element.templated {
            continue;
        }
        let Some(srcset) = element.value("srcset") else { continue };
        if !descriptors(srcset).iter().any(|d| d.ends_with('w')) {
            continue;
        }
        at_attr(
            cx,
            &doc,
            element,
            "srcset",
            "the `srcset` uses widths but there is no `sizes`, so the image is taken as full width",
        );
    }
}
