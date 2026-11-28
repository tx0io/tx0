//! A `srcset` that mixes width descriptors such as `800w` with density descriptors such
//! as `2x`. The standard does not allow it, and browsers drop candidates.

use tx0_rule::Context;

use super::at_attr;
use super::srcset_without_sizes::descriptors;
use crate::doc::Doc;

declare!(
    MixedSrcsetDescriptors,
    "mixed-srcset-descriptors",
    Default,
    ["bug"],
    "an image source set mixes width and density descriptors"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if !matches!(element.name.as_str(), "img" | "source") {
            continue;
        }
        let Some(srcset) = element.value("srcset") else { continue };
        let found = descriptors(srcset);
        let widths = found.iter().any(|d| d.ends_with('w'));
        let densities = found.iter().any(|d| d.ends_with('x'));
        if widths && densities && srcset.contains(',') {
            at_attr(cx, &doc, element, "srcset", "the `srcset` mixes width and density descriptors");
        }
    }
}
