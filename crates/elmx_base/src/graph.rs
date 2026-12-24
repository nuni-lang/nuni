//! Strongly connected components (Tarjan 1972), the one graph walk every phase shares:
//! canonicalization's definition order, alias recursion and `let` cycles, and the driver's
//! import cycles.
//!
//! Iterative, so a chain hundreds of thousands long cannot overflow the stack. Roots are taken
//! in index order and successors in list order, so the result depends only on the graph as
//! given: components come out dependencies first (every component after the ones it reaches),
//! each one's members in ascending order. Canonicalization's definition order, and so the order
//! of its diagnostics, is this order.

/// The components of a graph, flat: component `c`'s members are `members[starts[c]..
/// starts[c + 1]]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sccs {
    members: Vec<u32>,
    starts: Vec<u32>,
    /// Per component: whether one of its members has an edge to itself.
    self_loop: Vec<bool>,
}

impl Sccs {
    /// The number of components.
    pub fn len(&self) -> usize {
        self.self_loop.len()
    }

    /// Whether the graph had no vertices.
    pub fn is_empty(&self) -> bool {
        self.self_loop.is_empty()
    }

    /// Component `c`'s members, ascending.
    pub fn get(&self, c: usize) -> &[u32] {
        &self.members[self.starts[c] as usize..self.starts[c + 1] as usize]
    }

    /// The components, dependencies first.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &[u32]> + '_ {
        (0..self.len()).map(|c| self.get(c))
    }

    /// The cyclic components, dependencies first.
    pub fn cycles(&self) -> impl Iterator<Item = &[u32]> + '_ {
        (0..self.len()).filter(|&c| self.cyclic(c)).map(|c| self.get(c))
    }

    /// Whether component `c` is a cycle: more than one member, or a member with an edge to
    /// itself.
    pub fn cyclic(&self, c: usize) -> bool {
        self.get(c).len() > 1 || self.self_loop[c]
    }
}

/// The strongly connected components of the graph whose vertex `v` has the edges `edges[v]`
/// (each to a vertex below `edges.len()`).
pub fn sccs<E: AsRef<[u32]>>(edges: &[E]) -> Sccs {
    const UNSEEN: u32 = u32::MAX;
    let n = edges.len();
    let mut index = vec![UNSEEN; n];
    let mut low = vec![0u32; n];
    let mut on_stack = vec![false; n];
    let mut stack: Vec<u32> = Vec::new();
    let mut out = Sccs { members: Vec::with_capacity(n), starts: vec![0], self_loop: Vec::new() };
    let mut next = 0u32;
    // (vertex, position in its edge list): the walk's own stack.
    let mut call: Vec<(usize, usize)> = Vec::new();
    for root in 0..n {
        if index[root] != UNSEEN {
            continue;
        }
        call.push((root, 0));
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root as u32);
        on_stack[root] = true;
        while let Some(&mut (v, ref mut i)) = call.last_mut() {
            if let Some(&w) = edges[v].as_ref().get(*i) {
                *i += 1;
                let w = w as usize;
                if index[w] == UNSEEN {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w as u32);
                    on_stack[w] = true;
                    call.push((w, 0));
                } else if on_stack[w] {
                    low[v] = low[v].min(index[w]);
                }
                continue;
            }
            call.pop();
            if let Some(&(parent, _)) = call.last() {
                low[parent] = low[parent].min(low[v]);
            }
            if low[v] == index[v] {
                let start = out.members.len();
                let mut self_loop = false;
                loop {
                    let w = stack.pop().expect("v is on the stack");
                    on_stack[w as usize] = false;
                    self_loop |= edges[w as usize].as_ref().contains(&w);
                    out.members.push(w);
                    if w as usize == v {
                        break;
                    }
                }
                out.members[start..].sort_unstable();
                out.starts.push(out.members.len() as u32);
                out.self_loop.push(self_loop);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn components(s: &Sccs) -> Vec<Vec<u32>> {
        s.iter().map(<[u32]>::to_vec).collect()
    }

    #[test]
    fn dependencies_come_first_and_self_loops_are_cycles() {
        // 0 -> 1 -> 2 -> 1, 3 -> 3, 4 alone.
        let s = sccs(&[vec![1], vec![2], vec![1], vec![3], vec![]]);
        assert_eq!(components(&s), [vec![1, 2], vec![0], vec![3], vec![4]]);
        let cyclic: Vec<bool> = (0..s.len()).map(|c| s.cyclic(c)).collect();
        assert_eq!(cyclic, [true, false, true, false]);
        assert_eq!(s.cycles().collect::<Vec<_>>(), [&[1, 2][..], &[3]]);
    }

    #[test]
    fn members_are_ascending_whatever_the_walk() {
        // 0 -> 2 -> 1 -> 0: popped 1, 2, 0.
        let s = sccs(&[vec![2], vec![0], vec![1]]);
        assert_eq!(components(&s), [vec![0, 1, 2]]);
    }

    #[test]
    fn long_chains_need_no_recursion() {
        let n = 200_000u32;
        let chain: Vec<Vec<u32>> =
            (0..n).map(|i| if i + 1 < n { vec![i + 1] } else { vec![] }).collect();
        let s = sccs(&chain);
        assert_eq!(s.len(), n as usize);
        assert_eq!(s.get(0), [n - 1]);
        let ring: Vec<Vec<u32>> = (0..n).map(|i| vec![(i + 1) % n]).collect();
        let s = sccs(&ring);
        assert_eq!(s.len(), 1);
        assert!(s.cyclic(0));
    }
}
