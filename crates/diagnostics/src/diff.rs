//! Unified diffs of texts, for showing fixes.
//!
//! Lines are compared with the algorithm of Myers, after the common start and end are set
//! aside, so the cost grows with the size of the change rather than of the file. The output
//! follows the unified format of `diff -u` and `git diff`, including the marker for a last
//! line without a line break, so it can be applied with `patch` or `git apply`.

use std::fmt::Write as _;

use crate::{Edit, EditError, LineIndex, Span, apply_edits};

/// A unified diff of `old` and `new` with headers for `path`, or an empty string when the
/// texts are equal. `context` is the number of unchanged lines shown around each change.
#[must_use]
pub fn unified_diff(path: &str, old: &str, new: &str, context: usize) -> String {
    let hunks = hunks(old, new, context, 0);
    if hunks.is_empty() {
        return hunks;
    }
    format!("--- a/{path}\n+++ b/{path}\n{hunks}")
}

/// The hunks of the change that `edits` make to `text`, without file headers, with
/// `context` unchanged lines around them. Only the lines the edits touch are compared, and
/// only they and their context are copied, so a diff costs the size of the change, not of
/// the file.
///
/// # Errors
///
/// If the edits cannot be applied to the text.
pub fn edit_hunks(text: &str, edits: &[Edit], context: usize) -> Result<String, EditError> {
    edit_hunks_in(text, None, edits, context)
}

/// [`edit_hunks`] with the [`LineIndex`] of `text`, which numbers the lines of the hunks
/// without counting the lines before them.
///
/// # Errors
///
/// If the edits cannot be applied to the text.
pub fn edit_hunks_indexed(
    text: &str,
    index: &LineIndex,
    edits: &[Edit],
    context: usize,
) -> Result<String, EditError> {
    edit_hunks_in(text, Some(index), edits, context)
}

fn edit_hunks_in(
    text: &str,
    index: Option<&LineIndex>,
    edits: &[Edit],
    context: usize,
) -> Result<String, EditError> {
    let (Some(first), Some(last)) =
        (edits.iter().map(|e| e.span.start).min(), edits.iter().map(|e| e.span.end).max())
    else {
        // Applied anyway, to report edits that do not fit the text.
        apply_edits(text, edits)?;
        return Ok(String::new());
    };
    if last as usize > text.len()
        || !text.is_char_boundary(first as usize)
        || !text.is_char_boundary(last as usize)
    {
        // Out of the text or within a character: the error of applying them.
        apply_edits(text, edits)?;
    }
    // The lines from the one holding the first edit to the one holding the last, whole.
    let start = text[..first as usize].rfind('\n').map_or(0, |i| i + 1);
    let end = text[last as usize..].find('\n').map_or(text.len(), |i| last as usize + i + 1);
    let skipped = match index {
        Some(index) => index.line_column(u32::try_from(start).unwrap_or(u32::MAX)).0 as usize,
        None => text[..start].bytes().filter(|b| *b == b'\n').count(),
    };
    // Context lines are taken from the whole text, so they may lie outside the edited lines.
    let before = context.min(skipped);
    let context_start = nth_line_start_from_end(&text[..start], before);
    let after = text[end..].split_inclusive('\n').take(context).map(str::len).sum::<usize>();
    // The edits lie within the window, and the text after them is the same in both.
    let window = &text[context_start..end + after];
    let shift = u32::try_from(context_start).unwrap_or(u32::MAX);
    let moved: Vec<Edit> = edits
        .iter()
        .map(|e| Edit {
            span: Span::new(e.span.start - shift, e.span.end - shift),
            replacement: e.replacement.clone(),
        })
        .collect();
    let Ok(new) = apply_edits(window, &moved) else {
        // The error as the whole text gives it, with its offsets.
        return apply_edits(text, edits).map(|_| String::new());
    };
    Ok(hunks(window, &new, context, skipped - before))
}

/// The offset where the `n`-th line from the end of `text` starts; `text` ends with a line
/// break or is empty.
fn nth_line_start_from_end(text: &str, n: usize) -> usize {
    let mut at = text.len();
    for _ in 0..n {
        at = text[..at.saturating_sub(1)].rfind('\n').map_or(0, |i| i + 1);
    }
    at
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Equal,
    Delete,
    Insert,
}

/// The hunks between two texts whose first lines are line `offset + 1` of the file.
fn hunks(old: &str, new: &str, context: usize, offset: usize) -> String {
    let a: Vec<&str> = old.split_inclusive('\n').collect();
    let b: Vec<&str> = new.split_inclusive('\n').collect();
    let ops = diff_lines(&a, &b);
    // Positions of changed operations, grouped when the unchanged run between them is short.
    let changed: Vec<usize> = (0..ops.len()).filter(|&i| ops[i] != Op::Equal).collect();
    let mut out = String::new();
    let mut group_start = 0;
    while group_start < changed.len() {
        let mut group_end = group_start;
        while group_end + 1 < changed.len() && changed[group_end + 1] - changed[group_end] <= 2 * context + 1
        {
            group_end += 1;
        }
        let from = changed[group_start].saturating_sub(context);
        let to = (changed[group_end] + context + 1).min(ops.len());
        write_hunk(&mut out, &ops, &a, &b, from, to, offset);
        group_start = group_end + 1;
    }
    out
}

fn write_hunk(out: &mut String, ops: &[Op], a: &[&str], b: &[&str], from: usize, to: usize, offset: usize) {
    // Line numbers of the first operation of the hunk in both texts.
    let (mut i, mut j) = (0, 0);
    for op in &ops[..from] {
        match op {
            Op::Equal => (i, j) = (i + 1, j + 1),
            Op::Delete => i += 1,
            Op::Insert => j += 1,
        }
    }
    let old_count = ops[from..to].iter().filter(|op| **op != Op::Insert).count();
    let new_count = ops[from..to].iter().filter(|op| **op != Op::Delete).count();
    let range = |start: usize, count: usize| {
        // An empty range names the line before it, as `diff -u` does.
        let first = if count == 0 { start + offset } else { start + offset + 1 };
        if count == 1 { first.to_string() } else { format!("{first},{count}") }
    };
    let _ = writeln!(out, "@@ -{} +{} @@", range(i, old_count), range(j, new_count));
    for op in &ops[from..to] {
        let (mark, line) = match op {
            Op::Equal => (' ', a[i]),
            Op::Delete => ('-', a[i]),
            Op::Insert => ('+', b[j]),
        };
        match op {
            Op::Equal => (i, j) = (i + 1, j + 1),
            Op::Delete => i += 1,
            Op::Insert => j += 1,
        }
        out.push(mark);
        out.push_str(line);
        if !line.ends_with('\n') {
            out.push_str("\n\\ No newline at end of file\n");
        }
    }
}

/// The shortest sequence of operations that turns `a` into `b`: deletions before
/// insertions within each change, as diff tools print them.
fn diff_lines(a: &[&str], b: &[&str]) -> Vec<Op> {
    let prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let suffix = a[prefix..].iter().rev().zip(b[prefix..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (a_mid, b_mid) = (&a[prefix..a.len() - suffix], &b[prefix..b.len() - suffix]);
    let mut ops = vec![Op::Equal; prefix];
    ops.extend(myers(a_mid, b_mid));
    ops.extend(std::iter::repeat_n(Op::Equal, suffix));
    ops
}

// The names follow the description of the algorithm: texts `a` and `b` of lengths `n` and
// `m`, diagonals `k`, and in `v` the furthest `x` (and with it `y`) reached on each diagonal
// after `d` changes.
#[allow(clippy::many_single_char_names)]
fn myers(a: &[&str], b: &[&str]) -> Vec<Op> {
    let (n, m) = (a.len().cast_signed(), b.len().cast_signed());
    if n == 0 || m == 0 {
        let mut ops = vec![Op::Delete; a.len()];
        ops.extend(std::iter::repeat_n(Op::Insert, b.len()));
        return ops;
    }
    let max = n + m;
    let index = |k: isize| (k + max).cast_unsigned();
    let mut v = vec![0isize; 2 * max.cast_unsigned() + 2];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    'search: for d in 0..=max {
        trace.push(v.clone());
        for k in (-d..=d).step_by(2) {
            let mut x = if k == -d || (k != d && v[index(k - 1)] < v[index(k + 1)]) {
                v[index(k + 1)]
            } else {
                v[index(k - 1)] + 1
            };
            let mut y = x - k;
            while x < n && y < m && a[x.cast_unsigned()] == b[y.cast_unsigned()] {
                x += 1;
                y += 1;
            }
            v[index(k)] = x;
            if x >= n && y >= m {
                break 'search;
            }
        }
    }
    // Walk back through the recorded frontiers.
    let (mut x, mut y) = (n, m);
    let mut ops = Vec::new();
    for (d, v) in trace.iter().enumerate().skip(1).rev() {
        let d = d.cast_signed();
        let k = x - y;
        let previous_k = if k == -d || (k != d && v[index(k - 1)] < v[index(k + 1)]) { k + 1 } else { k - 1 };
        let previous_x = v[index(previous_k)];
        let previous_y = previous_x - previous_k;
        while x > previous_x && y > previous_y {
            ops.push(Op::Equal);
            x -= 1;
            y -= 1;
        }
        ops.push(if x == previous_x { Op::Insert } else { Op::Delete });
        (x, y) = (previous_x, previous_y);
    }
    while x > 0 && y > 0 {
        ops.push(Op::Equal);
        x -= 1;
        y -= 1;
    }
    ops.reverse();
    group_changes(&ops)
}

/// Within every run of changes, deletions first.
fn group_changes(ops: &[Op]) -> Vec<Op> {
    let mut out = Vec::with_capacity(ops.len());
    let mut i = 0;
    while i < ops.len() {
        if ops[i] == Op::Equal {
            out.push(Op::Equal);
            i += 1;
            continue;
        }
        let end = ops[i..].iter().position(|op| *op == Op::Equal).map_or(ops.len(), |p| i + p);
        let deletions = ops[i..end].iter().filter(|op| **op == Op::Delete).count();
        out.extend(std::iter::repeat_n(Op::Delete, deletions));
        out.extend(std::iter::repeat_n(Op::Insert, end - i - deletions));
        i = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{edit_hunks, edit_hunks_indexed, hunks, nth_line_start_from_end, unified_diff};
    use crate::{Edit, EditError, LineIndex, Span, apply_edits};

    #[test]
    fn a_changed_line_with_context() {
        let old = "a\nb\nc\nd\ne\n";
        let new = "a\nb\nC\nd\ne\n";
        assert_eq!(unified_diff("f", old, new, 1), "--- a/f\n+++ b/f\n@@ -2,3 +2,3 @@\n b\n-c\n+C\n d\n");
        assert_eq!(unified_diff("f", old, old, 3), "");
    }

    #[test]
    fn removed_and_added_lines_name_the_line_before() {
        assert_eq!(unified_diff("f", "a\nb\nc\n", "a\nc\n", 0), "--- a/f\n+++ b/f\n@@ -2 +1,0 @@\n-b\n");
        assert_eq!(unified_diff("f", "a\nc\n", "a\nb\nc\n", 0), "--- a/f\n+++ b/f\n@@ -1,0 +2 @@\n+b\n");
        assert_eq!(unified_diff("f", "", "x\n", 3), "--- a/f\n+++ b/f\n@@ -0,0 +1 @@\n+x\n");
    }

    #[test]
    fn distant_changes_are_separate_hunks_and_near_ones_merge() {
        let with = |changed: &[usize]| -> String {
            (1..=20).map(|i| i.to_string() + if changed.contains(&i) { "!\n" } else { "\n" }).collect()
        };
        let old = with(&[]);
        let new = with(&[3, 17]);
        let diff = unified_diff("f", &old, &new, 2);
        assert_eq!(diff.matches("@@ -").count(), 2, "{diff}");
        let near = with(&[3, 6]);
        assert_eq!(unified_diff("f", &old, &near, 2).matches("@@ -").count(), 1);
    }

    #[test]
    fn a_missing_final_line_break_is_marked() {
        assert_eq!(
            unified_diff("f", "a\nb", "a\nc", 1),
            "--- a/f\n+++ b/f\n@@ -1,2 +1,2 @@\n a\n-b\n\\ No newline at end of file\n+c\n\\ No newline at end of file\n"
        );
    }

    #[test]
    fn edit_hunks_number_lines_of_the_whole_file() {
        let text = "one\ntwo\nthree x\nfour\nfive\n";
        let at = u32::try_from(text.find('x').unwrap()).unwrap();
        let edits = [Edit { span: Span::new(at - 1, at + 1), replacement: String::new() }];
        assert_eq!(edit_hunks(text, &edits, 0).unwrap(), "@@ -3 +3 @@\n-three x\n+three\n");
        assert_eq!(edit_hunks(text, &edits, 1).unwrap(), "@@ -2,3 +2,3 @@\n two\n-three x\n+three\n four\n");
        let line = u32::try_from(text.find("four\n").unwrap()).unwrap();
        let removal = [Edit { span: Span::new(line, line + 5), replacement: String::new() }];
        assert_eq!(edit_hunks(text, &removal, 0).unwrap(), "@@ -4 +3,0 @@\n-four\n");
        assert_eq!(edit_hunks(text, &[], 0).unwrap(), "");
    }

    /// The hunks as they were made before only the edited lines were copied: from the edits
    /// applied to the whole text.
    fn whole_text_hunks(text: &str, edits: &[Edit], context: usize) -> Result<String, EditError> {
        let new = apply_edits(text, edits)?;
        let (Some(first), Some(last)) =
            (edits.iter().map(|e| e.span.start).min(), edits.iter().map(|e| e.span.end).max())
        else {
            return Ok(String::new());
        };
        let start = text[..first as usize].rfind('\n').map_or(0, |i| i + 1);
        let end = text[last as usize..].find('\n').map_or(text.len(), |i| last as usize + i + 1);
        let growth = new.len().cast_signed() - text.len().cast_signed();
        let new_end = (end.cast_signed() + growth).cast_unsigned();
        let skipped = text[..start].bytes().filter(|b| *b == b'\n').count();
        let before = text[..start].split_inclusive('\n').count().min(context);
        let context_start = nth_line_start_from_end(&text[..start], before);
        let after_old = text[end..].split_inclusive('\n').take(context).map(str::len).sum::<usize>();
        let after_new = new[new_end..].split_inclusive('\n').take(context).map(str::len).sum::<usize>();
        Ok(hunks(
            &text[context_start..end + after_old],
            &new[context_start..new_end + after_new],
            context,
            skipped - before,
        ))
    }

    #[test]
    fn hunks_of_the_edited_lines_are_those_of_the_whole_text() {
        tx0_testkit::check("hunks of the edited lines", 2000, |g| {
            let text = g.string_of(0..=60, "ab\n\n x\u{e9}");
            let mut edits = Vec::new();
            for _ in 0..g.int_in(0..=3usize) {
                let mut a = g.int_in(0..=text.len());
                let mut b = g.int_in(0..=text.len());
                if a > b {
                    std::mem::swap(&mut a, &mut b);
                }
                let span = Span::new(u32::try_from(a).unwrap(), u32::try_from(b).unwrap());
                edits.push(Edit { span, replacement: g.string_of(0..=6, "c\n") });
            }
            let context = g.int_in(0..=3usize);
            let expected = whole_text_hunks(&text, &edits, context);
            if expected.is_err() || edits.iter().any(|e| !text.is_char_boundary(e.span.start as usize)) {
                assert_eq!(
                    edit_hunks(&text, &edits, context).is_err(),
                    expected.is_err(),
                    "{text:?} {edits:?}"
                );
                return;
            }
            assert_eq!(edit_hunks(&text, &edits, context), expected, "{text:?} {edits:?}");
            let index = LineIndex::new(&text);
            assert_eq!(edit_hunks_indexed(&text, &index, &edits, context), expected, "{text:?} {edits:?}");
        });
    }

    /// Applies hunks as `patch` does, checking every context and removed line.
    fn apply(old: &str, hunks: &str) -> String {
        let lines: Vec<&str> = old.split_inclusive('\n').collect();
        let mut out = String::new();
        let mut next = 0;
        let mut body = hunks.lines().peekable();
        while let Some(header) = body.next() {
            let old_range = header.strip_prefix("@@ -").unwrap().split(' ').next().unwrap();
            let (start, count) = old_range.split_once(',').map_or_else(
                || (old_range.parse::<usize>().unwrap(), 1),
                |(s, c)| (s.parse().unwrap(), c.parse::<usize>().unwrap()),
            );
            let first = if count == 0 { start } else { start - 1 };
            for line in &lines[next..first] {
                out.push_str(line);
            }
            next = first;
            while let Some(line) = body.peek().copied().filter(|l| !l.starts_with("@@ ")) {
                body.next();
                let no_newline = body.peek() == Some(&"\\ No newline at end of file");
                if no_newline {
                    body.next();
                }
                let text = format!("{}{}", &line[1..], if no_newline { "" } else { "\n" });
                if line.starts_with('+') {
                    out.push_str(&text);
                } else {
                    assert_eq!(lines[next], text, "context and removed lines match the old text");
                    next += 1;
                    if line.starts_with(' ') {
                        out.push_str(&text);
                    }
                }
            }
        }
        for line in &lines[next..] {
            out.push_str(line);
        }
        out
    }

    #[test]
    fn diffs_apply_to_the_old_text_and_give_the_new_one() {
        tx0_testkit::for_each_seed(2_000, |seed| {
            let mut rng = tx0_testkit::Rng::new(seed);
            let pick = |rng: &mut tx0_testkit::Rng| {
                ["a\n", "b\n", "c\n", "d\n"][usize::try_from(rng.below(4)).unwrap()]
            };
            let mut old: String = (0..rng.below(12)).map(|_| pick(&mut rng)).collect();
            if rng.below(2) == 0 {
                old.push_str("end");
            }
            let mut new = String::new();
            for line in old.split_inclusive('\n') {
                match rng.below(6) {
                    0 => {}
                    1 => {
                        new.push_str(pick(&mut rng));
                        new.push_str(line);
                    }
                    2 => new.push_str(pick(&mut rng)),
                    _ => new.push_str(line),
                }
            }
            let context = usize::try_from(rng.below(4)).unwrap();
            let diff = unified_diff("f", &old, &new, context);
            let hunks = diff.split_once("+++ b/f\n").map_or("", |(_, h)| h);
            assert_eq!(apply(&old, hunks), new, "{diff}");
        });
    }
}
