//! Base images: how a FROM instruction names the image a stage starts from. An image named
//! by a tag that moves, or by no tag at all, builds differently from one day to the next
//! (Dockerfile reference, FROM; Docker build best practices on pinning base images).

use tx0_config::{Level, Tier};
use tx0_dockerfile::kind::{FLAG, FROM_INSTR, IMAGE};
use tx0_rule::{Context, Rule};

use super::rule;
use crate::syntax::{Build, flags};

pub(super) fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(BaseImageLatest::new()),
        Box::new(BaseImageUntagged::new()),
        Box::new(BaseImageWithoutDigest::new()),
        Box::new(FixedPlatform::new()),
    ]
}

/// A reference to an image, split into its parts.
pub(crate) struct ImageRef<'a> {
    pub(crate) name: &'a str,
    pub(crate) tag: Option<&'a str>,
    pub(crate) digest: Option<&'a str>,
}

pub(crate) fn image_ref(image: &str) -> ImageRef<'_> {
    let (rest, digest) = match image.split_once('@') {
        Some((rest, digest)) => (rest, Some(digest)),
        None => (image, None),
    };
    let last_slash = rest.rfind('/').map_or(0, |i| i + 1);
    match rest[last_slash..].rfind(':') {
        Some(colon) => {
            let at = last_slash + colon;
            ImageRef { name: &rest[..at], tag: Some(&rest[at + 1..]), digest }
        }
        None => ImageRef { name: rest, tag: None, digest },
    }
}

/// The FROM instructions whose image is an image rather than an earlier stage, with the
/// image after substituting global arguments, when it is fully known.
fn external_bases<'a>(cx: &Context<'a>) -> Vec<(tx0_syntax::SyntaxNode<'a>, String)> {
    let build = cx.shared(Build::new);
    if build.templated {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (index, stage) in build.stages.iter().enumerate() {
        let node = cx.tree().node(stage.from);
        let image = build.resolved_image(&stage.image);
        if image.is_empty()
            || image.contains('$')
            || image.eq_ignore_ascii_case("scratch")
            || build.is_stage(&image, index)
        {
            continue;
        }
        let Some(image_node) = node.child(IMAGE) else { continue };
        out.push((image_node, image));
    }
    out
}

rule!(
    BaseImageLatest,
    "base-image-latest",
    Tier::Recommended,
    Level::Warning,
    &["maintainability"],
    "A stage starts from the `latest` tag of an image, which points at a new image after each release",
    |cx| {
        for (node, image) in external_bases(cx) {
            if image_ref(&image).tag == Some("latest") && image_ref(&image).digest.is_none() {
                cx.report(
                    node,
                    format!(
                        "`{image}` follows the `latest` tag, so each build may start from a different image"
                    ),
                )
                .note("name a version tag, and a digest for builds that must repeat")
                .emit();
            }
        }
    }
);

rule!(
    BaseImageUntagged,
    "base-image-untagged",
    Tier::Recommended,
    Level::Warning,
    &["maintainability"],
    "A stage starts from an image named without a tag, which means its `latest` tag",
    |cx| {
        for (node, image) in external_bases(cx) {
            let parts = image_ref(&image);
            if parts.tag.is_none() && parts.digest.is_none() {
                cx.report(
                    node,
                    format!(
                        "`{image}` has no tag, so it is `{}:latest` and changes with each release",
                        parts.name
                    ),
                )
                .note("name a version tag")
                .emit();
            }
        }
    }
);

rule!(
    BaseImageWithoutDigest,
    "base-image-without-digest",
    Tier::Strict,
    Level::Note,
    &["security", "cwe-1357"],
    "A stage starts from an image named by tag alone, which its publisher can point at other content",
    |cx| {
        for (node, image) in external_bases(cx) {
            let parts = image_ref(&image);
            if parts.digest.is_none() && parts.tag.is_some_and(|t| t != "latest") {
                cx.report(node, format!("`{image}` is named by a tag, which can be moved to another image"))
                    .note("add the digest, `image:tag@sha256:...`, to build from exactly this image")
                    .emit();
            }
        }
    }
);

rule!(
    FixedPlatform,
    "fixed-platform",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "A FROM instruction fixes the platform of its stage to one architecture",
    |cx| {
        for from in cx.nodes_of(FROM_INSTR) {
            for (name, value, flag) in flags(from) {
                if name == "platform" && !value.contains('$') && !value.is_empty() {
                    debug_assert_eq!(flag.kind(), FLAG);
                    cx.report(
                        flag,
                        format!("the stage always builds for `{value}`, whatever platform the build targets"),
                    )
                    .note("use `--platform=$BUILDPLATFORM` or `$TARGETPLATFORM`, or leave it out")
                    .emit();
                }
            }
        }
    }
);

#[cfg(test)]
mod tests {
    use super::image_ref;

    #[test]
    fn references_split_into_parts() {
        let r = image_ref("registry:5000/team/app:1.2@sha256:ab");
        assert_eq!((r.name, r.tag, r.digest), ("registry:5000/team/app", Some("1.2"), Some("sha256:ab")));
        let r = image_ref("registry:5000/team/app");
        assert_eq!((r.name, r.tag), ("registry:5000/team/app", None));
    }
}
