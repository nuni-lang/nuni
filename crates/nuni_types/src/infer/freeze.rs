//! Freezing: the solved variables into the module's hash-consed `TypeTable`, with schemes
//! and instantiation rows (the typed IR).

use super::*;

impl Infer<'_> {
    pub(super) fn freeze(
        &mut self,
        v: u32,
        table: &mut TypeTable,
        memo: &mut [Option<TypeId>],
        depth: u32,
    ) -> TypeId {
        let r = self.find(v);
        if let Some(t) = memo[r as usize] {
            return t;
        }
        let node = if depth >= MAX_TYPE_DEPTH {
            // Reported once the module is frozen (I5: never a silent cut).
            self.freeze_cut = true;
            TypeNode::Error
        } else {
            match self.content[r as usize] {
                Content::Flex(class) => TypeNode::Var { id: r, class, name: None },
                Content::Rigid(name, class) => TypeNode::Var { id: r, class, name: Some(name) },
                Content::Fn(a, b) => {
                    let a = self.freeze(a, table, memo, depth + 1);
                    let b = self.freeze(b, table, memo, depth + 1);
                    TypeNode::Fn(a, b)
                }
                Content::App(c, start, len) => {
                    let con = self.cons[c as usize];
                    let args = self
                        .members(start, len)
                        .into_iter()
                        .map(|x| self.freeze(x, table, memo, depth + 1))
                        .collect();
                    TypeNode::App(con, args)
                }
                Content::Tuple(start, len) => TypeNode::Tuple(
                    self.members(start, len)
                        .into_iter()
                        .map(|x| self.freeze(x, table, memo, depth + 1))
                        .collect(),
                ),
                Content::Unit => TypeNode::Unit,
                Content::EmptyRecord => TypeNode::Record(Box::new(RecordType {
                    fields: Vec::new(),
                    ext: None,
                    written_ext: false,
                })),
                Content::Record(start, len, ext) => {
                    // Segment by segment: the rest of the row first, then this segment over it,
                    // memoized by both (instances of one shared range freeze it once).
                    let rest = self.freeze(ext, table, memo, depth + 1);
                    if let Some(&t) = self.record_memo.get(&(start, len, rest)) {
                        memo[r as usize] = Some(t);
                        return t;
                    }
                    let mut fields: Vec<(Symbol, TypeId)> = (start..start + len)
                        .map(|k| {
                            let (f, x) = self.fpool[k as usize];
                            (f, self.freeze(x, table, memo, depth + 1))
                        })
                        .collect();
                    fields.sort_by_key(|&(f, _)| f);
                    let ext = match table.view(rest) {
                        TypeView::Record { fields: more, ext, .. } => {
                            // A field the rest repeats keeps this (outer) segment's type.
                            let own = fields.len();
                            for &(f, x) in more {
                                if fields[..own].binary_search_by_key(&f, |&(g, _)| g).is_err() {
                                    fields.push((f, x));
                                }
                            }
                            ext
                        }
                        TypeView::Var { .. } | TypeView::Error => Some(rest),
                        // A row that ends anywhere else is the poison type (a mismatch).
                        _ => Some(table.intern(TypeNode::Error)),
                    };
                    fields.sort_by_key(|&(f, _)| f);
                    let t = table.intern(TypeNode::Record(Box::new(RecordType {
                        fields,
                        ext,
                        written_ext: false,
                    })));
                    self.record_memo.insert((start, len, rest), t);
                    memo[r as usize] = Some(t);
                    return t;
                }
                Content::Error => TypeNode::Error,
            }
        };
        // Variables are unique by identity and frozen once each (the memo): no hashing.
        let t = match node {
            TypeNode::Var { id, class, name } => table.push_var(id, class, name),
            other => table.intern(other),
        };
        memo[r as usize] = Some(t);
        t
    }
}
