use tx0_rule::Context;

use super::regex::{Group, Node, Sites, walk};

rule! {
    /// `preg_replace('/(\d+)-(\d+)/', '$2.$3', $s)` refers to a third group that the
    /// pattern does not have. PHP replaces such a reference with nothing, without a warning,
    /// so part of the intended result silently goes missing; the reference usually outlived
    /// a group that was removed or merged.
    ///
    /// Reported is a reference `$n`, `${n}` or `\n` in the replacement of `preg_replace`
    /// whose number is higher than the number of capturing groups of the pattern.
    RegexReplacementMissingGroup,
    "regex-replacement-missing-group",
    Recommended,
    Warning,
    ["bug"],
    "the replacement of preg_replace refers to a group that the pattern does not have, which PHP replaces with nothing",
}

/// The numbers of the groups that a replacement refers to.
fn references(replacement: &str) -> Vec<u32> {
    let bytes = replacement.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'\\' && matches!(bytes.get(i + 1), Some(b'\\' | b'$')) {
            i += 2;
            continue;
        }
        if c == b'$' || c == b'\\' {
            let braced = c == b'$' && bytes.get(i + 1) == Some(&b'{');
            let start = i + 1 + usize::from(braced);
            let digits: Vec<u32> = bytes[start.min(bytes.len())..]
                .iter()
                .take(2)
                .take_while(|b| b.is_ascii_digit())
                .map(|b| u32::from(b - b'0'))
                .collect();
            if !digits.is_empty() && (!braced || bytes.get(start + digits.len()) == Some(&b'}')) {
                out.push(digits.iter().fold(0, |n, d| n * 10 + d));
                i = start + digits.len();
                continue;
            }
        }
        i += 1;
    }
    out
}

fn check(cx: &mut Context<'_>) {
    let sites: std::rc::Rc<Sites> = super::regex::sites(cx);
    let mut found = Vec::new();
    for site in &sites.0 {
        let (Some(root), Some((node, replacement))) = (site.tree(), &site.replacement) else { continue };
        let mut groups = 0;
        let mut named = false;
        walk(root, &mut |n, _| {
            if let Node::Group(Group::Capturing(number, name), _) = n {
                groups = groups.max(*number);
                named |= name.is_some();
            }
        });
        if named && site.has('J') {
            continue;
        }
        if let Some(number) = references(replacement).into_iter().find(|&n| n > groups) {
            found.push((*node, number, groups));
        }
    }
    let tree = cx.tree();
    for (node, number, groups) in found {
        let have = match groups {
            0 => "no groups".to_owned(),
            1 => "one group".to_owned(),
            n => format!("{n} groups"),
        };
        cx.report(
            tree.node(node),
            format!("the replacement refers to group {number}, but the pattern has {have}"),
        )
        .note("PHP replaces a reference to a missing group with nothing")
        .emit();
    }
}

#[cfg(test)]
mod tests {
    use super::references;

    #[test]
    fn reads_references() {
        assert_eq!(references("$1-${2}x\\3"), vec![1, 2, 3]);
        assert_eq!(references("\\\\1 $ ${x} $12"), vec![12]);
        assert_eq!(references("$123"), vec![12]);
        assert_eq!(references("\\$1 \\\\2 \\\\\\3"), vec![3]);
    }
}
