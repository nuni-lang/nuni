//! Records: rows of fields sorted by field rank, flattened through their extensions, with
//! repeated fields merged, and unified segment by segment (Elm's `unifyRecord`).

use super::*;

impl Infer<'_> {
    /// A record's whole row as one range of fields (sorted by rank) and the row's end. A row
    /// continued through extensions is merged into one range and stored back (the same type),
    /// so it is merged once.
    pub(super) fn flatten(&mut self, v: u32, depth: u32) -> Result<(u32, u32, u32), Fail> {
        let r = self.find(v);
        let Content::Record(start, len, ext) = self.content[r as usize] else {
            return Ok((0, 0, r));
        };
        let mut tail = self.find(ext);
        if !matches!(self.content[tail as usize], Content::Record(..)) {
            return Ok((start, len, tail));
        }
        let mut fields: Vec<(Symbol, u32)> =
            self.fpool[start as usize..(start + len) as usize].to_vec();
        let mut steps = depth;
        while let Content::Record(s2, l2, e2) = self.content[tail as usize] {
            steps += 1;
            if steps >= MAX_TYPE_DEPTH {
                return Err(Fail::TooDeep);
            }
            fields.extend_from_slice(&self.fpool[s2 as usize..(s2 + l2) as usize]);
            tail = self.find(e2);
        }
        self.work += fields.len() as u64;
        // Outer segments first, and the sort is stable: a field a row repeats through its
        // extension keeps its outer occurrence (`gatherFields`, `Map.union` is left-biased).
        fields.sort_by_key(|&(f, _)| self.rank(f));
        fields.dedup_by_key(|&mut (f, _)| f);
        let fields_ground = fields.iter().all(|&(_, x)| {
            let x = self.find(x);
            self.ground[x as usize]
        });
        let start = self.fpool.len() as u32;
        let len = fields.len() as u32;
        self.fpool.extend(fields);
        self.content[r as usize] = Content::Record(start, len, tail);
        self.fields_ground[r as usize] = fields_ground;
        Ok((start, len, tail))
    }

    /// The segments of a record's row (each a sorted range of fields) and the row's end,
    /// walked without merging them.
    pub(super) fn segments(
        &mut self,
        v: u32,
        out: &mut Vec<(u32, u32, bool)>,
        depth: u32,
    ) -> Result<u32, Fail> {
        let first = out.len();
        let mut nodes = std::mem::take(&mut self.seg_nodes);
        nodes.clear();
        let mut r = self.find(v);
        let mut steps = depth;
        while let Content::Record(start, len, ext) = self.content[r as usize] {
            out.push((start, len, self.fields_ground[r as usize]));
            nodes.push(r);
            r = self.find(ext);
            steps += 1;
            if steps >= MAX_TYPE_DEPTH {
                return Err(Fail::TooDeep);
            }
        }
        // A field repeated through an extension (`{ { s | x } | x }`, as phantom-type builders
        // make): merged once by `flatten`, which keeps the outer one. Each pair of segments is
        // checked from its smaller side.
        if out.len() - first > 1 && self.repeats(first, out) {
            self.seg_nodes = nodes;
            out.truncate(first);
            let (start, len, tail) = self.flatten(v, depth)?;
            let head = self.find(v);
            out.push((start, len, self.fields_ground[head as usize]));
            return Ok(tail);
        }
        self.compact_row(&mut nodes, first, out);
        self.seg_nodes = nodes;
        Ok(r)
    }

    /// Keeps a row's segment count logarithmic, as a binary counter does: while the last
    /// segment is at least as long as the one before it, the two (disjoint, sorted by rank)
    /// are merged into one range on the earlier node, which stands for the same row. A row
    /// grown one field access at a time then has O(log n) segments, each field is copied
    /// O(log n) times, and unifying with it costs O(log n) per field instead of O(n). The
    /// copies are counted as work. A ground node, and a range of ground fields, are never
    /// rewritten or copied.
    pub(super) fn compact_row(
        &mut self,
        nodes: &mut Vec<u32>,
        first: usize,
        out: &mut Vec<(u32, u32, bool)>,
    ) {
        while nodes.len() >= 2 {
            let n = nodes.len();
            let ((ps, pl, pfg), (qs, ql, qfg)) = (out[first + n - 2], out[first + n - 1]);
            let (p, q) = (nodes[n - 2], nodes[n - 1]);
            // A range of ground fields is shared by every instance (an alias's, an
            // interface's): copying it would be per use, so it is never merged.
            if ql < pl || pfg || qfg || self.ground[p as usize] {
                break;
            }
            let Content::Record(_, _, ext) = self.content[q as usize] else { break };
            self.work += u64::from(pl + ql);
            let start = self.fpool.len() as u32;
            let (mut i, mut j) = (ps, qs);
            while i < ps + pl || j < qs + ql {
                let take_p = j >= qs + ql
                    || (i < ps + pl
                        && self.rank(self.fpool[i as usize].0)
                            < self.rank(self.fpool[j as usize].0));
                let k = if take_p { &mut i } else { &mut j };
                let entry = self.fpool[*k as usize];
                *k += 1;
                self.fpool.push(entry);
            }
            let fg = pfg && qfg;
            self.content[p as usize] = Content::Record(start, pl + ql, ext);
            self.fields_ground[p as usize] = fg;
            out[first + n - 2] = (start, pl + ql, fg);
            out.truncate(first + n - 1);
            nodes.pop();
        }
    }

    /// Whether two of a row's segments (`out[first..]`) share a field. The fields of every
    /// segment but the longest are marked by rank in this pass's epoch (a repeat among them
    /// shows at once), and each is looked up in the longest by binary search: the cost is the
    /// shorter segments' size times log n, so a long shared range (an alias's, an
    /// interface's) is never scanned, and a row grown one access at a time is not checked
    /// pairwise (cubic). The pass is counted as work.
    pub(super) fn repeats(&mut self, first: usize, out: &[(u32, u32, bool)]) -> bool {
        let segs = &out[first..];
        let Some(longest) = (0..segs.len()).max_by_key(|&i| segs[i].1) else { return false };
        let (ls, ll, _) = segs[longest];
        self.field_epoch += 1;
        if self.field_mark.len() < self.field_rank.len() {
            self.field_mark.resize(self.field_rank.len(), 0);
        }
        for (si, &(start, len, _)) in segs.iter().enumerate() {
            if si == longest {
                continue;
            }
            self.work += u64::from(len);
            for k in start..start + len {
                let rk = self.rank(self.fpool[k as usize].0);
                let Some(mark) = self.field_mark.get_mut(rk as usize) else { return true };
                if *mark == self.field_epoch {
                    return true;
                }
                *mark = self.field_epoch;
                let big = &self.fpool[ls as usize..(ls + ll) as usize];
                if big.binary_search_by_key(&rk, |&(g, _)| self.rank(g)).is_ok() {
                    return true;
                }
            }
        }
        false
    }

    /// The larger row's fields not hit, as record nodes over sub-ranges of its segments
    /// (nothing copied), ending in `tail`.
    pub(super) fn row_rest(
        &mut self,
        segs: &[(u32, u32, bool)],
        hits: &[Vec<u32>],
        tail: u32,
    ) -> u32 {
        let mut t = tail;
        for (&(start, len, fg), hit) in segs.iter().zip(hits).rev() {
            let mut end = len;
            for &h in hit.iter().rev() {
                if end > h + 1 {
                    t = self.sub_record(start + h + 1, end - h - 1, t, fg);
                }
                end = h;
            }
            if end > 0 {
                t = self.sub_record(start, end, t, fg);
            }
        }
        t
    }

    /// Records unify as rows (`Unify.hs` `unifyRecord`): the rows' ends first, then the shared
    /// fields in name order, every one tried. The shared fields are found from the smaller
    /// side by binary search in each segment of the larger; the larger side's own fields stay
    /// sub-ranges of its segments, so a merge costs the smaller side.
    pub(super) fn unify_record(&mut self, a: u32, b: u32, depth: u32) -> Result<(), Fail> {
        let (raw_a, raw_b) = (self.content[a as usize], self.content[b as usize]);
        // The same leading fields (instances of one shared range): only the rest of the rows
        // differ, so nothing is searched.
        let ground = self.ground[a as usize] || self.ground[b as usize];
        if let (Content::Record(sa, la, ea), Content::Record(sb, lb, eb)) = (raw_a, raw_b)
            && (sa, la) == (sb, lb)
        {
            if !ground {
                self.link(a, b);
            }
            self.unify(ea, eb, depth + 1)?;
            if ground {
                self.link(a, b);
            }
            return Ok(());
        }
        let (level_a, level_b) = (self.level[a as usize], self.level[b as usize]);
        let (mut segs_a, mut segs_b) = (Vec::new(), Vec::new());
        let ta = self.segments(a, &mut segs_a, depth)?;
        let tb = self.segments(b, &mut segs_b, depth)?;
        let total =
            |segs: &[(u32, u32, bool)]| segs.iter().map(|&(_, l, _)| u64::from(l)).sum::<u64>();
        let (la, lb) = (total(&segs_a), total(&segs_b));
        let root_is_a = self.ground[a as usize];
        let (fga, fgb) = (self.fields_ground[a as usize], self.fields_ground[b as usize]);
        // (Against a ground row, linked only on success: see `unify_members`.)
        if !ground {
            self.link(a, b);
        }
        let a_small = la <= lb;
        let (small_segs, large_segs) =
            if a_small { (&segs_a, &segs_b) } else { (&segs_b, &segs_a) };
        let mut small: Vec<(Symbol, u32)> = small_segs
            .iter()
            .flat_map(|&(s, l, _)| self.fpool[s as usize..(s + l) as usize].iter().copied())
            .collect();
        if small_segs.len() > 1 {
            small.sort_by_key(|&(f, _)| self.rank(f));
        }
        self.work += small.len() as u64 * large_segs.len() as u64;
        let mut shared: Vec<(u32, u32)> = Vec::new();
        let mut uniq_small: Vec<(Symbol, u32)> = Vec::new();
        let mut hits: Vec<Vec<u32>> = vec![Vec::new(); large_segs.len()];
        for &(f, v) in &small {
            let rk = self.rank(f);
            let found = large_segs.iter().enumerate().find_map(|(si, &(s, l, _))| {
                let seg = &self.fpool[s as usize..(s + l) as usize];
                seg.binary_search_by_key(&rk, |&(g, _)| self.rank(g))
                    .ok()
                    .map(|j| (si, j, seg[j].1))
            });
            match found {
                Some((si, j, w)) => {
                    shared.push((v, w));
                    hits[si].push(j as u32);
                }
                None => uniq_small.push((f, v)),
            }
        }
        let large_total = if a_small { lb } else { la };
        let large_unique = large_total > shared.len() as u64;
        let (u1, u2) = if a_small {
            (!uniq_small.is_empty(), large_unique)
        } else {
            (large_unique, !uniq_small.is_empty())
        };
        let large_segs = large_segs.clone();
        // Side `mine` (true: a) own fields over `tail`.
        let mut rest = |inf: &mut Self, mine: bool, tail: u32| {
            if mine == a_small {
                inf.record(std::mem::take(&mut uniq_small), tail)
            } else {
                inf.row_rest(&large_segs, &hits, tail)
            }
        };
        // When one side's fields are all the other's, either side's own row (its end now
        // bound) is the merged one: the one with a shared ground range is kept, so the next
        // instance of it unifies by range (above).
        let merged = match (u1, u2) {
            (false, false) => {
                self.unify(ta, tb, depth + 1)?;
                None
            }
            (false, true) => {
                let sub = rest(self, false, tb);
                self.unify(ta, sub, depth + 1)?;
                (fga && !fgb).then_some((raw_a, true))
            }
            (true, false) => {
                let sub = rest(self, true, ta);
                self.unify(sub, tb, depth + 1)?;
                if fgb && !fga { Some((raw_b, true)) } else { Some((raw_a, fga)) }
            }
            (true, true) => {
                let ext = self.fresh(Content::Flex(None));
                let sub1 = rest(self, true, ext);
                let sub2 = rest(self, false, ext);
                self.unify(ta, sub2, depth + 1)?;
                self.unify(sub1, tb, depth + 1)?;
                // Every field: the larger side's own row, its end now bound to the smaller
                // side's own fields (no segment rebuilt).
                if a_small { Some((raw_b, fgb)) } else { Some((raw_a, fga)) }
            }
        };
        let mut failed = None;
        for (x, y) in shared {
            if let Err(f) = self.unify(x, y, depth + 1) {
                failed.get_or_insert(f);
            }
        }
        if let Some(f) = failed {
            return Err(f);
        }
        if ground {
            self.link(a, b);
        }
        let root = if root_is_a { a } else { b };
        if let Some((content, fields_ground)) = merged
            && !self.ground[root as usize]
        {
            self.content[root as usize] = content;
            self.fields_ground[root as usize] = fields_ground;
        }
        // The merged row's own fields came from one side only: if the other was at a lower
        // level, they are lowered to it too (pairs of shared fields were, by their unifying).
        if !self.ground[root as usize] && (level_a != level_b) {
            let lvl = level_a.min(level_b);
            self.new_walk();
            self.lower(root, lvl, depth, true)?;
        }
        Ok(())
    }
}
