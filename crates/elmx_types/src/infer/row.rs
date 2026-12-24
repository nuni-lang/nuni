//! Records as rows (Wand 1987; Rémy 1989): a record node holds a segment of fields, sorted
//! by field rank, and its extension: another record (the row continued), `{}`, a variable or
//! the poison type. Two rows unify as Elm's `unifyRecord` (`compiler/src/Type/Unify.hs:618`):
//! the fields only one side has extend the other side's end, and the shared fields unify
//! pairwise (`unifySharedFields`, `:653`). A field a row repeats through its extension keeps
//! its outer occurrence (`gatherFields`, `:682`).
//!
//! Unlike Elm, which gathers both rows into maps at every unification, a row stays segments:
//! the shared fields are found from the smaller side by binary search in the larger one's
//! segments, whose own fields stay sub-ranges of them (no copy), and a row grown one field at
//! a time is kept to O(log n) segments (`compact_row`). Shared ranges (an alias's, an
//! interface's) are never copied or scanned per use.

use super::*;

impl Infer<'_> {
    /// Unifies the records `a` and `b` as rows (`Unify.hs:618`): the rows' ends first, then
    /// the shared fields in name order, every one tried. A merge costs the smaller side.
    pub(super) fn unify_record(&mut self, a: Var, b: Var, depth: u32) -> Result<(), Fail> {
        let (raw_a, raw_b) = (self.content[a], self.content[b]);
        // The same leading fields (instances of one shared range): only the rest of the rows
        // differ, so nothing is searched.
        let ground = self.ground[a] || self.ground[b];
        if let (Content::Record(fa, ea), Content::Record(fb, eb)) = (raw_a, raw_b)
            && fa == fb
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
        let (level_a, level_b) = (self.level[a], self.level[b]);
        let (mut segs_a, mut segs_b) = (Vec::new(), Vec::new());
        let ta = self.segments(a, &mut segs_a, depth)?;
        let tb = self.segments(b, &mut segs_b, depth)?;
        let total = |segs: &[(FieldRange, bool)]| {
            segs.iter().map(|&(fields, _)| u64::from(fields.len())).sum::<u64>()
        };
        let (la, lb) = (total(&segs_a), total(&segs_b));
        let root_is_a = self.ground[a];
        let (fga, fgb) = (self.fields_ground[a], self.fields_ground[b]);
        // (Against a ground row, linked only on success: see `unify_members`.)
        if !ground {
            self.link(a, b);
        }
        let a_small = la <= lb;
        let (small_segs, large_segs) =
            if a_small { (&segs_a, &segs_b) } else { (&segs_b, &segs_a) };
        let mut small: Vec<(Symbol, Var)> = small_segs
            .iter()
            .flat_map(|&(fields, _)| self.fpool[fields.indices()].iter().copied())
            .collect();
        if small_segs.len() > 1 {
            small.sort_by_key(|&(f, _)| self.rank(f));
        }
        self.work += small.len() as u64 * large_segs.len() as u64;
        let mut shared: Vec<(Var, Var)> = Vec::new();
        let mut uniq_small: Vec<(Symbol, Var)> = Vec::new();
        let mut hits: Vec<Vec<u32>> = vec![Vec::new(); large_segs.len()];
        for &(f, v) in &small {
            let rk = self.rank(f);
            let found = large_segs.iter().enumerate().find_map(|(si, &(fields, _))| {
                let seg = &self.fpool[fields.indices()];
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
        // Whether each side has fields the other lacks.
        let (own_a, own_b) = if a_small {
            (!uniq_small.is_empty(), large_unique)
        } else {
            (large_unique, !uniq_small.is_empty())
        };
        let large_segs = large_segs.clone();
        // The fields only side a (`side_a`) or only side b has, over `tail`.
        let mut rest = |inf: &mut Self, side_a: bool, tail: Var| {
            if side_a == a_small {
                inf.record(std::mem::take(&mut uniq_small), tail)
            } else {
                inf.fields_not_hit(&large_segs, &hits, tail)
            }
        };
        // When one side's fields are all the other's, either side's own row (its end now
        // bound) is the merged one: the one with a shared ground range is kept, so the next
        // instance of it unifies by range (above).
        let merged = match (own_a, own_b) {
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
                let ext = self.flex(None);
                let only_a = rest(self, true, ext);
                let only_b = rest(self, false, ext);
                self.unify(ta, only_b, depth + 1)?;
                self.unify(only_a, tb, depth + 1)?;
                // Every field: the larger side's own row, its end now bound to the smaller
                // side's own fields (no segment rebuilt).
                if a_small { Some((raw_b, fgb)) } else { Some((raw_a, fga)) }
            }
        };
        // Every shared field is tried; the first failure is kept, except that a real one
        // outranks a cut (a mismatch is the module's error whatever the depth).
        let mut failed = None;
        for (x, y) in shared {
            if let Err(f) = self.unify(x, y, depth + 1)
                && matches!(failed, None | Some(Fail::TooDeep))
            {
                failed = Some(f);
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
            && !self.ground[root]
        {
            self.content[root] = content;
            self.fields_ground[root] = fields_ground;
        }
        // The merged row's own fields came from one side only: if the other was at a lower
        // level, they are lowered to it too (pairs of shared fields were, by their unifying).
        if !self.ground[root] && (level_a != level_b) {
            let lvl = level_a.min(level_b);
            self.new_walk();
            self.lower(root, lvl, depth, true)?;
        }
        Ok(())
    }

    /// The larger row's fields not hit, as record nodes over sub-ranges of its segments
    /// (nothing copied), ending in `tail`.
    pub(super) fn fields_not_hit(
        &mut self,
        segs: &[(FieldRange, bool)],
        hits: &[Vec<u32>],
        tail: Var,
    ) -> Var {
        let mut t = tail;
        for (&(fields, fg), hit) in segs.iter().zip(hits).rev() {
            let mut end = fields.len();
            for &h in hit.iter().rev() {
                if end > h + 1 {
                    t = self.sub_record(fields.sub(h + 1, end - h - 1), t, fg);
                }
                end = h;
            }
            if end > 0 {
                t = self.sub_record(fields.sub(0, end), t, fg);
            }
        }
        t
    }

    /// The segments of a record's row (each a sorted range of fields) and the row's end,
    /// walked without merging them.
    pub(super) fn segments(
        &mut self,
        v: Var,
        out: &mut Vec<(FieldRange, bool)>,
        depth: u32,
    ) -> Result<Var, Fail> {
        let first = out.len();
        let mut nodes = std::mem::take(&mut self.seg_nodes);
        nodes.clear();
        let mut r = self.find(v);
        let mut steps = depth;
        while let Content::Record(fields, ext) = self.content[r] {
            out.push((fields, self.fields_ground[r]));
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
            let (fields, tail) = self.flatten(v, depth)?;
            let head = self.find(v);
            out.push((fields, self.fields_ground[head]));
            return Ok(tail);
        }
        self.compact_row(&mut nodes, first, out);
        self.seg_nodes = nodes;
        Ok(r)
    }

    /// Whether two of a row's segments (`out[first..]`) share a field. The fields of every
    /// segment but the longest are marked by rank in this pass's epoch (a repeat among them
    /// shows at once), and each is looked up in the longest by binary search: the cost is the
    /// shorter segments' size times log n, so a long shared range (an alias's, an
    /// interface's) is never scanned, and a row grown one access at a time is not checked
    /// pairwise (cubic). The pass is counted as work.
    pub(super) fn repeats(&mut self, first: usize, out: &[(FieldRange, bool)]) -> bool {
        let segs = &out[first..];
        let Some(longest) = (0..segs.len()).max_by_key(|&i| segs[i].0.len()) else {
            return false;
        };
        let (big_range, _) = segs[longest];
        self.field_marks.clear();
        self.field_marks.grow(self.field_rank.len());
        for (si, &(fields, _)) in segs.iter().enumerate() {
            if si == longest {
                continue;
            }
            self.work += u64::from(fields.len());
            for k in fields.indices() {
                let rk = self.rank(self.fpool[k].0);
                let Some(seen) = self.field_marks.try_insert(rk) else { return true };
                if seen {
                    return true;
                }
                let big = &self.fpool[big_range.indices()];
                if big.binary_search_by_key(&rk, |&(g, _)| self.rank(g)).is_ok() {
                    return true;
                }
            }
        }
        false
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
        nodes: &mut Vec<Var>,
        first: usize,
        out: &mut Vec<(FieldRange, bool)>,
    ) {
        while nodes.len() >= 2 {
            let n = nodes.len();
            let ((pf, pfg), (qf, qfg)) = (out[first + n - 2], out[first + n - 1]);
            let (p, q) = (nodes[n - 2], nodes[n - 1]);
            // A range of ground fields is shared by every instance (an alias's, an
            // interface's): copying it would be per use, so it is never merged.
            if qf.len() < pf.len() || pfg || qfg || self.ground[p] {
                break;
            }
            let Content::Record(_, ext) = self.content[q] else { break };
            self.work += u64::from(pf.len() + qf.len());
            let start = self.fpool.len();
            let (ps, qs) = (pf.indices(), qf.indices());
            let (mut i, mut j) = (ps.start, qs.start);
            while i < ps.end || j < qs.end {
                let take_p = j >= qs.end
                    || (i < ps.end && self.rank(self.fpool[i].0) < self.rank(self.fpool[j].0));
                let k = if take_p { &mut i } else { &mut j };
                let entry = self.fpool[*k];
                *k += 1;
                self.fpool.push(entry);
            }
            let merged = FieldRange::between(start, self.fpool.len());
            let fg = pfg && qfg;
            self.content[p] = Content::Record(merged, ext);
            self.fields_ground[p] = fg;
            out[first + n - 2] = (merged, fg);
            out.truncate(first + n - 1);
            nodes.pop();
        }
    }

    /// A record's whole row as one range of fields (sorted by rank) and the row's end. A row
    /// continued through extensions is merged into one range and stored back (the same type),
    /// so it is merged once.
    pub(super) fn flatten(&mut self, v: Var, depth: u32) -> Result<(FieldRange, Var), Fail> {
        let r = self.find(v);
        let Content::Record(own, ext) = self.content[r] else {
            return Ok((FieldRange::EMPTY, r));
        };
        let mut tail = self.find(ext);
        if !matches!(self.content[tail], Content::Record(..)) {
            return Ok((own, tail));
        }
        let mut fields: Vec<(Symbol, Var)> = self.fpool[own.indices()].to_vec();
        let mut steps = depth;
        while let Content::Record(more, e2) = self.content[tail] {
            steps += 1;
            if steps >= MAX_TYPE_DEPTH {
                return Err(Fail::TooDeep);
            }
            fields.extend_from_slice(&self.fpool[more.indices()]);
            tail = self.find(e2);
        }
        self.work += fields.len() as u64;
        // Outer segments first, and the sort is stable: a field a row repeats through its
        // extension keeps its outer occurrence (`gatherFields`, `Map.union` is left-biased).
        fields.sort_by_key(|&(f, _)| self.rank(f));
        fields.dedup_by_key(|&mut (f, _)| f);
        let fields_ground = fields.iter().all(|&(_, x)| {
            let x = self.find(x);
            self.ground[x]
        });
        let merged = FieldRange::append(&mut self.fpool, &fields);
        self.content[r] = Content::Record(merged, tail);
        self.fields_ground[r] = fields_ground;
        Ok((merged, tail))
    }
}
