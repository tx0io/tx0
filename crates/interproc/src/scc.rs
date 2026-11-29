//! Strongly connected components of a graph given by successor lists.

/// Calls `emit` with the members of each strongly connected component of the graph on
/// the nodes `0..n` for which `live` holds, callees first: every component comes after
/// the components it reaches. Roots are taken in increasing order and successors in the
/// order `successors` gives them, so the result depends only on the graph. Members come in
/// the order Tarjan's algorithm pops them; `emit` may reorder them in place. Successors
/// that are not live or not below `n` are skipped.
///
/// Iterative, so deep call chains do not overflow the stack.
///
/// # Panics
///
/// If `n` does not fit in a `u32`.
pub fn components<'a>(
    n: usize,
    live: impl Fn(u32) -> bool,
    successors: impl Fn(u32) -> &'a [u32],
    mut emit: impl FnMut(&mut Vec<u32>),
) {
    let mut index = vec![u32::MAX; n];
    let mut low = vec![0u32; n];
    let mut on_stack = vec![false; n];
    let mut stack: Vec<u32> = Vec::new();
    let mut frames: Vec<(u32, usize)> = Vec::new();
    let mut group: Vec<u32> = Vec::new();
    let mut next = 0u32;
    for root in 0..u32::try_from(n).expect("ids fit u32") {
        if !live(root) || index[root as usize] != u32::MAX {
            continue;
        }
        index[root as usize] = next;
        low[root as usize] = next;
        next += 1;
        stack.push(root);
        on_stack[root as usize] = true;
        frames.push((root, 0));
        while let Some(frame) = frames.last_mut() {
            let v = frame.0;
            if let Some(&w) = successors(v).get(frame.1) {
                frame.1 += 1;
                if w as usize >= n || !live(w) {
                    continue;
                }
                if index[w as usize] == u32::MAX {
                    index[w as usize] = next;
                    low[w as usize] = next;
                    next += 1;
                    stack.push(w);
                    on_stack[w as usize] = true;
                    frames.push((w, 0));
                } else if on_stack[w as usize] {
                    low[v as usize] = low[v as usize].min(index[w as usize]);
                }
                continue;
            }
            frames.pop();
            if let Some(&(u, _)) = frames.last() {
                low[u as usize] = low[u as usize].min(low[v as usize]);
            }
            if low[v as usize] == index[v as usize] {
                group.clear();
                loop {
                    let w = stack.pop().expect("v is on the stack");
                    on_stack[w as usize] = false;
                    group.push(w);
                    if w == v {
                        break;
                    }
                }
                emit(&mut group);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::components;

    fn sccs(edges: &[Vec<u32>]) -> Vec<Vec<u32>> {
        let mut out = Vec::new();
        components(
            edges.len(),
            |_| true,
            |v| &edges[v as usize],
            |g| {
                g.sort_unstable();
                out.push(g.clone());
            },
        );
        out
    }

    #[test]
    fn callees_come_first_and_cycles_stay_together() {
        // 0 -> 1 -> 2 -> 1, 0 -> 3
        let edges = vec![vec![1, 3], vec![2], vec![1], vec![]];
        assert_eq!(sccs(&edges), vec![vec![1, 2], vec![3], vec![0]]);
    }

    #[test]
    fn successors_out_of_range_are_skipped() {
        let edges = vec![vec![7, 0], vec![0]];
        assert_eq!(sccs(&edges), vec![vec![0], vec![1]]);
    }
}
